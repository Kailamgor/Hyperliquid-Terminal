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

/// DB candle-collection policy (2.10.47, Yip: "全市場
/// to #48 5m #100 其他觸發再補", narrowing the 2.10.46
/// full-market off-screen collection; the 180-bar 1m
/// window and the 2.10.45 16 weight/sec cap stay).
///
/// Background collection is tiered by the combined
/// (Crypto+xyz) 24h-volume rank -- the same rank trunk
/// Wall/List print, never a second ranking source:
///   * 1m: top 48 only (#1-#48), off-screen included,
///     180 bars into SQLite, 30-minute incremental
///     refresh cycle;
///   * 5m: top 100 only (#1-#100; #49-#100 get 5m
///     background but no 1m background);
///   * #101 and beyond: NO background collection at
///     any TF. Viewing triggers the fetch instead --
///     Wall page cells, List/picker visible rows,
///     Single/Data focus, picker selection, Dock
///     showing coin all ride the visible lane at the
///     on-screen TF and cache into DB under the usual
///     rules (1m and >=5m stored, 3m memory-only).
///     A triggered fetch never enrols the coin in
///     background collection; only rising into the
///     top 48 / top 100 does, and falling out stops
///     background increments (stored rows stay, prune
///     unchanged -- nothing is deleted on rank exit).
///   * Watchlist coins are explicit user interest:
///     they collect at the top-48 tier (1m + 5m)
///     whatever their rank, as long as they are in
///     the ranked universe.
/// Other >=5m TFs fetch on demand when viewed and
/// cache then; 3m stays memory-only. The 1d daily
/// high/low lookup remains the focus-coin history
/// exception. Stored 1m is pruned to the newest 24h
/// per coin (latest 300 always kept).
///
/// Load maths (documented weight model, 60-point 5m
/// window): cold background = 48 x weight(180)=23
/// + 100 x weight(60)=21 = 1,104 + 2,100 = 3,204
/// weight (~3.8 min at the ~14/s bucket refill),
/// vs 2.10.46 full-market ~406 x 23 + ~406 x 21
/// = 17,864 (~21 min) -- about 82% less. Sustained:
/// 1m 48 x 21 / 30m = 0.56/s plus 5m 100 x 21 / 30m
/// = 1.17/s, ~1.7 weight/sec of background inside
/// the 16/s cap, vs ~4.7/s for 1m alone in 2.10.46.
pub const DB_MIN_CANDLE_TF_MS: i64 = 300_000; // 5m
pub const DB_BACKGROUND_TF: &str = "5m";
pub const DB_BACKGROUND_1M_TF: &str = "1m";
pub const ONE_MINUTE_VISIBLE_POINTS: usize = 180;
/// Off-screen 1m refresh cadence: a coin's stored 1m is
/// re-collected once its newest bar is this old.
pub const ONE_MINUTE_COLLECT_FRESH_MS: i64 = 1_800_000; // 30m
/// Stored-1m retention cap (prune): newest 24h per coin.
pub const ONE_MINUTE_KEEP_MS: i64 = 86_400_000; // 24h
/// Background-collection tiers by combined 24h-volume
/// rank (2.10.47): 1m collects the top 48, 5m the
/// top 100, #101+ is trigger-only. Watchlist coins
/// collect at the top-48 tier regardless of rank.
pub const BG_1M_TOP_N: usize = 48;
pub const BG_5M_TOP_N: usize = 100;

/// Whether background/history collection may collect
/// `tf` for a coin at combined rank `rank` (1-based;
/// 0 = unranked / universe not loaded). 1m needs
/// top-48 (or watchlist), 5m top-100 (or watchlist);
/// 1d is the focus-coin daily lookup exception and
/// is not rank-tiered. Every other TF never
/// background-collects (visible lane only). This is
/// the single tier gate: backfill, the periodic
/// re-collection scan and predictive prefetch all
/// pass through it, so a #101+ coin can only ever
/// arrive via a viewing trigger, and a coin that
/// falls out of its tier stops being re-queued.
pub fn bg_collects_rank_tf(rank: usize, tf: &str, watchlist: bool) -> bool {
    match tf {
        DB_BACKGROUND_1M_TF => watchlist || (1..=BG_1M_TOP_N).contains(&rank),
        DB_BACKGROUND_TF => watchlist || (1..=BG_5M_TOP_N).contains(&rank),
        "1d" => true,
        _ => false,
    }
}

/// The two background-collection sets from the ranked
/// universe (coins in combined-rank order, index+1 =
/// rank) plus the watchlist: (1m set, 5m set), each
/// in rank order. Watchlist coins inside the universe
/// join both sets whatever their rank; watchlist
/// names outside the universe collect nothing in the
/// background (no rank trunk entry -- they still
/// fetch on the visible lane when viewed). Rank
/// movement falls out naturally: recomputing the sets
/// after a meta refresh enrols risers and drops
/// fallers, no per-coin state to go stale.
pub fn bg_collect_sets(
    ranked_coins: &[String],
    watchlist: &[String],
) -> (Vec<String>, Vec<String>) {
    let mut one_m = Vec::new();
    let mut five_m = Vec::new();
    for (i, coin) in ranked_coins.iter().enumerate() {
        let rank = i + 1;
        let watched = watchlist.iter().any(|w| w == coin);
        if bg_collects_rank_tf(rank, DB_BACKGROUND_1M_TF, watched) {
            one_m.push(coin.clone());
        }
        if bg_collects_rank_tf(rank, DB_BACKGROUND_TF, watched) {
            five_m.push(coin.clone());
        }
    }
    (one_m, five_m)
}

/// Background dispatch band inside the 16/s cap
/// (2.10.47 priority: visible focus/visible lane --
/// including #101+ trigger fetches -- first, then
/// background 1m top-48, then background 5m top-100,
/// then other background). Lower = sooner; the pump
/// picks the first affordable request in band order,
/// so a queued 5m can never jump a queued 1m.
pub fn history_lane_band(tf: &str) -> u8 {
    match tf {
        DB_BACKGROUND_1M_TF => 0,
        DB_BACKGROUND_TF => 1,
        _ => 2,
    }
}

/// Whether candles at `tf` may persist in SQLite: 1m
/// (collected off-screen since 2.10.46) and >=5m; 3m
/// remains memory-only.
pub fn db_stores_candle_tf(tf: &str) -> bool {
    tf == DB_BACKGROUND_1M_TF || tf_millis(tf) >= DB_MIN_CANDLE_TF_MS
}

/// Whether a background/history request may collect `tf`
/// at all (TF gate; the rank tier gate is
/// `bg_collects_rank_tf`): tiered 1m, then tiered 5m,
/// plus the focus coin's on-demand 1d daily lookup.
/// Everything else is visible-lane on demand.
pub fn db_background_collects_tf(tf: &str) -> bool {
    tf == DB_BACKGROUND_1M_TF || tf == DB_BACKGROUND_TF || tf == "1d"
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
/// One 429 wave, one penalty (2.10.50): returns the new
/// (streak, cooldown_secs) only when no cooldown is already
/// running. A 24-wide page returning 24x 429 -- or meta and
/// candles 429ing together -- penalises once; the rest just
/// requeue. Before this a single burst drove the streak to
/// the 30s cap and recovery crawled behind drained tokens.
pub fn rate_429_penalty(streak: u32, cooling: bool) -> Option<(u32, u64)> {
    if cooling {
        None
    } else {
        let next = streak + 1;
        Some((next, rate_cooldown_secs(next)))
    }
}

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
/// flies 3-wide or 24-wide. Measured 2026-12-21 from this VM:
/// 24x60-point wall at 8-wide/50ms took 2.72s, at 12-wide/35ms
/// 1.81s, all 200s — latency, not weight, is what concurrency
/// buys. Cold start (2.10.49, 「冷機啟動如何最快」): the
/// visible lane flies the full 24-cell page in ONE
/// round-trip wave instead of two at 12-wide -- same
/// 504 weight, same token budget, same 16 weight/sec
/// sustained guarantee (initial bucket 520 already
/// covers the page; nothing is borrowed from the
/// 240/min reserved for HL web/app). Start credit
/// still paces starts at 12ms (~0.28s for 24). Background
/// history may fly 3-wide silently behind it, spending
/// only surplus above the reserve, inside the
/// 16 weight/sec shared-IP guarantee.
pub const VISIBLE_CANDLE_CONCURRENCY: usize = 24;
/// Start spacing (2.10.48): 35ms was never achieved --
/// the pump runs once per frame and the spacing gate
/// reset on every dispatch, so starts were one per
/// frame (~50ms at 60fps, 60ms on the queue wakeup),
/// 24 starts taking 1.2-1.44s before the last cell
/// even began. The pump now spends start credit
/// (dispatch_start_allowance) so spacing is a rate,
/// not a per-frame cap, and 12ms puts 24 starts in
/// ~0.28s -- two round-trip waves at 12-wide. Weight
/// tokens, not spacing, remain the real limit.
pub const VISIBLE_CANDLE_START_MS: u64 = 12;
pub const HISTORY_CANDLE_CONCURRENCY: usize = 3;
pub const HISTORY_CANDLE_START_MS: u64 = 150;
/// Total in-flight cap = one full Wall page (2.10.49);
/// background history only dispatches while the visible
/// queue is empty, so this never lets background work
/// crowd the screen -- it only stops unbounded socket
/// growth across lanes.
pub const TOTAL_CANDLE_CONCURRENCY: usize = 24;
/// Shared-IP guarantee (2.10.45, Yip: "排隊到16 保障
/// 電腦開 hl 可以不limited 就好"): the Terminal and the
/// user's own Hyperliquid web/app on the same PC share
/// ONE 1,200 weight/minute IP budget, so the Terminal
/// must not eat it all. The old 99% target (1,188/min,
/// 19.8/s, bucket capacity a full minute, visible
/// requests dispatching unconditionally into a -240
/// deficit) left the browser ~12 weight -- opening HL
/// beside the Terminal got rate-limited (429).
///
/// Now every Terminal REST lane queues under a hard
/// 16 weight/sec dispatch cap (960/min = 80%): meta is
/// pre-paid through the refill share below, candles /
/// Smart Money polls / recentTrades charge the one token
/// bucket. The remaining 4 weight/sec (240/min, 20%) is
/// guaranteed headroom for HL on the same machine --
/// the web app is mostly WebSocket, its REST bursts
/// (meta 20, candleSnapshot ~23) fit easily in 240/min.
///
/// Burst is capped too: bucket capacity 560 is one full
/// 24-coin Wall page (504) plus the focus coin, so even
/// a cold-start burst leaves >=640 of HL's bucket for
/// the browser, and the 4/s reserve rebuilds it. The
/// initial fill leaves room for the first meta pair
/// (40 weight, charged via the refill share). Visible
/// requests keep priority and a bounded overdraft
/// (below) so rendering stays first, but they QUEUE
/// past it instead of bursting through the guarantee;
/// DB cache paints instantly while the refresh queues.
pub const HL_WEIGHT_PER_MIN: f64 = 1200.0;
pub const HL_QUEUE_WEIGHT_PER_SEC: f64 = 16.0;
pub const HL_WEB_RESERVE_PER_MIN: f64 = 240.0; // 20% for HL web/app
pub const HL_WEIGHT_TARGET_PER_MIN: f64 = 960.0; // 16/s x 60 = 80%
pub const CANDLE_BUDGET_CAPACITY: f64 = 560.0;
pub const CANDLE_BUDGET_INITIAL: f64 = 520.0;
/// Background history spends only surplus above this
/// reserve (2.10.48: 336 = sixteen cheap 21-weight
/// requests; was 84). With the 168 visible overdraft
/// a page flip can always burst 336+168 = 504 = one
/// full 24-coin Wall page immediately, however deep
/// background collection is. Before this, background
/// 1m could also spend the overdraft (2.10.46) and
/// drained the bucket to the -147 floor between
/// visible dispatches; the next page then dispatched
/// at refill pace (14/s / 21 = 0.67 coins/s, tens of
/// seconds a page) -- the first page loaded slowly
/// even though its 504 weight "fit" the bucket.
/// Background sustained rate is refill-bound either
/// way; the reserve only parks tokens for the screen
/// (idle refill past capacity is wasted, which is
/// the price of an instant page inside the same
/// 16/s cap -- the 240/min HL-web guarantee is
/// untouched).
pub const CANDLE_BUDGET_HISTORY_RESERVE: f64 = 336.0;
/// Visible overdraft (2.10.45): a page flip may borrow
/// 168 weight (eight cheap requests) past an empty
/// bucket so the first cells refresh immediately, then
/// the rest queue at the 16/s cap. Worst-case Terminal
/// burst is capacity + overdraft = 728, still leaving
/// >=472 of HL's 1,200 bucket for the browser. The
/// deficit floor is the same bound: refill repays the
/// borrow before background lanes spend again, so the
/// sustained average never exceeds 16 weight/sec.
pub const CANDLE_BUDGET_VISIBLE_OVERDRAFT: f64 = 168.0;
pub const CANDLE_BUDGET_DEFICIT_FLOOR: f64 = -168.0;
/// (2.10.50: Smart Money polling and the Data-page
/// recentTrades seed were removed with their pages;
/// their weight charges and the smart reserve are
/// gone -- no phantom deduction. Remaining lanes keep
/// the same numbers: 16 weight/s cap, 336 history
/// reserve, 168 visible overdraft.)

/// Whether a visible candle request may dispatch now
/// under the 16/s guarantee: tokens plus the bounded
/// overdraft must cover the weight. 1m is no longer
/// best-effort surplus-only (2.10.46 priority): visible
/// 1m dispatches on the same terms as every other TF.
pub fn visible_dispatch_affordable(_tf: &str, tokens: f64, weight: f64) -> bool {
    tokens + CANDLE_BUDGET_VISIBLE_OVERDRAFT >= weight
}

/// Whether background history may dispatch now
/// (2.10.48, supersedes the 2.10.46 overdraft share):
/// 1m/5m tier collection spends ONLY surplus above
/// the 336 reserve and never touches the visible
/// overdraft, so the screen's page-flip burst
/// (reserve + overdraft = one full Wall page) is
/// always intact. The one exception is the 1d daily
/// high/low lookup: one user-triggered coin at a
/// time on the header, so it keeps visible terms
/// instead of waiting out a cold backfill.
pub fn history_dispatch_affordable(tf: &str, tokens: f64, weight: f64) -> bool {
    if tf == "1d" {
        tokens + CANDLE_BUDGET_VISIBLE_OVERDRAFT >= weight
    } else {
        tokens >= CANDLE_BUDGET_HISTORY_RESERVE + weight
    }
}

/// DB slow mode (2.10.60, Yip: "新增db 慢速按鈕模式"):
/// one switch that genuinely slows BACKGROUND DB
/// collection and writes -- it is not a label. Every
/// background pace below is read through
/// `db_slow_params` at the single dispatch/write
/// point, so toggling takes effect in the same frame
/// and toggling back restores normal pace with no
/// restart. Screen data is not in this struct on
/// purpose: the visible lane, WS push rendering and
/// the focus fetch keep their exact 2.10.59 terms,
/// and the 16 weight/sec cap plus the 240/min HL-web
/// reserve never move -- slow mode only ever spends
/// LESS of the same budget, it cannot borrow burst.
///
/// Normal -> slow, in numbers:
///   * history starts: 150ms apart, 3-wide ->
///     5,000ms apart, 1-wide. A typical 21-weight
///     history request therefore averages at most
///     ~4.2 weight/sec of background dispatch, vs
///     the ~14/sec bucket refill it could otherwise
///     soak up on a cold backfill. Cold tiered
///     backfill (~148 requests / ~3,204 weight,
///     2.10.47) stretches from ~3.8 min to ~12 min
///     of background dispatch (screen usable at
///     once either way, DB cache paints first).
///   * history reserve: 336 -> 448, so the surplus
///     burst background may spend halves (224 ->
///     112 of the 560 bucket); reserve + visible
///     overdraft grows, a page flip is never worse.
///   * tier freshness: 30m -> 60m for top-48 1m /
///     top-100 5m, halving sustained background
///     load from ~1.7 to ~0.85 weight/sec.
///   * tier re-scan 300s -> 600s, predictive
///     prefetch scan 6s -> 30s (fewer coverage
///     reads against SQLite, slower next-page
///     warming -- background only).
///   * WS dirty-candle DB flush 5s -> 15s and the
///     markets snapshot 60s -> 180s: the dirty map
///     coalesces per coin, so disk upserts drop
///     roughly 3x while rendering stays instant
///     (render-first, DB follows -- 2.10.35).
///   * rank_history sampling 5m -> 10m (26h keep
///     unchanged; the bubble label already shows
///     the true baseline age, so nothing poses as
///     fresher than it is).
/// Trade-off, honestly: background 1m/5m fill and
/// DB freshness lag further behind, cold-start
/// background preload takes ~3x longer, and a crash
/// can lose up to ~15s of WS last-candle writes
/// (vs ~5s). In exchange HL REST load and disk
/// writes from background work drop to roughly a
/// third / a half as itemised above.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DbSlowParams {
    pub history_concurrency: usize,
    pub history_start_ms: u64,
    pub history_reserve: f64,
    pub tier_fresh_ms: i64,
    pub tier_rescan_secs: u64,
    pub predictive_scan_secs: u64,
    pub ws_flush_ms: i64,
    pub markets_save_secs: u64,
    pub rank_sample_ms: i64,
    /// Nominal background dispatch ceiling used for
    /// the sidebar ETA (weight/sec). Normal mode is
    /// refill-bound, so this is the bucket refill;
    /// slow mode is start-spacing-bound (~4.2).
    pub eta_weight_per_sec: f64,
}

pub fn db_slow_params(slow: bool) -> DbSlowParams {
    if slow {
        DbSlowParams {
            history_concurrency: 1,
            history_start_ms: 5_000,
            history_reserve: 448.0,
            tier_fresh_ms: 3_600_000,
            tier_rescan_secs: 600,
            predictive_scan_secs: 30,
            ws_flush_ms: 15_000,
            markets_save_secs: 180,
            rank_sample_ms: 600_000,
            eta_weight_per_sec: 4.2,
        }
    } else {
        DbSlowParams {
            history_concurrency: HISTORY_CANDLE_CONCURRENCY,
            history_start_ms: HISTORY_CANDLE_START_MS,
            history_reserve: CANDLE_BUDGET_HISTORY_RESERVE,
            tier_fresh_ms: ONE_MINUTE_COLLECT_FRESH_MS,
            tier_rescan_secs: 300,
            predictive_scan_secs: 6,
            ws_flush_ms: 5_000,
            markets_save_secs: 60,
            rank_sample_ms: 300_000,
            eta_weight_per_sec: f64::INFINITY,
        }
    }
}

/// History affordability under an explicit reserve
/// (2.10.60 slow mode raises it). The 1d daily
/// high/low lookup keeps visible terms in both
/// modes: it is one user-triggered coin on the
/// header, not background collection.
pub fn history_dispatch_affordable_reserve(
    tf: &str,
    tokens: f64,
    weight: f64,
    reserve: f64,
) -> bool {
    if tf == "1d" {
        tokens + CANDLE_BUDGET_VISIBLE_OVERDRAFT >= weight
    } else {
        tokens >= reserve + weight
    }
}

/// Start-credit allowance (2.10.48): how many request
/// starts the pump may fire this round given the
/// last start was `behind_ms` ago. The old gate
/// (elapsed since last start >= spacing, reset per
/// dispatch, pump once per frame) capped starts at
/// one per frame whatever the spacing -- 24 visible
/// starts took 1.2-1.44s. Credit makes spacing a
/// true rate: a 60ms frame gap at 12ms spacing
/// earns 5 starts, capped so a long stall
/// cannot burst the whole queue at once (concurrency
/// and weight tokens still bound the rest).
pub fn dispatch_start_allowance(behind_ms: u64, spacing_ms: u64, cap: usize) -> usize {
    if spacing_ms == 0 {
        return cap;
    }
    ((behind_ms / spacing_ms) as usize).min(cap)
}

/// Whether a Wall/List cell still needs a REST candle
/// fetch (2.10.48 WS candle trunk). The visible 24
/// subscribe to HL WS `candle` at the current TF, so
/// the forming bar and every bar roll arrive by push
/// (zero REST weight) and the periodic REST refresh
/// -- 24 x 21 weight every bar roll, ~8.4 weight/s
/// sustained at 1m TF inside the 14/s refill -- is
/// only a gap healer: fetch when the window is short,
/// the last bar is older than the previous bar, WS
/// has not delivered for this coin, or the last REST
/// fetch is older than the heal interval. History
/// still comes from REST once (WS only pushes the
/// current/new bars, never the window).
/// `fetched_ago_ms` None = never REST-fetched this
/// session (DB cache only): heal once so a cache with
/// a silent middle gap cannot pose as fresh forever.
pub fn wall_candle_rest_needed(
    have_len: usize,
    want_points: usize,
    last_ts: Option<i64>,
    tf: &str,
    now_ms: i64,
    ws_candle_live: bool,
    fetched_ago_ms: Option<i64>,
) -> bool {
    let Some(last) = last_ts else { return true };
    if have_len == 0 {
        return true;
    }
    let step = tf_millis(tf).max(1);
    let current_bar = now_ms.div_euclid(step) * step;
    if last < current_bar - step {
        return true; // older than the previous bar: real gap
    }
    if have_len < want_points {
        // Short window (young coin / partial cache):
        // refetch at most every 2 minutes instead of
        // every meta refresh -- a coin younger than the
        // window can never reach want_points, and the
        // old len>=points freshness test requeued it
        // (full-window weight) every 20s forever.
        return fetched_ago_ms.map(|a| a >= 120_000).unwrap_or(true);
    }
    if !ws_candle_live {
        // No push cover: only the current bar counts
        // as fresh (the pre-2.10.48 rule).
        return last < current_bar;
    }
    // WS covers the forming bar + rolls; REST heals
    // gaps at most every 10 minutes per coin. A
    // never-fetched DB cache already holding the
    // current bar is trusted (the caller starts the
    // heal clock on first skip); one holding only
    // the previous bar heals once at startup.
    match fetched_ago_ms {
        Some(a) => a >= 600_000,
        None => last < current_bar,
    }
}

/// History freshness window (2.10.1): max(2 TF bars, 10 min).
/// At 1m/3m the old 2-bar window made predictive targets go
/// stale again ~2 minutes after filling, requeueing forever
/// and inflating prefetch_total so the % never settled.
/// Preload is a warm cache; the visible lane still fetches
/// incrementally on demand for true freshness.
pub fn history_fresh_window_ms(tf: &str) -> i64 {
    if tf == DB_BACKGROUND_1M_TF {
        // 30m: top-48 1m refresh maths (2.10.47) --
        // 48 coins x weight 21 per cycle is 0.56/s,
        // a small slice of the 16/s cap (2.10.46
        // full-market ~406 coins needed ~4.7/s).
        ONE_MINUTE_COLLECT_FRESH_MS
    } else if tf == DB_BACKGROUND_TF {
        // 30m (2.10.47): the top-100 5m background tier
        // refreshes on the same 30m cadence as 1m --
        // 100 x weight 21 / 1800s = 1.17/s sustained.
        // The generic 10m window would triple that for
        // a warm cache the visible lane tops up
        // instantly on view anyway.
        ONE_MINUTE_COLLECT_FRESH_MS
    } else {
        (tf_millis(tf) * 2).max(600_000)
    }
}
/// History freshness under DB slow mode (2.10.60):
/// the tiered 1m/5m window doubles 30m -> 60m,
/// halving sustained background load. Other TFs
/// keep the generic window in both modes (they are
/// on-demand, not background collection).
pub fn history_fresh_window_ms_slow(tf: &str, slow: bool) -> i64 {
    if slow && (tf == DB_BACKGROUND_1M_TF || tf == DB_BACKGROUND_TF) {
        db_slow_params(true).tier_fresh_ms
    } else {
        history_fresh_window_ms(tf)
    }
}

/// Estimated seconds to drain `weight` of queued history at
/// the candle refill rate (sidebar ETA, 2.10.1). Visible
/// spend stretches this; it is a floor, labelled as such.
pub fn prefetch_eta_secs(weight: f64, refresh_secs: u64) -> u64 {
    prefetch_eta_secs_slow(weight, refresh_secs, false)
}

/// Sidebar ETA under DB slow mode (2.10.60): the
/// drain rate is the slower of the bucket refill
/// and the slow dispatch ceiling (~4.2 weight/sec),
/// so the sidebar never promises normal pace while
/// slow mode is on.
pub fn prefetch_eta_secs_slow(weight: f64, refresh_secs: u64, slow: bool) -> u64 {
    if weight <= 0.0 { return 0; }
    let rate = candle_budget_refill_per_sec(refresh_secs)
        .min(db_slow_params(slow).eta_weight_per_sec);
    (weight / rate).ceil() as u64
}

/// Documented Hyperliquid weight for one candleSnapshot request
/// returning `points` candles: base 20, plus 1 per 60 items.
/// The scheduler charges the requested count (conservative when
/// a young coin returns fewer bars).
pub fn candle_request_weight(points: usize) -> f64 {
    20.0 + points.div_ceil(60) as f64
}

/// Sustainable bucket refill (weight/sec) under the
/// 16/s shared-IP guarantee (2.10.45): HL allows
/// 1,200/minute = 20/sec per IP; the Terminal queues
/// at 16/sec total and leaves 4/sec (240/min) for HL
/// web/app on the same machine. Two metaAndAssetCtxs
/// calls per refresh cost 40 weight, pre-paid here, so
/// the bucket (candles + Smart Money + recentTrades)
/// refills at 16 minus the meta share: 14/sec at the
/// default 20s refresh, 8/sec at 5s, ~15.87/sec at
/// 300s. Meta + bucket together therefore never
/// exceed 16 weight/sec sustained.
pub fn candle_budget_refill_per_sec(refresh_secs: u64) -> f64 {
    let meta_per_sec = 40.0 / refresh_secs.max(1) as f64;
    (HL_QUEUE_WEIGHT_PER_SEC - meta_per_sec).clamp(4.0, HL_QUEUE_WEIGHT_PER_SEC)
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
    fn db_candle_collection_policy_tiered_top48_top100() {
        // 1m persists (off-screen collection, 2.10.46);
        // 3m stays memory-only; >=5m persists.
        assert!(db_stores_candle_tf("1m"));
        assert!(!db_stores_candle_tf("3m"));
        for tf in ["5m", "15m", "30m", "1h", "4h", "1d"] {
            assert!(db_stores_candle_tf(tf), "{tf}");
        }
        // Background collection TF gate: tiered 1m + 5m
        // + 1d daily focus lookup; no other TF
        // pre-collects (rank tiers tested separately).
        assert!(db_background_collects_tf("1m"));
        assert!(db_background_collects_tf("5m"));
        assert!(db_background_collects_tf("1d"));
        for tf in ["3m", "15m", "30m", "1h", "4h"] {
            assert!(!db_background_collects_tf(tf), "{tf}");
        }
        // Refresh cadence maths inside the 16/s cap
        // (2.10.47 tiers): 1m top-48 and 5m top-100,
        // incremental weight 21, 30m cycle each.
        assert_eq!(history_fresh_window_ms("1m"), 1_800_000);
        assert_eq!(history_fresh_window_ms("5m"), 1_800_000);
        let bg_per_sec = (48.0 + 100.0) * candle_request_weight(32) / 1800.0;
        assert!(bg_per_sec < 1.8, "{bg_per_sec}");
        assert!(bg_per_sec + 2.0 < HL_QUEUE_WEIGHT_PER_SEC);
        // Cold background (60-point 5m window):
        // 48 x weight(180) + 100 x weight(60) = 3,204,
        // vs 2.10.46 full-market ~406 x 23 + ~406 x 21
        // = 17,864 -- over 80% less cold weight.
        let cold_new = 48.0 * candle_request_weight(180)
            + 100.0 * candle_request_weight(60);
        let cold_old = 406.0 * candle_request_weight(180)
            + 406.0 * candle_request_weight(60);
        assert_eq!(cold_new, 3_204.0);
        assert_eq!(cold_old, 17_864.0);
        assert!(cold_new < cold_old * 0.2);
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
    fn db_slow_mode_params_genuinely_slow_background() {
        // 2.10.60: every background pace is slower in
        // slow mode; normal mode is exactly 2.10.59.
        let n = db_slow_params(false);
        let s = db_slow_params(true);
        assert_eq!(n.history_concurrency, HISTORY_CANDLE_CONCURRENCY);
        assert_eq!(n.history_start_ms, HISTORY_CANDLE_START_MS);
        assert_eq!(n.history_reserve, CANDLE_BUDGET_HISTORY_RESERVE);
        assert_eq!(n.tier_fresh_ms, 1_800_000);
        assert_eq!(n.ws_flush_ms, 5_000);
        assert_eq!(n.rank_sample_ms, 300_000);
        assert!(s.history_concurrency < n.history_concurrency);
        assert_eq!(s.history_concurrency, 1);
        assert!(s.history_start_ms > n.history_start_ms);
        assert_eq!(s.history_start_ms, 5_000);
        assert!(s.history_reserve > n.history_reserve);
        // Surplus burst halves; screen burst intact.
        assert_eq!(CANDLE_BUDGET_CAPACITY - s.history_reserve, 112.0);
        assert_eq!(CANDLE_BUDGET_CAPACITY - n.history_reserve, 224.0);
        assert!(s.history_reserve + CANDLE_BUDGET_VISIBLE_OVERDRAFT >= 504.0);
        assert_eq!(s.tier_fresh_ms, 2 * n.tier_fresh_ms);
        assert_eq!(s.tier_rescan_secs, 2 * n.tier_rescan_secs);
        assert!(s.predictive_scan_secs > n.predictive_scan_secs);
        assert_eq!(s.ws_flush_ms, 3 * n.ws_flush_ms);
        assert_eq!(s.markets_save_secs, 3 * n.markets_save_secs);
        assert_eq!(s.rank_sample_ms, 2 * n.rank_sample_ms);
        // Dispatch ceiling: a 21-weight history request
        // every 5s is ~4.2 weight/sec, well under the
        // ~14/sec refill normal mode can soak up.
        let slow_rate = candle_request_weight(60)
            / (s.history_start_ms as f64 / 1000.0);
        assert!((slow_rate - 4.2).abs() < 0.01, "{slow_rate}");
        assert!(slow_rate < candle_budget_refill_per_sec(20) / 3.0);
        // The 16/s cap and 240/min reserve never move.
        assert_eq!(HL_QUEUE_WEIGHT_PER_SEC, 16.0);
        assert_eq!(HL_WEB_RESERVE_PER_MIN, 240.0);
        // Freshness: tiers double, other TFs unchanged.
        assert_eq!(history_fresh_window_ms_slow("1m", true), 3_600_000);
        assert_eq!(history_fresh_window_ms_slow("5m", true), 3_600_000);
        assert_eq!(history_fresh_window_ms_slow("1m", false), 1_800_000);
        assert_eq!(
            history_fresh_window_ms_slow("15m", true),
            history_fresh_window_ms("15m")
        );
        // Affordability: slow reserve is stricter for
        // background tiers; the 1d user lookup keeps
        // visible terms in both modes.
        let w = candle_request_weight(60);
        assert!(history_dispatch_affordable_reserve("5m", 336.0 + w, w, n.history_reserve));
        assert!(!history_dispatch_affordable_reserve("5m", 336.0 + w, w, s.history_reserve));
        assert!(history_dispatch_affordable_reserve("5m", 448.0 + w, w, s.history_reserve));
        assert!(history_dispatch_affordable_reserve("1d", 0.0, w, s.history_reserve));
        // Sidebar ETA stretches under slow mode and is
        // unchanged in normal mode.
        let cold = 3_204.0;
        assert_eq!(prefetch_eta_secs_slow(cold, 20, false), prefetch_eta_secs(cold, 20));
        assert!(prefetch_eta_secs_slow(cold, 20, true) > prefetch_eta_secs(cold, 20) * 2);
        assert_eq!(prefetch_eta_secs_slow(0.0, 20, true), 0);
    }

    #[test]
    fn bg_tier_boundaries_48_49_100_101() {
        // 1m tier: #48 in, #49 out (5m only there).
        assert!(bg_collects_rank_tf(1, "1m", false));
        assert!(bg_collects_rank_tf(48, "1m", false));
        assert!(!bg_collects_rank_tf(49, "1m", false));
        assert!(bg_collects_rank_tf(49, "5m", false));
        // 5m tier: #100 in, #101 trigger-only.
        assert!(bg_collects_rank_tf(100, "5m", false));
        assert!(!bg_collects_rank_tf(101, "5m", false));
        assert!(!bg_collects_rank_tf(101, "1m", false));
        assert!(!bg_collects_rank_tf(406, "1m", false));
        assert!(!bg_collects_rank_tf(406, "5m", false));
        // Unranked (universe not loaded) collects
        // nothing in the background at either tier.
        assert!(!bg_collects_rank_tf(0, "1m", false));
        assert!(!bg_collects_rank_tf(0, "5m", false));
        // Watchlist = top-48 tier at any rank.
        assert!(bg_collects_rank_tf(250, "1m", true));
        assert!(bg_collects_rank_tf(250, "5m", true));
        assert!(bg_collects_rank_tf(0, "1m", true));
        // 1d focus daily lookup is not rank-tiered;
        // other TFs never background-collect, even
        // for #1 / watchlist (visible lane only).
        assert!(bg_collects_rank_tf(300, "1d", false));
        for tf in ["3m", "15m", "30m", "1h", "4h"] {
            assert!(!bg_collects_rank_tf(1, tf, false), "{tf}");
            assert!(!bg_collects_rank_tf(1, tf, true), "{tf}");
        }
        assert_eq!(BG_1M_TOP_N, 48);
        assert_eq!(BG_5M_TOP_N, 100);
    }

    #[test]
    fn bg_collect_sets_rise_fall_and_watchlist() {
        let ranked: Vec<String> =
            (1..=150).map(|i| format!("C{i}")).collect();
        let (one, five) = bg_collect_sets(&ranked, &[]);
        assert_eq!(one.len(), 48);
        assert_eq!(one.first().map(|s| s.as_str()), Some("C1"));
        assert_eq!(one.last().map(|s| s.as_str()), Some("C48"));
        assert_eq!(five.len(), 100);
        assert_eq!(five.last().map(|s| s.as_str()), Some("C100"));
        // #49-#100: 5m background, no 1m background.
        assert!(five.contains(&"C49".to_string()));
        assert!(!one.contains(&"C49".to_string()));
        // #101+: in neither set (trigger-only); a
        // triggered fetch cannot enrol it -- the sets
        // are a pure function of rank + watchlist.
        assert!(!one.contains(&"C101".to_string()));
        assert!(!five.contains(&"C101".to_string()));
        // Watchlist #140 joins both sets, rank order
        // kept; unknown watchlist names join neither.
        let wl = vec!["C140".to_string(), "NOPE".to_string()];
        let (one, five) = bg_collect_sets(&ranked, &wl);
        assert_eq!(one.len(), 49);
        assert_eq!(five.len(), 101);
        assert_eq!(one.last().map(|s| s.as_str()), Some("C140"));
        assert!(!one.contains(&"NOPE".to_string()));
        // Rank movement: C49 rises to #48 (swap with
        // C48) -> enrols in 1m; C48 falls to #49 ->
        // drops out of 1m, stays in 5m. C101 rises to
        // #100 -> enrols in 5m; C100 falls out.
        let mut moved = ranked.clone();
        moved.swap(47, 48); // C49 <-> C48
        moved.swap(99, 100); // C101 <-> C100
        let (one, five) = bg_collect_sets(&moved, &[]);
        assert!(one.contains(&"C49".to_string()));
        assert!(!one.contains(&"C48".to_string()));
        assert!(five.contains(&"C48".to_string()));
        assert!(five.contains(&"C101".to_string()));
        assert!(!five.contains(&"C100".to_string()));
        assert_eq!(one.len(), 48);
        assert_eq!(five.len(), 100);
        // Small universe: everything is top tier.
        let small: Vec<String> =
            (1..=10).map(|i| format!("S{i}")).collect();
        let (one, five) = bg_collect_sets(&small, &[]);
        assert_eq!(one.len(), 10);
        assert_eq!(five.len(), 10);
    }

    #[test]
    fn history_lane_bands_1m_then_5m_then_other() {
        // Pump priority inside the 16/s cap (2.10.47):
        // visible lane first (pump order), then
        // background 1m top-48, 5m top-100, other.
        assert!(history_lane_band("1m") < history_lane_band("5m"));
        assert!(history_lane_band("5m") < history_lane_band("1d"));
        assert_eq!(history_lane_band("1d"), history_lane_band("15m"));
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
        // 16/s guarantee (2.10.45): Terminal queues at
        // 16 weight/sec = 960/min (80%); 240/min (20%)
        // stays guaranteed for HL web/app on the same PC.
        assert_eq!(HL_QUEUE_WEIGHT_PER_SEC, 16.0);
        assert_eq!(HL_WEIGHT_TARGET_PER_MIN, 960.0);
        assert_eq!(HL_WEB_RESERVE_PER_MIN, 240.0);
        assert_eq!(
            HL_WEIGHT_TARGET_PER_MIN + HL_WEB_RESERVE_PER_MIN,
            HL_WEIGHT_PER_MIN
        );
        // Bucket refill = 16 minus the meta share
        // (40 weight per refresh).
        assert!((candle_budget_refill_per_sec(20) - 14.0).abs() < 1e-9);
        assert!((candle_budget_refill_per_sec(5) - 8.0).abs() < 1e-9);
        assert!((candle_budget_refill_per_sec(300) - (16.0 - 40.0 / 300.0)).abs() < 1e-9);
        // Refill + meta share = 16/sec exactly, never more.
        assert!((candle_budget_refill_per_sec(20) + 2.0 - 16.0).abs() < 1e-9);
        assert!((candle_budget_refill_per_sec(5) + 8.0 - 16.0).abs() < 1e-9);
        // Burst cap: one Wall page (504) + focus fits the
        // bucket; capacity + overdraft still leaves the
        // browser >=472 of HL's 1,200.
        assert_eq!(CANDLE_BUDGET_CAPACITY, 560.0);
        assert_eq!(CANDLE_BUDGET_INITIAL, 520.0);
        assert!(504.0 + candle_request_weight(300) <= CANDLE_BUDGET_CAPACITY);
        assert!(
            HL_WEIGHT_PER_MIN
                - (CANDLE_BUDGET_CAPACITY + CANDLE_BUDGET_VISIBLE_OVERDRAFT)
                >= 472.0
        );
        assert_eq!(CANDLE_BUDGET_HISTORY_RESERVE, 336.0);
        // Reserve + overdraft = one full Wall page burst
        // (2.10.48 first-page guarantee).
        assert_eq!(
            CANDLE_BUDGET_HISTORY_RESERVE + CANDLE_BUDGET_VISIBLE_OVERDRAFT,
            24.0 * candle_request_weight(60)
        );
        assert_eq!(CANDLE_BUDGET_VISIBLE_OVERDRAFT, 168.0);
        assert_eq!(CANDLE_BUDGET_DEFICIT_FLOOR, -168.0);
    }

    #[test]
    fn queue_guarantee_dispatch_rules() {
        let w = candle_request_weight(60); // 21
        // Visible: empty bucket still flies on overdraft
        // (eight cheap requests), then queues.
        assert!(visible_dispatch_affordable("15m", 0.0, w));
        assert!(visible_dispatch_affordable("15m", -147.0, w));
        assert!(!visible_dispatch_affordable("15m", -148.0, w));
        assert!(!visible_dispatch_affordable("15m", CANDLE_BUDGET_DEFICIT_FLOOR, w));
        // Visible 1m is priority, not best-effort: same
        // bounded-overdraft terms as every other TF.
        assert!(visible_dispatch_affordable("1m", 0.0, w));
        assert!(visible_dispatch_affordable("1m", -147.0, w));
        assert!(!visible_dispatch_affordable("1m", -148.0, w));
        // Background tiers (2.10.48): surplus above the
        // 336 reserve only, never the visible overdraft
        // -- a page flip's 504 burst stays intact.
        assert!(!history_dispatch_affordable("1m", 0.0, w));
        assert!(!history_dispatch_affordable("1m", 336.0, w));
        assert!(history_dispatch_affordable("1m", 357.0, w));
        assert!(history_dispatch_affordable("5m", 357.0, w));
        assert!(!history_dispatch_affordable("5m", 356.0, w));
        // 1d daily lookup is one user-triggered coin:
        // visible terms.
        assert!(history_dispatch_affordable("1d", 0.0, w));
        assert!(!history_dispatch_affordable("1d", -148.0, w));
        // Simulated worst case: bucket full, visible
        // spends capacity + overdraft, background lanes
        // are parked long before that.
        let mut tokens = CANDLE_BUDGET_CAPACITY;
        let mut spent = 0.0;
        while visible_dispatch_affordable("15m", tokens, w) {
            tokens -= w;
            spent += w;
        }
        assert!(spent <= CANDLE_BUDGET_CAPACITY + CANDLE_BUDGET_VISIBLE_OVERDRAFT);
        assert!(!history_dispatch_affordable("5m", tokens, w));
    }

    #[test]
    fn dispatch_start_credit_and_ws_rest_skip() {
        // Start credit (2.10.48): spacing is a rate, not
        // one start per frame. 60ms frame gap at 12ms
        // spacing earns 6 starts; a long stall caps.
        assert_eq!(dispatch_start_allowance(0, 12, 12), 0);
        assert_eq!(dispatch_start_allowance(11, 12, 12), 0);
        assert_eq!(dispatch_start_allowance(12, 12, 12), 1);
        assert_eq!(dispatch_start_allowance(60, 12, 12), 5);
        assert_eq!(dispatch_start_allowance(10_000, 12, 12), 12);
        assert_eq!(dispatch_start_allowance(10_000, 150, 3), 3);
        // 24 starts at 12ms spacing fit in ~0.28s of
        // schedule (was 24 frames = 1.2-1.44s).
        assert_eq!(23 * VISIBLE_CANDLE_START_MS, 276);
        // WS candle skip (2.10.48): 1m TF, now mid-bar.
        let step = 60_000i64;
        let now = step * 100 + 30_000;
        let cur = step * 100;
        // Full window, current bar, WS live, healed
        // recently: no REST (the 8.4 weight/s saving).
        assert!(!wall_candle_rest_needed(180, 180, Some(cur), "1m", now, true, Some(60_000)));
        // Previous bar + WS live (quiet coin, no push
        // yet this bar): still covered.
        assert!(!wall_candle_rest_needed(180, 180, Some(cur - step), "1m", now, true, Some(60_000)));
        // Heal interval reached / never healed: fetch.
        assert!(wall_candle_rest_needed(180, 180, Some(cur), "1m", now, true, Some(600_000)));
        // Warm DB cache with the current bar: trusted,
        // no 504-weight startup refresh; prev-bar-only
        // cache heals once.
        assert!(!wall_candle_rest_needed(180, 180, Some(cur), "1m", now, true, None));
        assert!(wall_candle_rest_needed(180, 180, Some(cur - step), "1m", now, true, None));
        // No WS cover: previous bar is stale (old rule).
        assert!(wall_candle_rest_needed(180, 180, Some(cur - step), "1m", now, false, Some(0)));
        assert!(!wall_candle_rest_needed(180, 180, Some(cur), "1m", now, false, Some(0)));
        // Real gap / empty: always fetch.
        assert!(wall_candle_rest_needed(180, 180, Some(cur - 2 * step), "1m", now, true, Some(0)));
        assert!(wall_candle_rest_needed(0, 180, None, "1m", now, true, Some(0)));
        // Young coin short window: at most every 2m,
        // not every 20s meta refresh.
        assert!(!wall_candle_rest_needed(30, 60, Some(cur), "1m", now, true, Some(60_000)));
        assert!(wall_candle_rest_needed(30, 60, Some(cur), "1m", now, true, Some(120_000)));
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

#[cfg(test)]
mod rate_429_tests {
    use super::rate_429_penalty;
    #[test]
    fn wave_of_24_429s_penalises_once() {
        // Simulate a 24-wide page all returning 429, then
        // meta 429ing into the same cooldown.
        let mut streak = 0u32;
        let mut cooling = false;
        let mut penalties = 0;
        for _ in 0..25 {
            if let Some((next, secs)) = rate_429_penalty(streak, cooling) {
                streak = next;
                assert_eq!(secs, 5);
                cooling = true;
                penalties += 1;
            }
        }
        assert_eq!(penalties, 1);
        assert_eq!(streak, 1);
        // Cooldown expires, still limited: second penalty
        // escalates to 10s, third 20s, then 30s cap.
        cooling = false;
        let (s2, secs2) = rate_429_penalty(streak, cooling).unwrap();
        assert_eq!((s2, secs2), (2, 10));
        let (s3, secs3) = rate_429_penalty(s2, false).unwrap();
        assert_eq!((s3, secs3), (3, 20));
        let (s4, secs4) = rate_429_penalty(s3, false).unwrap();
        assert_eq!((s4, secs4), (4, 30));
        let (_, secs5) = rate_429_penalty(s4, false).unwrap();
        assert_eq!(secs5, 30);
    }
}
