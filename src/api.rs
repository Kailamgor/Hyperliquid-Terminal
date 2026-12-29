//! Hyperliquid public read-only API client.
//! POST https://api.hyperliquid.xyz/info — no key, no login.

use crate::model::{
    all_markets, merge_ticker, tf_millis, top48_lists, Candle, Market, Scope, TickerItem,
};
use serde_json::{json, Value};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const API_URL: &str = "https://api.hyperliquid.xyz/info";

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// One shared agent for the whole process: ureq pools connections inside
/// the agent, so reusing it gives HTTP keep-alive across requests instead
/// of a fresh DNS+TCP+TLS handshake per call.
fn agent() -> &'static ureq::Agent {
    static AGENT: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    AGENT.get_or_init(build_agent)
}

fn build_agent() -> ureq::Agent {
    let mut builder = ureq::AgentBuilder::new()
        // Pool sized for the 24-wide visible lane
        // (2.10.49 cold start): one full Wall page of
        // keep-alive connections, so the second page /
        // refresh reuses TLS sessions instead of
        // re-handshaking.
        .max_idle_connections(32)
        .max_idle_connections_per_host(26)
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(20))
        .user_agent("HyperliquidTerminal/2.9");
    if let Ok(connector) = native_tls::TlsConnector::new() {
        builder = builder.tls_connector(std::sync::Arc::new(connector));
    }
    // Respect HTTPS_PROXY / https_proxy when present (corporate networks).
    if let Ok(proxy_url) = std::env::var("HTTPS_PROXY").or_else(|_| std::env::var("https_proxy")) {
        if let Ok(proxy) = ureq::Proxy::new(&proxy_url) {
            builder = builder.proxy(proxy);
        }
    }
    builder.build()
}

/// POST with retry + exponential backoff on 429 / transient errors.
fn post_info(body: Value) -> Result<Value, String> {
    let agent = agent();
    // 3 attempts max for transient errors: a slow failure must
    // not stall the wall for seconds; the next refresh cycle
    // retries anyway. 429 is NOT retried here (2.9.36): the old
    // in-thread 2s/4s retry kept many threads hammering a
    // saturated budget and hid the limit from the scheduler.
    // Returning immediately lets the caller's global cooldown +
    // token budget pace the requeue instead.
    let mut delay = Duration::from_millis(400);
    let mut last_err = String::new();
    for attempt in 0..3 {
        match agent.post(API_URL).send_json(body.clone()) {
            Ok(resp) => match resp.into_json::<Value>() {
                Ok(v) => return Ok(v),
                Err(e) => last_err = format!("bad json: {e}"),
            },
            Err(ureq::Error::Status(429, _)) => {
                return Err("rate limited (429)".into());
            }
            Err(e) => last_err = e.to_string(),
        }
        if attempt < 2 {
            std::thread::sleep(delay);
            delay *= 2;
        }
    }
    Err(last_err)
}

fn f(v: &Value) -> f64 {
    v.as_str()
        .and_then(|s| s.parse::<f64>().ok())
        .or_else(|| v.as_f64())
        .unwrap_or(0.0)
}

/// metaAndAssetCtxs for one dex. `dex = None` is the Crypto main dex.
pub fn fetch_dex_markets(dex: Option<&str>) -> Result<Vec<Market>, String> {
    let body = match dex {
        Some(d) => json!({"type": "metaAndAssetCtxs", "dex": d}),
        None => json!({"type": "metaAndAssetCtxs"}),
    };
    let v = post_info(body)?;
    let universe = v
        .get(0)
        .and_then(|m| m.get("universe"))
        .and_then(|u| u.as_array())
        .ok_or("missing universe")?;
    let ctxs = v
        .get(1)
        .and_then(|c| c.as_array())
        .ok_or("missing asset ctxs")?;
    let mut out = Vec::with_capacity(universe.len());
    for (u, c) in universe.iter().zip(ctxs.iter()) {
        let coin = u.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string();
        if coin.is_empty() {
            continue;
        }
        out.push(Market {
            coin,
            price: f(&c["markPx"]),
            prev_day_px: f(&c["prevDayPx"]),
            day_volume: f(&c["dayNtlVlm"]),
            funding: f(&c["funding"]),
            open_interest: f(&c["openInterest"]),
            day_high: 0.0,
            day_low: 0.0,
        });
    }
    Ok(out)
}

fn ranked(mut all: Vec<Market>, limit: usize) -> Vec<Market> {
    all.retain(|m| m.day_volume > 0.0 && m.price > 0.0);
    all.sort_by(|a, b| b.day_volume.partial_cmp(&a.day_volume).unwrap_or(std::cmp::Ordering::Equal));
    all.truncate(limit);
    all
}

/// Top-24 markets for a scope, ranked by rolling 24h notional volume.
pub fn fetch_top24(scope: Scope) -> Result<Vec<Market>, String> {
    let all = match scope {
        Scope::Crypto => fetch_dex_markets(None)?,
        Scope::Xyz => fetch_dex_markets(Some("xyz"))?,
        Scope::Hl => {
            let mut v = fetch_dex_markets(None)?;
            let xyz = fetch_dex_markets(Some("xyz"))?;
            v.extend(xyz);
            v
        }
    };
    Ok(ranked(all, 24))
}

/// Ranking + ticker in ONE round trip pair. The old flow fired
/// fetch_top24 and fetch_ticker separately at startup — 4 meta
/// requests (each dex twice, ~70KB apiece) competing for bandwidth.
/// Now both dexes are fetched once, in parallel, and the Top-24
/// ranking and the 48-item ticker are derived from the same payload.
/// When the ticker is disabled and the scope needs only one dex,
/// only that dex is fetched.
pub fn fetch_ranking_and_ticker(
    scope: Scope,
    want_ticker: bool,
) -> Result<
    (
        Vec<Market>,
        Vec<TickerItem>,
        [Vec<TickerItem>; 3],
        Vec<TickerItem>,
    ),
    String,
> {
    let need_crypto = want_ticker || scope != Scope::Xyz;
    let need_xyz = want_ticker || scope != Scope::Crypto;
    let (crypto, xyz) = std::thread::scope(|s| {
        let hc = if need_crypto {
            Some(s.spawn(|| fetch_dex_markets(None)))
        } else {
            None
        };
        let hx = if need_xyz {
            Some(s.spawn(|| fetch_dex_markets(Some("xyz"))))
        } else {
            None
        };
        let crypto = match hc {
            Some(h) => h.join().map_err(|_| "crypto fetch panicked".to_string())??,
            None => Vec::new(),
        };
        let xyz = match hx {
            Some(h) => h.join().map_err(|_| "xyz fetch panicked".to_string())??,
            None => Vec::new(),
        };
        Ok::<_, String>((crypto, xyz))
    })?;
    let ticker = if want_ticker {
        merge_ticker(crypto.clone(), xyz.clone(), 48)
    } else {
        Vec::new()
    };
    // Per-market Top-48 picker lists from the same payload (2.6):
    // HL / Crypto / xyz each get their own 48, no extra requests.
    let lists = top48_lists(crypto.clone(), xyz.clone());
    // Full universe for cross-market search (2.7), same payload.
    let all = all_markets(crypto.clone(), xyz.clone());
    // Wall pool (2.10.40): the WHOLE scope ranking by 24h
    // volume -- the Wall pages through it 24 cells at a
    // time instead of stopping at the Top 24. Same payload,
    // zero extra fetch.
    let ranked_all = ranked(
        match scope {
            Scope::Crypto => crypto,
            Scope::Xyz => xyz,
            Scope::Hl => {
                let mut v = crypto;
                v.extend(xyz);
                v
            }
        },
        usize::MAX,
    );
    Ok((ranked_all, ticker, lists, all))
}

/// Ticker tape pool: the 3 markets combined (HL = Crypto + xyz merged),
/// de-duplicated, top 48 by 24h volume — deliberately more than the
/// 24 wall cells. Each item keeps its source dex for the tape label.
pub fn fetch_ticker() -> Result<Vec<TickerItem>, String> {
    let crypto = fetch_dex_markets(None)?;
    let xyz = fetch_dex_markets(Some("xyz"))?;
    Ok(merge_ticker(crypto, xyz, 48))
}

/// How many candles to request for a 180-day backfill at this TF.
/// Hyperliquid candleSnapshot returns at most ~5000 bars, so small
/// TFs cannot reach 180 days in one pull; the DB then accumulates
/// forward (prune only drops data older than the retention window).
pub fn history_points(tf: &str) -> usize {
    let per_day = (86_400_000 / tf_millis(tf).max(1)) as usize;
    (per_day * 180).clamp(300, 5000)
}

/// Last `points` candles for a coin at an interval (e.g. "15m", "3m").
/// Incremental refreshes pass a small `points` (last few bars);
/// the caller merges them into the cached window.
pub fn fetch_candles(coin: &str, interval: &str, points: usize) -> Result<Vec<Candle>, String> {
    let end = now_ms();
    let start = end - tf_millis(interval) * (points as i64 + 2);
    let body = json!({
        "type": "candleSnapshot",
        "req": {"coin": coin, "interval": interval, "startTime": start, "endTime": end}
    });
    let v = post_info(body)?;
    let arr = v.as_array().ok_or("candle response not an array")?;
    let mut out: Vec<Candle> = arr
        .iter()
        .map(|c| Candle {
            ts: c.get("t").and_then(|t| t.as_i64()).unwrap_or(0),
            open: f(&c["o"]),
            high: f(&c["h"]),
            low: f(&c["l"]),
            close: f(&c["c"]),
            volume: f(&c["v"]),
        })
        .filter(|c| c.ts > 0 && c.close > 0.0)
        .collect();
    out.sort_by_key(|c| c.ts);
    if out.len() > points {
        out.drain(0..out.len() - points);
    }
    Ok(out)
}

/// Recent trades seed for the footprint (2.10.27): one
/// REST call on entering Single so recent candles have
/// prints immediately; WS trades take over after. Side
/// "B" = taker bought, "A" = taker sold.
pub fn fetch_recent_trades(
    coin: &str,
) -> Result<Vec<crate::model::TradePrint>, String> {
    let v = post_info(json!({"type": "recentTrades", "coin": coin}))?;
    let arr = v.as_array().ok_or("recentTrades not an array")?;
    let mut out: Vec<crate::model::TradePrint> = arr
        .iter()
        .map(|t| crate::model::TradePrint {
            ts: t.get("time").and_then(|x| x.as_i64()).unwrap_or(0),
            px: f(&t["px"]),
            sz: f(&t["sz"]),
            buy: t.get("side").and_then(|x| x.as_str()) == Some("B"),
            src: 3, // HYPE
        })
        .filter(|t| t.ts > 0 && t.px > 0.0 && t.sz > 0.0)
        .collect();
    out.sort_by_key(|t| t.ts);
    Ok(out)
}


/// Smart-money poll (2.10.42): public, keyless `userFills` +
/// `clearinghouseState` for one watched address. Sequential in
/// the caller's worker thread; the scheduler staggers addresses
/// (model::smart_poll_gap_secs) and honours the global 429
/// cooldown, so this never bursts the weight budget. A 429
/// surfaces as Err containing "429" for that cooldown.
pub fn fetch_smart_money(
    address: &str,
) -> Result<(Vec<crate::model::SmartFill>, crate::model::SmartAccount), String> {
    let fills_v = post_info(json!({"type": "userFills", "user": address}))?;
    let state_v = post_info(json!({"type": "clearinghouseState", "user": address}))?;
    Ok((
        crate::model::parse_user_fills(&fills_v),
        crate::model::parse_clearinghouse_state(&state_v),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Live API test — run explicitly: cargo test -- --ignored live
    #[test]
    fn history_points_cover_180d_where_api_allows() {
        assert_eq!(history_points("1d"), 300); // 180 needed, floor 300
        assert_eq!(history_points("4h"), 1080); // 6/day * 180
        assert_eq!(history_points("1h"), 4320); // 24/day * 180
        assert_eq!(history_points("15m"), 5000); // API cap
        assert_eq!(history_points("1m"), 5000);
    }

    #[test]
    #[ignore]
    fn live_top24_and_candles() {
        let top = fetch_top24(Scope::Hl).expect("top24");
        assert_eq!(top.len(), 24);
        println!("#1 {} {} vol {}", top[0].coin, top[0].price, top[0].day_volume);
        let cs = fetch_candles(&top[0].coin, "3m", 60).expect("candles");
        assert!(!cs.is_empty());
        println!("{} 3m candles: {}", top[0].coin, cs.len());
    }
}
