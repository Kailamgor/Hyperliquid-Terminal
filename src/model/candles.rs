//! Candle series, fetch budgeting and merge rules (split from model.rs in 2.10.42; behaviour unchanged).

use super::*;
use serde::{Deserialize, Serialize};

/// One perpetual market row, ranked by rolling 24h notional volume.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Market {
    pub coin: String, // e.g. "BTC" or "xyz:ANT"
    pub price: f64,   // mark price
    pub prev_day_px: f64,
    pub day_volume: f64, // 24h notional volume (USD)
    pub funding: f64,
    pub open_interest: f64,
    pub day_high: f64, // filled from 1d candle when available, else 0
    pub day_low: f64,
}

impl Market {
    pub fn change_24h_pct(&self) -> f64 {
        if self.prev_day_px > 0.0 {
            (self.price / self.prev_day_px - 1.0) * 100.0
        } else {
            0.0
        }
    }
    /// Display name without dex prefix, e.g. ANT for xyz:ANT.
    pub fn short_name(&self) -> &str {
        self.coin.rsplit(':').next().unwrap_or(&self.coin)
    }
    pub fn is_xyz(&self) -> bool {
        self.coin.starts_with("xyz:")
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Candle {
    pub ts: i64, // open time, ms epoch
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64, // base volume
}

/// Change over the visible chart window: first candle open -> last candle close.
pub fn window_change_pct(candles: &[Candle]) -> Option<f64> {
    let first = candles.first()?;
    let last = candles.last()?;
    if first.open > 0.0 {
        Some((last.close / first.open - 1.0) * 100.0)
    } else {
        None
    }
}

pub fn fmt_price(p: f64) -> String {
    if p >= 10_000.0 {
        format!("${:.0}", p)
    } else if p >= 100.0 {
        format!("${:.1}", p)
    } else if p >= 1.0 {
        format!("${:.3}", p)
    } else if p >= 0.01 {
        format!("${:.4}", p)
    } else {
        format!("${:.6}", p)
    }
}

pub fn fmt_usd(v: f64) -> String {
    if v >= 1e9 {
        format!("${:.2}B", v / 1e9)
    } else if v >= 1e6 {
        format!("${:.1}M", v / 1e6)
    } else if v >= 1e3 {
        format!("${:.1}K", v / 1e3)
    } else {
        format!("${:.0}", v)
    }
}

pub fn fmt_pct(p: f64) -> String {
    format!("{:+.2}%", p)
}

/// 24h volume share of the whole HL market (2.10.40,
/// Yip: "同時顯示 vol 在 hl 佔比 多少美元 Usd"): the
/// coin's 24h notional volume (dayNtlVlm, the same
/// day_volume trunk the ranking sorts by, zero extra
/// fetch) over the sum of every market in the combined
/// Crypto+xyz universe -- the same universe the combined
/// 24h rank comes from, so share and rank never use
/// different denominators. None when the total is zero /
/// not loaded yet: the cell shows an honest dash, never
/// a dressed-up 0.0%.
pub fn vol_share_pct(coin_vol: f64, total_vol: f64) -> Option<f64> {
    if total_vol > 0.0 && coin_vol >= 0.0 {
        Some(coin_vol / total_vol * 100.0)
    } else {
        None
    }
}

/// Share label: big shares one decimal (18.4%), small
/// shares two decimals so tail coins do not all collapse
/// to 0.0% (0.42%), and anything under 0.1% reads
/// "<0.1%" rather than a false-precision 0.03%. A true
/// zero-volume coin reads 0.0%.
pub fn fmt_vol_share(pct: f64) -> String {
    if pct <= 0.0 {
        "0.0%".to_string()
    } else if pct < 0.1 {
        "<0.1%".to_string()
    } else if pct < 1.0 {
        format!("{pct:.2}%")
    } else {
        format!("{pct:.1}%")
    }
}

/// Inline vol tier on the Wall price row (2.10.41, Yip:
/// "在價錢% +- 隔壁右邊 直接 vol $ %"): the 24h volume
/// USD + HL share sits directly right of the price row's
/// 24h % on the SAME line -- no separate vol row under
/// the price (2.10.40), so the chart reclaims that row
/// height. Tiers shed decoration, never data: Full keeps
/// the vol label and separator dot, Compact drops the
/// label, Tight drops the dot too. Amount and share are
/// identical in every tier (share "<0.1%" / unloaded "—"
/// rules unchanged); the caller measures real text widths
/// and picks the fullest tier that fits beside price +
/// 24h % (+ 1m % when anomalous), shrinking the row font
/// before ever truncating or overlapping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallVolTier {
    Full,
    Compact,
    Tight,
}

/// Fullest inline vol tier whose measured width fits
/// `avail` (the room left on the price row), or None
/// when even Tight does not fit at this font size --
/// the caller then retries smaller, never truncates.
pub fn wall_vol_tier(
    avail: f32,
    full_w: f32,
    compact_w: f32,
    tight_w: f32,
) -> Option<WallVolTier> {
    if full_w <= avail {
        Some(WallVolTier::Full)
    } else if compact_w <= avail {
        Some(WallVolTier::Compact)
    } else if tight_w <= avail {
        Some(WallVolTier::Tight)
    } else {
        None
    }
}

/// DB candle-collection policy (2.10.43, Yip: "db 收5m
/// 就好 1m 不收，緩和整體 HL 的負荷" + "1m 補到180
/// 盡力就好").
///
/// Persistent candles start at 5m: 1m/3m are memory-only
/// and are never written to or read from SQLite (old rows
/// are pruned). Background DB collection is narrower
/// still -- the full market at 5m only -- because the old
/// every-coin x every-TF backfill cost ~102k HL weight
/// cold (~96 min at the 99% budget) while 5m-only costs
/// ~8.3k at 60 points. Other >=5m TFs are fetched only
/// when actually viewed (visible/focus/daily on demand)
/// and then cached opportunistically; fetching them for
/// every coin in the background is exactly the HL load
/// this policy removes. The 1d daily high/low lookup is
/// the one on-demand history exception (focus coin only).
pub const DB_MIN_CANDLE_TF_MS: i64 = 300_000; // 5m
pub const DB_BACKGROUND_TF: &str = "5m";
pub const ONE_MINUTE_VISIBLE_POINTS: usize = 180;

/// Whether candles at `tf` may persist in SQLite.
pub fn db_stores_candle_tf(tf: &str) -> bool {
    tf_millis(tf) >= DB_MIN_CANDLE_TF_MS
}

/// Whether a background/history request may collect `tf`:
/// full-market DB collection is 5m only, plus the focus
/// coin's on-demand 1d daily lookup. Everything else is
/// visible-lane on demand, never background-collected.
pub fn db_background_collects_tf(tf: &str) -> bool {
    tf == DB_BACKGROUND_TF || tf == "1d"
}

/// In-memory window size for a visible request. 1m tops
/// up to 180 bars best-effort (the display maximum) and
/// never asks for the 300-bar focus window or a history
/// window; other TFs keep the caller's requested size.
pub fn candle_window_points(tf: &str, requested: usize) -> usize {
    if tf == "1m" {
        requested.min(ONE_MINUTE_VISIBLE_POINTS).max(1)
    } else {
        requested.max(1)
    }
}

/// Candle-queue priority (2.9.7): what's loading on the current
/// screen jumps the queue. Lower = sooner. Focus (Single) first,
/// then the visible Wall page at the current TF, then the rest of
/// the Wall pool, then other current-TF requests, then stale-TF
/// leftovers. Background prefetch never enters this queue at all.
pub fn candle_priority(
    focus: bool,
    coin: &str,
    tf: &str,
    cur_tf: &str,
    visible: &[String],
    pool: &[String],
) -> u8 {
    if focus {
        0
    } else if tf == cur_tf && visible.iter().any(|c| c == coin) {
        1
    } else if tf == cur_tf && pool.iter().any(|c| c == coin) {
        2
    } else if tf == cur_tf {
        3
    } else {
        4
    }
}

/// Global 429 cooldown seconds by consecutive rate-limit streak
/// (2.9.7): 5 -> 10 -> 20 -> 30 cap. During cooldown the pump
/// dispatches nothing, so a burst cannot keep hammering HL.
pub fn rate_cooldown_secs(streak: u32) -> u64 {
    match streak {
        0 => 0,
        1 => 5,
        2 => 10,
        3 => 20,
        _ => 30,
    }
}

/// Candle dispatch limits (2.9.36). Hyperliquid's documented IP
/// budget is 1,200 REST weight/minute; `candleSnapshot` costs
/// 20 + 1 per 60 returned candles and `metaAndAssetCtxs` costs
/// 20. Concurrency therefore only hides round-trip latency: a
/// 24-coin wall at 60 points costs 24*21 = 504 weight whether it
/// flies 3-wide or 12-wide. Measured 2026-12-21 from this VM:
/// 24x60-point wall at 8-wide/50ms took 2.72s, at 12-wide/35ms
/// 1.81s, all 200s — latency, not weight, is what concurrency
/// buys, and past ~12 the start ramp is already under one
/// round trip. Background
/// history may fly 3-wide silently behind it (2.9.37: only
/// once no visible request is queued or in flight), spending
/// the budget down to a 1% safety reserve.
pub const VISIBLE_CANDLE_CONCURRENCY: usize = 12;
pub const VISIBLE_CANDLE_START_MS: u64 = 35;
pub const HISTORY_CANDLE_CONCURRENCY: usize = 3;
pub const HISTORY_CANDLE_START_MS: u64 = 150;
pub const TOTAL_CANDLE_CONCURRENCY: usize = 12;
/// 99% of the 1,200 weight/minute IP budget = 1,188/minute
/// = 19.8 weight/sec (2.9.37). The token bucket capacity is
/// that full minute; the initial fill leaves room for the
/// first meta pair (40 weight, charged via the refill share
/// below rather than the bucket). Background history may
/// spend down to the 1% safety reserve (12 weight); visible
/// requests are never blocked by the bucket.
pub const HL_WEIGHT_PER_MIN: f64 = 1200.0;
pub const HL_WEIGHT_TARGET_PER_MIN: f64 = 1188.0; // 99%
pub const CANDLE_BUDGET_CAPACITY: f64 = 1188.0;
pub const CANDLE_BUDGET_INITIAL: f64 = 1148.0;
pub const CANDLE_BUDGET_HISTORY_RESERVE: f64 = 12.0;
/// Visible requests dispatch unconditionally (rendering first),
/// but their token deficit is floored (2.10.1): an unbounded
/// deficit (wall rolls + TF/scope switches at 504 weight a
/// burst) parked history for minutes while refill dug out.
/// -240 recovers in ~13.5s at the default 17.8/s refill.
pub const CANDLE_BUDGET_DEFICIT_FLOOR: f64 = -240.0;
/// History freshness window (2.10.1): max(2 TF bars, 10 min).
/// At 1m/3m the old 2-bar window made predictive targets go
/// stale again ~2 minutes after filling, requeueing forever
/// and inflating prefetch_total so the % never settled.
/// Preload is a warm cache; the visible lane still fetches
/// incrementally on demand for true freshness.
pub fn history_fresh_window_ms(tf: &str) -> i64 {
    (tf_millis(tf) * 2).max(600_000)
}
/// Estimated seconds to drain `weight` of queued history at
/// the candle refill rate (sidebar ETA, 2.10.1). Visible
/// spend stretches this; it is a floor, labelled as such.
pub fn prefetch_eta_secs(weight: f64, refresh_secs: u64) -> u64 {
    if weight <= 0.0 { return 0; }
    (weight / candle_budget_refill_per_sec(refresh_secs)).ceil() as u64
}

/// Documented Hyperliquid weight for one candleSnapshot request
/// returning `points` candles: base 20, plus 1 per 60 items.
/// The scheduler charges the requested count (conservative when
/// a young coin returns fewer bars).
pub fn candle_request_weight(points: usize) -> f64 {
    20.0 + points.div_ceil(60) as f64
}

/// Sustainable candle-budget refill (weight/sec), targeting
/// 99% of the IP budget (2.9.37): 1,200/minute = 20/sec, 99%
/// is 19.8/sec total. Two metaAndAssetCtxs calls per refresh
/// cost 40 weight, so candles get 19.8 minus the meta share:
/// 17.8/sec at the default 20s refresh, 11.8/sec at 5s,
/// ~19.67/sec at 300s. Meta + candles together therefore run
/// at 99% of the documented limit, rendering first.
pub fn candle_budget_refill_per_sec(refresh_secs: u64) -> f64 {
    let meta_per_sec = 40.0 / refresh_secs.max(1) as f64;
    (19.8 - meta_per_sec).clamp(6.0, 19.8)
}

/// How many newest candles to actually request when `have_len`
/// bars ending at `have_last_ts` are already cached and the
/// caller wants a `want_points` window (2.9.36 incremental
/// fetch). With a full cached window and only a small gap, ask
/// for just the gap plus overlap (minimum 3, so the forming bar
/// and its predecessor are refreshed) and merge locally / in
/// SQLite. A short cache or a gap over 12 bars needs the full
/// window: fetching only the newest few could never backfill
/// the missing older bars.
pub fn incremental_fetch_points(
    have_len: usize,
    have_last_ts: Option<i64>,
    want_points: usize,
    tf: &str,
    now_ms: i64,
) -> usize {
    let want = want_points.max(1);
    let Some(last_ts) = have_last_ts else {
        return want;
    };
    if have_len < want {
        return want;
    }
    let step = tf_millis(tf).max(1);
    let current_bar = now_ms.div_euclid(step) * step;
    if last_ts >= current_bar {
        return 3.min(want);
    }
    let gap_bars = ((current_bar - last_ts) / step + 1).max(1) as usize;
    let fetch = gap_bars + 2; // overlap: forming + previous close
    if fetch <= 12 {
        fetch.max(3).min(want)
    } else {
        want
    }
}

/// Background-history variant: the DB already holds a covered
/// series (see Db::candle_has_coverage) but its newest bar is
/// stale. Fetch only the stale gap plus overlap, however large,
/// capped at the full window — for a 5,000-bar series that is
/// the difference between weight ~21 and ~104 per refresh.
/// Without coverage the full window is still required.
pub fn history_fetch_points(
    covered: bool,
    have_last_ts: Option<i64>,
    want_points: usize,
    tf: &str,
    now_ms: i64,
) -> usize {
    let want = want_points.max(1);
    if !covered {
        return want;
    }
    let Some(last_ts) = have_last_ts else {
        return want;
    };
    let step = tf_millis(tf).max(1);
    let current_bar = now_ms.div_euclid(step) * step;
    if last_ts >= current_bar {
        return 3.min(want);
    }
    let gap_bars = ((current_bar - last_ts) / step + 1).max(1) as usize;
    (gap_bars + 2).max(3).min(want)
}

/// Merge freshly fetched candles into a cached series: fetched
/// bars win on timestamp collision (the forming bar updates in
/// place), result sorted ascending and trimmed to the newest
/// `want_points`.
pub fn merge_candles(existing: &[Candle], fetched: &[Candle], want_points: usize) -> Vec<Candle> {
    let mut by_ts: std::collections::BTreeMap<i64, Candle> =
        existing.iter().map(|c| (c.ts, *c)).collect();
    for c in fetched {
        by_ts.insert(c.ts, *c);
    }
    let mut out: Vec<Candle> = by_ts.into_values().collect();
    if out.len() > want_points {
        out.drain(0..out.len() - want_points);
    }
    out
}

/// Pick the first label candidate that fits `max_w` (2.9.18):
/// sidebar mini toggle text must never run under its pill, so
/// long labels fall back to shorter forms instead of truncating
/// mid-word behind the toggle.
pub fn fit_label<'a>(
    candidates: &[&'a str],
    max_w: f32,
    measure: impl Fn(&str) -> f32,
) -> &'a str {
    for c in candidates {
        if measure(c) <= max_w {
            return c;
        }
    }
    candidates.last().copied().unwrap_or("")
}

/// Auto-scroll (P) button wheel (2.9.18): wheel up = on,
/// wheel down = off, same direction as settings toggles.
/// Zone steps: up is negative, down is positive.
pub fn auto_scroll_wheel_on(steps: i32) -> Option<bool> {
    match steps.cmp(&0) {
        std::cmp::Ordering::Less => Some(true),
        std::cmp::Ordering::Greater => Some(false),
        std::cmp::Ordering::Equal => None,
    }
}

/// Orderflow (2.10.27, cryexc-style Single): one executed
/// trade print. `buy` = taker bought (HL side "B"); false =


#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    #[test]
    fn mini_label_fit_and_auto_scroll_wheel() {
        // "Mini mode . Space" too wide for the sidebar row:
        // fall back instead of hiding text under the pill.
        let cands = ["Mini mode Space", "Mini Space", "Mini"];
        let measure = |s: &str| s.len() as f32 * 7.0;
        assert_eq!(fit_label(&cands, 200.0, measure), "Mini mode Space");
        assert_eq!(fit_label(&cands, 90.0, measure), "Mini Space");
        assert_eq!(fit_label(&cands, 40.0, measure), "Mini");
        assert_eq!(fit_label(&cands, 10.0, measure), "Mini");
        // P button wheel: up on, down off, no step no change.
        assert_eq!(auto_scroll_wheel_on(-1), Some(true));
        assert_eq!(auto_scroll_wheel_on(1), Some(false));
        assert_eq!(auto_scroll_wheel_on(0), None);
    }

    #[test]
    fn candle_queue_priority_visible_first() {
        let visible = vec!["BTC".to_string(), "ETH".to_string()];
        let pool = vec!["BTC".to_string(), "ETH".to_string(), "SOL".to_string()];
        // Focus beats everything; visible page next; pool after;
        // other current-TF; stale TF last.
        assert_eq!(candle_priority(true, "DOGE", "15m", "15m", &visible, &pool), 0);
        assert_eq!(candle_priority(false, "ETH", "15m", "15m", &visible, &pool), 1);
        assert_eq!(candle_priority(false, "SOL", "15m", "15m", &visible, &pool), 2);
        assert_eq!(candle_priority(false, "DOGE", "15m", "15m", &visible, &pool), 3);
        assert_eq!(candle_priority(false, "BTC", "1h", "15m", &visible, &pool), 4);
        assert_eq!(rate_cooldown_secs(0), 0);
        assert_eq!(rate_cooldown_secs(1), 5);
        assert_eq!(rate_cooldown_secs(2), 10);
        assert_eq!(rate_cooldown_secs(3), 20);
        assert_eq!(rate_cooldown_secs(9), 30);
    }

    #[test]
    fn incremental_fetch_and_merge() {
        let step = tf_millis("15m");
        let now = step * 100 + 1234; // inside bar 100
        // Full cache, newest bar is the forming bar: refresh 3.
        assert_eq!(incremental_fetch_points(60, Some(step * 100), 60, "15m", now), 3);
        // Two bars behind: gap 3 (98,99,100) + 2 overlap = 5.
        assert_eq!(incremental_fetch_points(60, Some(step * 98), 60, "15m", now), 5);
        // Short cache or a long gap: full window, newest-few
        // could never backfill the missing older bars.
        assert_eq!(incremental_fetch_points(59, Some(step * 100), 60, "15m", now), 60);
        assert_eq!(incremental_fetch_points(60, Some(step * 80), 60, "15m", now), 60);
        assert_eq!(incremental_fetch_points(60, None, 60, "15m", now), 60);
        // History: covered 5000-bar series two bars stale asks
        // for 5, not 5000; uncovered still asks for everything.
        assert_eq!(history_fetch_points(true, Some(step * 98), 5000, "15m", now), 5);
        assert_eq!(history_fetch_points(false, Some(step * 98), 5000, "15m", now), 5000);
        assert_eq!(history_fetch_points(true, Some(step * 0), 5000, "15m", now), 103);
        // Merge: fetched forming bar replaces, new bar appends,
        // window trims to the newest `want`.
        let mk = |ts: i64, close: f64| Candle {
            ts, open: close, high: close, low: close, close, volume: 1.0,
        };
        let existing = vec![mk(0, 1.0), mk(step, 2.0), mk(step * 2, 3.0)];
        let fetched = vec![mk(step * 2, 3.5), mk(step * 3, 4.0)];
        let merged = merge_candles(&existing, &fetched, 3);
        assert_eq!(merged.len(), 3);
        assert_eq!(merged[0].ts, step);
        assert_eq!(merged[1].close, 3.5);
        assert_eq!(merged[2].close, 4.0);
    }

    #[test]
    fn db_candle_collection_policy_5m_floor_1m_180() {
        // Persistent floor is 5m; 1m/3m memory-only.
        assert!(!db_stores_candle_tf("1m"));
        assert!(!db_stores_candle_tf("3m"));
        for tf in ["5m", "15m", "30m", "1h", "4h", "1d"] {
            assert!(db_stores_candle_tf(tf), "{tf}");
        }
        // Background collection: 5m full-market + 1d daily
        // focus lookup only; no other TF is pre-collected.
        assert!(db_background_collects_tf("5m"));
        assert!(db_background_collects_tf("1d"));
        for tf in ["1m", "3m", "15m", "30m", "1h", "4h"] {
            assert!(!db_background_collects_tf(tf), "{tf}");
        }
        // 1m visible top-up caps at 180 even when the
        // focus lane asks for its usual 300; smaller user
        // point counts are respected, other TFs untouched.
        assert_eq!(candle_window_points("1m", 300), 180);
        assert_eq!(candle_window_points("1m", 180), 180);
        assert_eq!(candle_window_points("1m", 60), 60);
        assert_eq!(candle_window_points("3m", 300), 300);
        assert_eq!(candle_window_points("5m", 300), 300);
        // Cold backfill arithmetic behind the policy:
        // ~393 coins, 60 points, documented weights.
        let w = |pts: usize| candle_request_weight(pts);
        let old = 393.0 * (5.0 * w(60) + w(4320) + w(1080) + w(300));
        let new = 393.0 * w(60);
        assert_eq!(old, 102_180.0);
        assert_eq!(new, 8_253.0);
        assert!(new < old * 0.1);
    }

    #[test]
    fn candle_weight_budget_math() {
        // Documented weight: 20 + 1 per 60 returned candles.
        assert_eq!(candle_request_weight(3), 21.0);
        assert_eq!(candle_request_weight(60), 21.0);
        assert_eq!(candle_request_weight(180), 23.0);
        assert_eq!(candle_request_weight(300), 25.0);
        assert_eq!(candle_request_weight(5000), 104.0);
        // A 24-coin 60-point wall burst is 504 of the 1200/min
        // budget regardless of concurrency; refill reserves the
        // meta share (40 weight per refresh).
        assert_eq!(24.0 * candle_request_weight(60), 504.0);
        // 99% target: 1188/min = 19.8/sec total; candles get
        // 19.8 minus the meta share (40 weight per refresh).
        assert_eq!(HL_WEIGHT_TARGET_PER_MIN, HL_WEIGHT_PER_MIN * 0.99);
        assert!((candle_budget_refill_per_sec(20) - 17.8).abs() < 1e-9);
        assert!((candle_budget_refill_per_sec(5) - 11.8).abs() < 1e-9);
        assert!((candle_budget_refill_per_sec(300) - (19.8 - 40.0 / 300.0)).abs() < 1e-9);
        // Refill + meta share = 19.8/sec = 99% of 1200/min.
        assert!((candle_budget_refill_per_sec(20) + 2.0 - 19.8).abs() < 1e-9);
        assert_eq!(CANDLE_BUDGET_CAPACITY, 1188.0);
        assert_eq!(CANDLE_BUDGET_HISTORY_RESERVE, 12.0);
    }

    #[test]
    fn window_change() {
        let cs = vec![
            Candle { ts: 0, open: 100.0, high: 101.0, low: 99.0, close: 100.5, volume: 1.0 },
            Candle { ts: 1, open: 100.5, high: 103.0, low: 100.0, close: 102.0, volume: 2.0 },
        ];
        assert!((window_change_pct(&cs).unwrap() - 2.0).abs() < 1e-9);
        assert!(window_change_pct(&[]).is_none());
    }

    #[test]
    fn change_24h() {
        let m = Market {
            coin: "xyz:ANT".into(),
            price: 153.0,
            prev_day_px: 138.95,
            day_volume: 8.4e8,
            funding: 0.0,
            open_interest: 0.0,
            day_high: 0.0,
            day_low: 0.0,
        };
        assert!((m.change_24h_pct() - 10.11).abs() < 0.01);
        assert_eq!(m.short_name(), "ANT");
        assert!(m.is_xyz());
    }

}
