//! Shared WS-trunk + funding/OI maths kept after the
//! Data / Smart Money removal (2.10.50, Yip: 數據
//! 聰明錢 移除): allMids / activeAssetCtx parsing, live
//! rank order, 1m move, click intent and the funding /
//! OI helpers the Single header card uses. The Data
//! page (footprint/DOM/heatmap/cards) and Smart Money
//! tracking are gone; this trunk is what Wall / List /
//! Single / Dock still run on.

use super::*;

/// Open-interest notional and session change.
pub fn oi_notional(open_interest: f64, price: f64) -> f64 {
    if open_interest > 0.0 && price > 0.0 {
        open_interest * price
    } else {
        0.0
    }
}
pub fn oi_change_pct(first: f64, last: f64) -> Option<f64> {
    if first > 0.0 && last > 0.0 {
        Some((last / first - 1.0) * 100.0)
    } else {
        None
    }
}

/// Funding equivalents from the HL hourly rate:
/// (1h, 8h equivalent, APR), all as fractions.
/// Positive funding: longs pay shorts.
pub fn funding_rates(hourly: f64) -> (f64, f64, f64) {
    (hourly, hourly * 8.0, hourly * 24.0 * 365.0)
}

/// Funding extremes across the universe, |funding|
/// descending (candidates only; HL funding only --
/// no cross-venue rate is invented).
pub fn funding_extremes(markets: &[Market], n: usize) -> Vec<(String, f64)> {
    let mut rows: Vec<(String, f64)> = markets
        .iter()
        .filter(|m| m.price > 0.0 && m.funding != 0.0)
        .map(|m| (m.coin.clone(), m.funding))
        .collect();
    rows.sort_by(|a, b| {
        b.1.abs()
            .partial_cmp(&a.1.abs())
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.0.cmp(&b.0))
    });
    rows.truncate(n);
    rows
}

/// Funding ranking both sides (2.10.50 Single card):
/// (highest positive, most negative), each up to `n`,
/// from the meta trunk already in hand -- zero extra
/// fetch. Zero-funding / no-price rows are excluded so
/// a stale placeholder never tops the board.
pub fn funding_ranking(
    markets: &[Market],
    n: usize,
) -> (Vec<(String, f64)>, Vec<(String, f64)>) {
    let mut pos: Vec<(String, f64)> = markets
        .iter()
        .filter(|m| m.price > 0.0 && m.funding > 0.0)
        .map(|m| (m.coin.clone(), m.funding))
        .collect();
    let mut neg: Vec<(String, f64)> = markets
        .iter()
        .filter(|m| m.price > 0.0 && m.funding < 0.0)
        .map(|m| (m.coin.clone(), m.funding))
        .collect();
    pos.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.0.cmp(&b.0))
    });
    neg.sort_by(|a, b| {
        a.1.partial_cmp(&b.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.0.cmp(&b.0))
    });
    pos.truncate(n);
    neg.truncate(n);
    (pos, neg)
}

/// Who pays whom at this hourly rate: 1 = longs pay
/// shorts (positive), -1 = shorts pay longs, 0 = flat.
pub fn funding_payer(hourly: f64) -> i8 {
    if hourly > 0.0 {
        1
    } else if hourly < 0.0 {
        -1
    } else {
        0
    }
}

/// OI session sampling (2.10.50): one sample per coin
/// per meta refresh, min 15s apart, capped ring. At
/// the default 20s refresh 180 samples ~= 1h. Session
/// only -- never dressed up as a 24h change.
pub const OI_SAMPLE_CAP: usize = 180;
pub const OI_SAMPLE_MIN_GAP_MS: i64 = 15_000;
pub fn push_oi_sample(
    samples: &mut std::collections::VecDeque<(i64, f64)>,
    ts_ms: i64,
    notional: f64,
) {
    if notional <= 0.0 {
        return;
    }
    if let Some((last_ts, _)) = samples.back() {
        if ts_ms - *last_ts < OI_SAMPLE_MIN_GAP_MS {
            return;
        }
    }
    samples.push_back((ts_ms, notional));
    while samples.len() > OI_SAMPLE_CAP {
        samples.pop_front();
    }
}

/// OI change vs ~1h ago (or the oldest session sample
/// while the session is younger), with the true window
/// in ms so the UI labels what it really is. None
/// until the window reaches a minute -- no fake move
/// from two samples seconds apart.
pub fn oi_session_change(
    samples: &std::collections::VecDeque<(i64, f64)>,
) -> Option<(f64, i64)> {
    let (last_ts, last) = samples.back().copied()?;
    let target = last_ts - 3_600_000;
    let (base_ts, base) = samples
        .iter()
        .min_by_key(|(ts, _)| (ts - target).abs())
        .copied()?;
    let window = last_ts - base_ts;
    if window < 60_000 {
        return None;
    }
    oi_change_pct(base, last).map(|pct| (pct, window))
}

#[cfg(test)]
mod funding_oi_tests {
    use super::*;

    fn mkt(coin: &str, funding: f64) -> Market {
        Market {
            coin: coin.into(),
            price: 100.0,
            prev_day_px: 100.0,
            day_volume: 1.0,
            funding,
            open_interest: 10.0,
            day_high: 0.0,
            day_low: 0.0,
        }
    }

    #[test]
    fn funding_ranking_both_sides_and_payer() {
        let ms = vec![
            mkt("BTC", 0.0001),
            mkt("ETH", -0.0003),
            mkt("SOL", 0.0005),
            mkt("DOGE", -0.0002),
            mkt("FLAT", 0.0),
            mkt("XYZ", 0.0002),
        ];
        let (pos, neg) = funding_ranking(&ms, 2);
        assert_eq!(pos, vec![("SOL".into(), 0.0005), ("XYZ".into(), 0.0002)]);
        assert_eq!(neg, vec![("ETH".into(), -0.0003), ("DOGE".into(), -0.0002)]);
        assert_eq!(funding_payer(0.0001), 1);
        assert_eq!(funding_payer(-0.0001), -1);
        assert_eq!(funding_payer(0.0), 0);
        let (h, h8, apr) = funding_rates(0.0001);
        assert!((h - 0.0001).abs() < 1e-12);
        assert!((h8 - 0.0008).abs() < 1e-12);
        assert!((apr - 0.876).abs() < 1e-9);
    }

    #[test]
    fn oi_session_change_true_window() {
        let mut s = std::collections::VecDeque::new();
        // Building baseline: under a minute -> None.
        push_oi_sample(&mut s, 0, 100.0);
        push_oi_sample(&mut s, 20_000, 101.0);
        assert_eq!(oi_session_change(&s), None);
        // 42-minute session: true window labelled.
        push_oi_sample(&mut s, 42 * 60_000, 103.2);
        let (pct, win) = oi_session_change(&s).unwrap();
        assert!((pct - 3.2).abs() < 1e-9);
        assert_eq!(win, 42 * 60_000);
        // Min-gap dedupe + cap.
        let mut s2 = std::collections::VecDeque::new();
        for i in 0..400 {
            push_oi_sample(&mut s2, i * 20_000, 100.0 + i as f64);
        }
        assert_eq!(s2.len(), OI_SAMPLE_CAP);
        let before = s2.len();
        push_oi_sample(&mut s2, 399 * 20_000 + 5_000, 999.0);
        assert_eq!(s2.len(), before);
        // Zero notional never samples.
        push_oi_sample(&mut s2, 999_999_999, 0.0);
        assert_eq!(s2.len(), before);
    }
}

/// Click intent for Wall cells / List + picker rows
/// (2.10.31, Yip: single click selects, double click
/// opens the K-line). Single click applies immediately
/// (no double-click wait, so selection never feels
/// laggy); the second click of a double also reports
/// clicked, and double wins. 0 none, 1 select, 2 open.
pub fn click_intent(clicked: bool, double_clicked: bool) -> u8 {
    if double_clicked {
        2
    } else if clicked {
        1
    } else {
        0
    }
}

/// 1m-anomaly threshold: |1m move| at or above this
/// percent shows the 1m% text and the glowing warning
/// frame on Wall cells and ticker capsules. Warning
/// signal only -- the 90m anomaly count / flame heat
/// statistics stay deleted (2.10.37); the rank bubble
/// that returned in 2.10.40 is rank-only.
pub const ANOMALY_MOVE_PCT: f32 = 0.30;

/// WS trunk ticks (2.10.35, Yip: "web socket 即時更新
/// 渲染面數據 後續存db"): ONE Hyperliquid connection
/// feeds every render surface -- allMids (mid price for
/// every coin, ~5s) plus activeAssetCtx for the Wall
/// Top-24 coins (~1s each: mark, prev-day, 24h volume,
/// funding, OI). Ticks are coalesced in the WS thread
/// (latest per coin, flushed at most every 100ms) so the
/// render thread applies at most 10 batches/s however
/// fast the exchange pushes; DB writes follow behind
/// (batched, off the render path). REST meta (default
/// 20s) still owns the full ranking universe, ticker
/// Top-48 lists and candle history -- HL has no single
/// WS channel carrying day volume for every coin, and
/// allMids is price-only.
#[derive(Clone, Debug, PartialEq)]
pub struct CtxTick {
    pub coin: String,
    pub mark: f64,
    pub prev_day: f64,
    pub day_vol: f64,
    pub funding: f64,
    pub open_interest: f64,
}

/// Parse an allMids frame: {"channel":"allMids","data":
/// {"mids":{"BTC":"123.4",...}}}. Spot "@index" keys and
/// non-positive prices are dropped.
pub fn parse_all_mids(text: &str) -> Option<Vec<(String, f64)>> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    if v.get("channel")?.as_str()? != "allMids" {
        return None;
    }
    let mids = v.get("data")?.get("mids")?.as_object()?;
    let mut out: Vec<(String, f64)> = mids
        .iter()
        .filter(|(coin, _)| !coin.starts_with('@'))
        .filter_map(|(coin, px)| {
            let px = px.as_str()?.parse::<f64>().ok()?;
            (px > 0.0).then(|| (coin.clone(), px))
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Some(out)
}

/// Parse an activeAssetCtx frame: {"channel":
/// "activeAssetCtx","data":{"coin":"BTC","ctx":
/// {"markPx":..,"prevDayPx":..,"dayNtlVlm":..,
/// "funding":..,"openInterest":..}}}.
pub fn parse_active_ctx(text: &str) -> Option<CtxTick> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    if v.get("channel")?.as_str()? != "activeAssetCtx" {
        return None;
    }
    let d = v.get("data")?;
    let coin = d.get("coin")?.as_str()?.to_string();
    let ctx = d.get("ctx")?;
    let f = |k: &str| {
        ctx.get(k)
            .and_then(|x| x.as_str())
            .and_then(|x| x.parse::<f64>().ok())
            .unwrap_or(0.0)
    };
    let mark = f("markPx");
    if mark <= 0.0 {
        return None;
    }
    Some(CtxTick {
        coin,
        mark,
        prev_day: f("prevDayPx"),
        day_vol: f("dayNtlVlm"),
        funding: f("funding"),
        open_interest: f("openInterest"),
    })
}

/// Coalesce a burst of ctx ticks to the latest per coin
/// (render only ever needs the newest value), sorted by
/// coin for stable application order.
pub fn coalesce_ctx(ticks: Vec<CtxTick>) -> Vec<CtxTick> {
    let mut map: std::collections::HashMap<String, CtxTick> =
        std::collections::HashMap::new();
    for t in ticks {
        map.insert(t.coin.clone(), t);
    }
    let mut out: Vec<CtxTick> = map.into_values().collect();
    out.sort_by(|a, b| a.coin.cmp(&b.coin));
    out
}

/// Apply one ctx tick onto a market row in place.
/// Zero/absent fields never overwrite known values.
pub fn apply_ctx_tick(m: &mut Market, t: &CtxTick) {
    if t.mark > 0.0 {
        m.price = t.mark;
    }
    if t.prev_day > 0.0 {
        m.prev_day_px = t.prev_day;
    }
    if t.day_vol > 0.0 {
        m.day_volume = t.day_vol;
    }
    m.funding = t.funding;
    if t.open_interest > 0.0 {
        m.open_interest = t.open_interest;
    }
}

/// Live rank order (indices into `markets`) by 24h
/// volume, descending; ties keep the current order.
pub fn live_rank_order(markets: &[Market]) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..markets.len()).collect();
    idx.sort_by(|&a, &b| {
        markets[b]
            .day_volume
            .partial_cmp(&markets[a].day_volume)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.cmp(&b))
    });
    idx
}

/// 1m price move % from a (ts_ms, price) ring: the
/// oldest sample at or before 55s ago vs `price`.
/// None until the ring covers ~1m (no fake signal).
pub fn move_1m_pct(
    hist: &std::collections::VecDeque<(i64, f64)>,
    now_ms: i64,
    price: f64,
) -> Option<f32> {
    let (_, old) = hist.iter().find(|(ts, _)| now_ms - ts >= 55_000)?;
    if *old <= 0.0 || price <= 0.0 {
        return None;
    }
    Some(((price / old - 1.0) * 100.0) as f32)
}

/// WS reconnect backoff: 1,2,4,8,16,30,30... seconds.
pub fn ws_backoff_secs(attempt: u32) -> u64 {
    (1u64 << attempt.min(5)).min(30)
}

/// Trunk data is stale when nothing arrived for 15s
/// (allMids pushes ~5s, ctx ~1s, so 15s of silence is a
/// dead feed, never dressed up as live).
pub fn ws_data_stale(last_ms: Option<i64>, now_ms: i64) -> bool {
    match last_ms {
        Some(t) => now_ms - t > 15_000,
        None => true,
    }
}

/// DB batch gate (render-first): flush accumulated WS
/// candle updates to the DB writer at most every
/// `interval_ms`, and only when something is dirty.
pub fn ws_db_flush_due(last_flush_ms: i64, now_ms: i64, dirty: bool, interval_ms: i64) -> bool {
    dirty && now_ms - last_flush_ms >= interval_ms
}




/// Proxy URL parse for the WS trunk connection.
pub fn parse_proxy_url(url: &str) -> Option<(String, Option<String>)> {
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))?;
    let rest = rest.trim_end_matches('/');
    if rest.is_empty() {
        return None;
    }
    let (auth, host_port) = match rest.rsplit_once('@') {
        Some((a, h)) => (Some(a.to_string()), h),
        None => (None, rest),
    };
    if host_port.is_empty() || host_port.contains('/') {
        return None;
    }
    let host_port = if host_port.contains(':') {
        host_port.to_string()
    } else {
        format!("{host_port}:8080")
    };
    Some((host_port, auth))
}

