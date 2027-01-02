//! Grid Ripple page (2.10.51, Yip: 加一個tab / grid
//! ripple / tab 2 / 和wall一樣配置 / 指出5m 15m 1h 4h
//! 變化的排序 / 作為尋找波動交易機會的 / 主要都是最近
//! 7日vol頭100 / 也根據3scope篩選).
//!
//! Wall-configured: same universal header (coin / market /
//! TF / points, one button per function), same scope/TF/
//! points trunk, same cell language (radius 8, #rank before
//! the coin, price / 24h% / vol $ + share), 24 cells a page
//! with the Wall pager, click selects, double-click opens
//! Single, hover is pure preview, same right-click menu,
//! selection frame idles out like the Wall.
//!
//! What is different is the pool and the signal: the top
//! 100 by trailing-7-day volume inside the current scope
//! (HL / Crypto / xyz / watchlist), each cell pointing out
//! its 5m/15m/1h/4h change and that change's amplitude
//! rank inside the pool, a volatility score, multi-horizon
//! resonance marks, ripple rings from the strongest cell
//! on the page, and a 5-second volatility-weighted raffle
//! event card explaining why the drawn coin is worth a
//! look. Uncalibrated indicator only -- not investment
//! advice, never an order, Long/Short wording only.
//!
//! Data: zero extra REST for the page itself. 7-day volume
//! and horizon reference closes come from the DB 5m trunk
//! on a background thread; live marks come from the same
//! meta/WS trunk as every other page. Coins whose DB
//! history is short are labelled (partial coverage / 24h
//! estimate) and queued for surplus-only history fill
//! under the existing 16 weight/s budget -- the screen
//! lane and the HL-web reserve are never touched.
//!
//! Cell face (2.10.55, Yip: "擺上面一列吧" / "下面出1m圖"
//! / "一列只出5m" / "懸浮顯示詳細 分鐘變動"): one data
//! row on top -- #rank, coin, price, the 5m change only
//! (24h% + volatility score join only on wide cells) --
//! and the last hour as a 1m candle chart below it,
//! captioned with its real basis ("1m·1h", the labelled
//! "5m·1h" fallback, the true span when short, or a
//! skeleton). 15m/1h/4h, 7-day volume and the detailed
//! per-minute changes (1/3/5/10/15/30/60m + per-minute
//! bars) live in the hover card. Chart bars come from
//! the same DB trunk on the pool-load thread (1m batch +
//! the 5m batch already loaded for references); pool
//! coins without fresh 1m queue a surplus-only 1m fill
//! (history lane, reserve-protected) and the next 60s
//! reload picks it up. Rendering never fetches and never
//! queries the DB.
//!
//! Alert card placement (2.10.56, Yip: "警報 擺在hover
//! 右邊" + top-right pin "這裏"): the fresh-alarm card
//! leaves the bottom strip and floats immediately
//! right of the hover detail card, top-aligned; at the
//! right edge the pair shifts left so the alarm hugs
//! the content right edge, still on the hover card's
//! right. With no hover it sits in the grid's top-right
//! corner. Same Foreground layer + picker/dropdown/
//! popup suppression as the hover card; click still
//! selects the coin and jumps to its page.
//!
//! Event card placement (2.10.59, Yip: event card to
//! the page top-right): the 5s raffle card leaves the
//! bottom strip (the grid takes the strip's height
//! back) and floats in the grid's top-right corner,
//! same anchor as the alarm corner. It is the lowest-
//! priority card -- alarm and hover placement are
//! unchanged and never move for it; on overlap the
//! event card yields below / left of them, and hides
//! rather than overlap when boxed in (narrow window).
//! Same Foreground layer + suppression; click still
//! selects the drawn coin and jumps to its page.
//!
//! Collapsed card blocks (2.10.61, Yip, with all three
//! cards floating over the grid: "這些卡收起來 縮成
//! 三個block 在右上角 懸浮才出現"): supersedes the
//! 2.10.56/2.10.59 floating placements above. The event
//! card, the hover detail card and the alarm card shrink
//! to three blocks in one row (event / detail / alarm,
//! alarm nearest the right edge); 2.10.66 (Yip: "擺上去")
//! the row lives in the header's right side, off the grid,
//! each naming its coin and direction/kind. Hovering a
//! block expands its full card below the row (right
//! edge aligned to its block, so the pointer travels
//! straight down onto it); leaving block + card
//! collapses it. Only one card expands at a time.
//! Hovering a cell no longer pops the detail card -- it
//! re-points the detail block (2.10.66: hover change or
//! selection, last event wins, never stale); a fresh
//! alarm / new raffle draw updates its
//! block without expanding. Card contents, click-to-
//! jump, alarm logic and suppression are unchanged.

use crate::*;
use std::sync::mpsc::channel;

/// One pool row as loaded by the background DB job: the
/// market snapshot at load time (live marks overlay it
/// each frame), its 7-day volume evidence + score, and
/// the reference close per horizon (None = no DB history
/// there yet, printed as an honest dash).
#[derive(Clone)]
pub(crate) struct RippleRow {
    pub(crate) item: TickerItem,
    pub(crate) vol7: Vol7,
    pub(crate) score: f64,
    pub(crate) refs: [Option<f64>; 4],
    /// Last-hour chart series (2.10.55): fresh DB 1m x60,
    /// else labelled DB 5m x12, else None (skeleton).
    pub(crate) spark: Option<(RippleSparkKind, Vec<Candle>)>,
}

/// Per-frame computed cell data (live mark applied).
pub(crate) struct RippleCell {
    pub(crate) market: Market,
    pub(crate) changes: [Option<f64>; 4],
    pub(crate) ranks: [Option<usize>; 4],
    pub(crate) volatility: Option<f64>,
    pub(crate) resonance: Option<bool>,
    pub(crate) direction: RippleDir,
    pub(crate) dir_basis: Option<usize>,
}

pub(crate) fn ripple_sort_label(sort: RippleSort, zh: bool) -> String {
    match sort {
        RippleSort::Volatility => {
            if zh { "波動".to_string() } else { "Volatility".to_string() }
        }
        RippleSort::Vol7d => {
            if zh { "7日量".to_string() } else { "7d volume".to_string() }
        }
        RippleSort::Vol24h => {
            if zh { "24h量".to_string() } else { "24h volume".to_string() }
        }
        RippleSort::Horizon(h) => {
            let label = ["5m", "15m", "1h", "4h"][h];
            if zh {
                format!("{label}變化")
            } else {
                format!("{label} change")
            }
        }
    }
}

fn horizon_label(h: usize) -> &'static str {
    ["5m", "15m", "1h", "4h"][h]
}

/// Resolve the event orb's drawn state (2.10.62 five
/// states; 2.10.63 the orb rides the event block's top
/// frame line and the expanded card keeps only the
/// label -- both resolve here so badge and label can
/// never disagree). HLTERMINAL_RIPPLE_ORB=calm|long|
/// short|violent|searching pins state/colour/agitation
/// and freezes phase at 1.2 for shots; otherwise the
/// caller integrates phase at the state's pace.
/// Returns (state, colour, agitation, label, pin phase).
fn resolve_event_orb(
    pal: &theme::Palette,
    state: OrbState,
    color: egui::Color32,
    agitation: f32,
    zh: bool,
) -> (OrbState, egui::Color32, f32, &'static str, Option<f32>) {
    let (state, color, agitation, pin) =
        match std::env::var("HLTERMINAL_RIPPLE_ORB").ok().as_deref() {
            Some("calm") => (OrbState::Calm, pal.accent, 0.1, Some(1.2)),
            Some("long") => (OrbState::Long, pal.up, 0.55, Some(1.2)),
            Some("short") => (OrbState::Short, pal.down, 0.55, Some(1.2)),
            Some("violent") => (OrbState::Violent, color, 0.95, Some(1.2)),
            Some("searching") => {
                (OrbState::Searching, pal.accent, 0.3, Some(1.2))
            }
            _ => (state, color, agitation, None),
        };
    let label = match (state, zh) {
        (OrbState::Calm, true) => "平靜",
        (OrbState::Calm, false) => "Calm",
        (OrbState::Long, _) => "Long",
        (OrbState::Short, _) => "Short",
        (OrbState::Violent, true) => "劇烈波動",
        (OrbState::Violent, false) => "Violent",
        (OrbState::Searching, true) => "搜尋中",
        (OrbState::Searching, false) => "Searching",
    };
    (state, color, agitation, label, pin)
}

/// A fired Grid Ripple alarm (2.10.53): the coin, its
/// classification, the horizon snapshot at fire time
/// (the card re-reads live numbers when the coin is
/// still in the pool), and when it fired. Rings run
/// ALARM_RIPPLE_MS; the cell marker + card stay readable
/// for ALARM_CARD_SECS so the user can see which cell
/// fired after the rings finish.
#[derive(Clone)]
pub(crate) struct ActiveRippleAlarm {
    pub(crate) coin: String,
    pub(crate) alarm: RippleAlarm,
    pub(crate) changes: [Option<f64>; 4],
    pub(crate) fired_at: Instant,
}

pub(crate) const ALARM_CARD_SECS: u64 = 90;

pub(crate) fn alarm_kind_label(kind: RippleAlarmKind, zh: bool) -> &'static str {
    match (kind, zh) {
        (RippleAlarmKind::Trend, true) => "順勢劇烈",
        (RippleAlarmKind::Counter, true) => "反向劇烈",
        (RippleAlarmKind::Breakout, true) => "突破劇烈",
        (RippleAlarmKind::Resonance, true) => "共振劇烈",
        (RippleAlarmKind::HourExtreme, true) => "1h劇烈",
        (RippleAlarmKind::Trend, false) => "Trend surge",
        (RippleAlarmKind::Counter, false) => "Counter surge",
        (RippleAlarmKind::Breakout, false) => "Breakout surge",
        (RippleAlarmKind::Resonance, false) => "Resonance surge",
        (RippleAlarmKind::HourExtreme, false) => "1h extreme",
    }
}

/// Short pill label for the cell top row (2.10.66):
/// the full English class name ("Resonance surge")
/// is what pressed into the 5m% on narrow cells; the
/// pill sheds to this before it sheds whole. Chinese
/// labels are already short. The alarm card/block
/// keep the full name.
pub(crate) fn alarm_kind_short_label(kind: RippleAlarmKind, zh: bool) -> &'static str {
    if zh {
        return alarm_kind_label(kind, true);
    }
    match kind {
        RippleAlarmKind::Trend => "Trend",
        RippleAlarmKind::Counter => "Counter",
        RippleAlarmKind::Breakout => "Breakout",
        RippleAlarmKind::Resonance => "Resonance",
        RippleAlarmKind::HourExtreme => "1h extreme",
    }
}

/// One-line intro per class + direction (user rule:
/// everything shown gets a plain intro). Every line
/// states the 1-4h short-term horizon and reads as an
/// opportunity hint -- never an entry instruction,
/// never a promise.
pub(crate) fn alarm_intro(kind: RippleAlarmKind, up: bool, zh: bool) -> &'static str {
    match (kind, up, zh) {
        (RippleAlarmKind::Trend, true, true) =>
            "1h升勢入面短線再急升，短線1–4h順勢延續機會提示",
        (RippleAlarmKind::Trend, false, true) =>
            "1h跌勢入面短線再急跌，短線1–4h順勢延續機會提示",
        (RippleAlarmKind::Counter, true, true) =>
            "1h跌勢入面短線急彈，短線1–4h反彈機會提示",
        (RippleAlarmKind::Counter, false, true) =>
            "1h升勢入面短線急回，短線1–4h回調機會提示",
        (RippleAlarmKind::Breakout, true, true) =>
            "1h平靜下短線急升突破，短線1–4h機會提示",
        (RippleAlarmKind::Breakout, false, true) =>
            "1h平靜下短線急跌突破，短線1–4h機會提示",
        (RippleAlarmKind::Resonance, true, true) =>
            "四周期同向向上兼劇烈，短線1–4h順勢機會提示",
        (RippleAlarmKind::Resonance, false, true) =>
            "四周期同向向下兼劇烈，短線1–4h順勢機會提示",
        (RippleAlarmKind::HourExtreme, true, true) =>
            "1h本身急升，短線1–4h機會提示（短周期未跟上）",
        (RippleAlarmKind::HourExtreme, false, true) =>
            "1h本身急跌，短線1–4h機會提示（短周期未跟上）",
        (RippleAlarmKind::Trend, true, false) =>
            "Sharp rise inside a rising 1h - short-term 1-4h continuation hint",
        (RippleAlarmKind::Trend, false, false) =>
            "Sharp fall inside a falling 1h - short-term 1-4h continuation hint",
        (RippleAlarmKind::Counter, true, false) =>
            "Sharp bounce against a falling 1h - short-term 1-4h rebound hint",
        (RippleAlarmKind::Counter, false, false) =>
            "Sharp pullback against a rising 1h - short-term 1-4h pullback hint",
        (RippleAlarmKind::Breakout, true, false) =>
            "Sharp rise breaking out of a flat 1h - short-term 1-4h hint",
        (RippleAlarmKind::Breakout, false, false) =>
            "Sharp fall breaking out of a flat 1h - short-term 1-4h hint",
        (RippleAlarmKind::Resonance, true, false) =>
            "All horizons aligned up and violent - short-term 1-4h trend hint",
        (RippleAlarmKind::Resonance, false, false) =>
            "All horizons aligned down and violent - short-term 1-4h trend hint",
        (RippleAlarmKind::HourExtreme, true, false) =>
            "The 1h itself surged - short-term 1-4h hint (short horizons not yet)",
        (RippleAlarmKind::HourExtreme, false, false) =>
            "The 1h itself dropped hard - short-term 1-4h hint (short horizons not yet)",
    }
}

/// Horizon % with adaptive precision: two decimals under
/// 1% (where the second decimal is the signal), one above.
fn fmt_horizon_pct(v: f64) -> String {
    if v.abs() < 1.0 {
        format!("{v:+.2}%")
    } else {
        format!("{v:+.1}%")
    }
}

impl App {
    /// Scope/watch key the loaded pool belongs to; a scope
    /// switch changes it and triggers a reload, so the
    /// grid never shows one scope's pool under another
    /// scope's header.
    pub(crate) fn ripple_key(&self) -> String {
        let (scope, watch) = ripple_effective_scope(self.scope, self.wall_watch);
        format!(
            "{}|{}|{}",
            scope.key(),
            watch,
            self.settings.watchlist.join(",")
        )
    }

    /// Live per-cell snapshot: marks from the all_markets
    /// trunk (same numbers the Wall/header print), changes
    /// vs the loaded reference closes, amplitude ranks and
    /// volatility across the whole pool.
    pub(crate) fn ripple_snapshot(&self) -> Vec<RippleCell> {
        let live: HashMap<&str, &Market> = self
            .all_markets
            .iter()
            .map(|t| (t.market.coin.as_str(), &t.market))
            .collect();
        let mut cells: Vec<RippleCell> = self
            .ripple_rows
            .iter()
            .map(|row| {
                let market = live
                    .get(row.item.market.coin.as_str())
                    .map(|m| (*m).clone())
                    .unwrap_or_else(|| row.item.market.clone());
                let mut changes = [None; 4];
                for h in 0..4 {
                    // DB 5m reference first; fall back to
                    // candles already in memory (Wall/Single
                    // trunk) so a fresh DB still shows
                    // horizons for coins already loaded.
                    // Zero extra REST either way.
                    let reference = row.refs[h]
                        .or_else(|| {
                            self.candles.get(&market.coin).and_then(|cs| {
                                let bars: Vec<(i64, f64)> =
                                    cs.iter().map(|c| (c.ts, c.close)).collect();
                                ripple_ref_from_candles(
                                    &bars,
                                    now_ms(),
                                    RIPPLE_HORIZONS_MIN[h],
                                )
                            })
                        })
                        // 2.10.66: the cell's own last-hour
                        // spark bars are the same DB trunk --
                        // a coin charting 1m data must not
                        // print "5m --" beside its own chart
                        // just because the 5m reference bar
                        // had a gap. Same tolerance rule.
                        .or_else(|| {
                            row.spark.as_ref().and_then(|(_, cs)| {
                                let bars: Vec<(i64, f64)> =
                                    cs.iter().map(|c| (c.ts, c.close)).collect();
                                ripple_ref_from_candles(
                                    &bars,
                                    now_ms(),
                                    RIPPLE_HORIZONS_MIN[h],
                                )
                            })
                        });
                    changes[h] = ripple_change_pct(market.price, reference);
                }
                let volatility = ripple_volatility(&changes);
                let resonance = ripple_resonance(&changes);
                let (direction, dir_basis) =
                    ripple_direction(&changes, market.change_24h_pct());
                RippleCell {
                    market,
                    changes,
                    ranks: [None; 4],
                    volatility,
                    resonance,
                    direction,
                    dir_basis,
                }
            })
            .collect();
        for h in 0..4 {
            let col: Vec<Option<f64>> = cells.iter().map(|c| c.changes[h]).collect();
            let ranks = ripple_amplitude_ranks(&col);
            for (cell, rank) in cells.iter_mut().zip(ranks) {
                cell.ranks[h] = rank;
            }
        }
        cells
    }

    pub(crate) fn ripple_display(&self, cells: &[RippleCell]) -> Vec<usize> {
        let vol7: Vec<f64> = self.ripple_rows.iter().map(|r| r.score).collect();
        let day: Vec<f64> = cells.iter().map(|c| c.market.day_volume).collect();
        let changes: Vec<[Option<f64>; 4]> = cells.iter().map(|c| c.changes).collect();
        let vol: Vec<Option<f64>> = cells.iter().map(|c| c.volatility).collect();
        ripple_display_order(cells.len(), self.ripple_sort, &vol7, &day, &changes, &vol)
    }

    /// Background pool load: 7-day volume aggregate + pool
    /// pick + horizon reference closes, all from the DB 5m
    /// trunk on its own connection. The UI thread never
    /// runs the aggregate and never waits on it.
    fn spawn_ripple_load(&mut self, key: String) {
        let (tx, rx) = channel::<(String, Vec<RippleRow>)>();
        self.ripple_rx = Some(rx);
        self.ripple_loading = true;
        let all = if self.all_markets.is_empty() {
            self.markets
                .iter()
                .enumerate()
                .map(|(i, m)| TickerItem {
                    market: m.clone(),
                    source: if m.is_xyz() { Scope::Xyz } else { Scope::Crypto },
                    rank: i + 1,
                })
                .collect::<Vec<_>>()
        } else {
            self.all_markets.clone()
        };
        let (scope, watch) = ripple_effective_scope(self.scope, self.wall_watch);
        let watchlist = self.settings.watchlist.clone();
        let db_path = self.db.path.clone();
        std::thread::spawn(move || {
            let rows = (|| -> Vec<RippleRow> {
                let Ok(mut db) = Db::open(db_path) else {
                    return Vec::new();
                };
                let now = now_ms();
                let vol7 = db.vol7_from_5m(now);
                let pool = ripple_pool(&all, &vol7, scope, watch, &watchlist);
                let coins: Vec<String> =
                    pool.iter().map(|r| r.0.market.coin.clone()).collect();
                // 60 x 5m bars cover the 4h reference with
                // room for the tolerance check; the same
                // batch is the labelled 5m chart fallback.
                let batch = db.load_candles_batch(&coins, "5m", 60);
                // 60 x 1m bars = the cell chart's last hour
                // (2.10.55), same DB trunk, same thread.
                let batch_1m = db.load_candles_batch(&coins, "1m", 60);
                pool.into_iter()
                    .map(|(item, v, score)| {
                        let empty: Vec<Candle> = Vec::new();
                        let cs = batch.get(&item.market.coin).unwrap_or(&empty);
                        let mut refs = [None; 4];
                        for h in 0..4 {
                            refs[h] = ripple_ref_close(cs, now, RIPPLE_HORIZONS_MIN[h]);
                        }
                        let one = batch_1m.get(&item.market.coin).unwrap_or(&empty);
                        let spark = ripple_spark_choice(one, cs, now);
                        RippleRow { item, vol7: v, score, refs, spark }
                    })
                    .collect()
            })();
            let _ = tx.send((key, rows));
        });
    }

    /// Synthetic preview seed (env-gated, shots only):
    /// HLTERMINAL_RIPPLE_SEED=1 builds deterministic rows
    /// from whatever universe is loaded so the page can be
    /// photographed offline. Labelled synthetic in reports;
    /// never persisted, never live data.
    fn seed_ripple_synthetic(&mut self) -> bool {
        if env_override("RIPPLE_SEED").as_deref() != Some("1") {
            return false;
        }
        if self.ripple_loaded_key == "synthetic" {
            return true;
        }
        let all = if self.all_markets.is_empty() {
            self.markets
                .iter()
                .enumerate()
                .map(|(i, m)| TickerItem {
                    market: m.clone(),
                    source: if m.is_xyz() { Scope::Xyz } else { Scope::Crypto },
                    rank: i + 1,
                })
                .collect::<Vec<_>>()
        } else {
            self.all_markets.clone()
        };
        if all.is_empty() {
            return false;
        }
        let vol7: HashMap<String, Vol7> = all
            .iter()
            .map(|t| {
                (
                    t.market.coin.clone(),
                    Vol7 {
                        measured_usd: t.market.day_volume * 6.8,
                        coverage_days: 7.0,
                    },
                )
            })
            .collect();
        let (eff_scope, eff_watch) =
            ripple_effective_scope(self.scope, self.wall_watch);
        let pool = ripple_pool(
            &all,
            &vol7,
            eff_scope,
            eff_watch,
            &self.settings.watchlist,
        );
        self.ripple_rows = pool
            .into_iter()
            .enumerate()
            .map(|(i, (item, v, score))| {
                // Deterministic pseudo-moves: a few strong
                // resonant movers, most quiet, some mixed.
                let f = i as f64;
                let base = ((f * 0.618_034).fract() - 0.5) * 2.0;
                let amp = if i % 17 == 3 {
                    2.2
                } else if i % 7 == 2 {
                    1.6
                } else {
                    0.5
                };
                let mut changes = [
                    base * amp * 0.35,
                    base * amp * 0.6,
                    base * amp,
                    base * amp * 1.7,
                ];
                // Most seed coins are mixed-direction; only
                // every fifth resonates, like a real pool.
                if i % 5 != 0 {
                    for h in 0..4 {
                        if (i + h) % 3 == 0 {
                            changes[h] *= -0.6;
                        }
                    }
                }
                // Alarm seed (2.10.53, synthetic shots):
                // the first three pool coins pin one
                // resonance, one counter and one trend
                // alarm so the alert card + wave + cell
                // markers can be photographed offline.
                // Every other seed coin stays under the
                // violent lines above.
                match i {
                    0 => changes = [1.3, 2.0, 3.8, 5.0],
                    1 => changes = [-1.4, -2.1, 2.2, 3.0],
                    2 => changes = [-1.2, -1.9, -2.6, 0.8],
                    _ => {}
                }
                let mut refs = [None; 4];
                for h in 0..4 {
                    // A couple of honest dashes in the seed.
                    if !(i % 23 == 5 && h == 3) {
                        refs[h] = Some(item.market.price / (1.0 + changes[h] / 100.0));
                    }
                }
                // Synthetic last-hour chart (2.10.55 shots):
                // deterministic walk ending at the mark,
                // drift matching the seeded 1h change. Most
                // rows chart 1m; every 13th is the labelled
                // 5m fallback and every 29th a skeleton, so
                // all three honesty states photograph.
                let spark = if i == 23 || i % 29 == 11 {
                    None
                } else {
                    let five = i % 13 == 6;
                    let (kind, n, bar_ms) = if five {
                        (RippleSparkKind::FiveMin, 12i64, 300_000i64)
                    } else {
                        (RippleSparkKind::OneMin, 60i64, 60_000i64)
                    };
                    let now = now_ms();
                    let drift = changes[2] / 100.0;
                    let cs: Vec<Candle> = (0..n)
                        .map(|j| {
                            let t = j as f64 / (n - 1) as f64;
                            let wave = ((j as f64 * 0.55 + f * 1.7).sin()
                                + (j as f64 * 0.21 + f).sin() * 0.6)
                                * 0.0018;
                            let px = item.market.price
                                * (1.0 - drift * (1.0 - t) + wave * (1.0 - t * 0.5));
                            Candle {
                                ts: now - (n - j) * bar_ms,
                                open: px,
                                high: px * 1.0012,
                                low: px * 0.9988,
                                close: px * (1.0 + drift / n as f64),
                                volume: 1000.0,
                            }
                        })
                        .collect();
                    Some((kind, cs))
                };
                RippleRow { item, vol7: v, score, refs, spark }
            })
            .collect();
        self.ripple_loaded_key = "synthetic".to_string();
        self.ripple_loading = false;
        self.ripple_refresh_at = Some(Instant::now() + Duration::from_secs(3600));
        true
    }

    fn poll_ripple_load(&mut self) {
        let key = self.ripple_key();
        if let Some(rx) = &self.ripple_rx {
            if let Ok((done_key, rows)) = rx.try_recv() {
                self.ripple_loading = false;
                self.ripple_rx = None;
                if done_key == key {
                    self.ripple_rows = rows;
                    self.ripple_loaded_key = key.clone();
                    self.ripple_refresh_at =
                        Some(Instant::now() + Duration::from_secs(60));
                    self.ripple_cursor =
                        self.ripple_cursor.min(self.ripple_rows.len().saturating_sub(1));
                    if let Some((coin, _)) = &self.ripple_raffle {
                        if !self.ripple_rows.iter().any(|r| &r.item.market.coin == coin) {
                            self.ripple_raffle = None;
                        }
                    }
                    // Surplus-only fill for short DB history
                    // (history lane: reserve-protected, never
                    // the screen lane, deduped by the queue
                    // trunk). The next 60s reload picks the
                    // filled bars up.
                    let missing: Vec<String> = self
                        .ripple_rows
                        .iter()
                        .filter(|r| {
                            r.vol7.coverage_days < 6.5 || r.refs.iter().any(|x| x.is_none())
                        })
                        .map(|r| r.item.market.coin.clone())
                        .collect();
                    for coin in missing {
                        self.queue_candles_tf(&coin, "5m", 60, false, true);
                    }
                    // Last-hour chart fill (2.10.55): pool
                    // coins whose chart is not fresh 1m
                    // queue a surplus-only 1m x60 fill; the
                    // next 60s reload charts it. Coins
                    // already charting fresh 1m queue
                    // nothing.
                    let now = now_ms();
                    let need_1m: Vec<String> = self
                        .ripple_rows
                        .iter()
                        .filter(|r| match &r.spark {
                            Some((RippleSparkKind::OneMin, cs)) => cs
                                .last()
                                .map(|c| now - c.ts > 10 * 60_000)
                                .unwrap_or(true),
                            _ => true,
                        })
                        .map(|r| r.item.market.coin.clone())
                        .collect();
                    for coin in need_1m {
                        self.queue_ripple_1m_fill(&coin);
                    }
                }
            }
        }
        if self.seed_ripple_synthetic() {
            return;
        }
        if !self.ripple_loading
            && (self.ripple_loaded_key != key
                || self
                    .ripple_refresh_at
                    .map(|t| Instant::now() >= t)
                    .unwrap_or(true))
            && (!self.all_markets.is_empty() || !self.markets.is_empty())
        {
            if self.ripple_loaded_key != key {
                // Scope changed: the old pool is the wrong
                // scope's answer -- clear rather than show
                // it under the new header while loading.
                self.ripple_rows.clear();
                self.ripple_raffle = None;
                self.ripple_page = 0;
                self.ripple_cursor = 0;
            }
            self.spawn_ripple_load(key);
        }
    }

    /// Alarm evaluation (2.10.53), called every frame
    /// from frame.rs but throttled to 1s here: classify
    /// the whole pool from the existing snapshot trunk
    /// (zero extra fetch), fire the strongest candidates
    /// through the cooldown gate, cap simultaneous
    /// rippling sources at ALARM_MAX_SOURCES. Off-page
    /// it only evaluates while the loaded pool is still
    /// fresh (inside its 60s reload window and matching
    /// the current scope) -- stale reference closes would
    /// misread horizons, so no badge is ever raised from
    /// stale data; the badge is the only off-page trace,
    /// no popups anywhere else.
    pub(crate) fn poll_ripple_alarms(&mut self) {
        self.ripple_alarms.retain(|a| {
            a.fired_at.elapsed() < Duration::from_secs(ALARM_CARD_SECS)
        });
        if self
            .ripple_alarm_check_at
            .map(|t| t.elapsed() < Duration::from_secs(1))
            .unwrap_or(false)
        {
            return;
        }
        self.ripple_alarm_check_at = Some(Instant::now());
        let on_page = self.view == View::Ripple;
        if on_page {
            self.ripple_alarm_unseen = 0;
        }
        let fresh = self.ripple_loaded_key == "synthetic"
            || (self.ripple_loaded_key == self.ripple_key()
                && self
                    .ripple_refresh_at
                    .map(|t| Instant::now() < t)
                    .unwrap_or(false));
        if self.ripple_rows.is_empty() || !fresh {
            return;
        }
        let cells = self.ripple_snapshot();
        let candidates: Vec<(usize, RippleAlarm)> = cells
            .iter()
            .enumerate()
            .filter_map(|(i, c)| ripple_alarm(&c.changes).map(|a| (i, a)))
            .collect();
        if candidates.is_empty() {
            return;
        }
        let order = ripple_alarm_select(&candidates, candidates.len());
        let now = now_ms();
        let mut batch_first: Option<ActiveRippleAlarm> = None;
        for idx in order {
            let rippling = self
                .ripple_alarms
                .iter()
                .filter(|a| {
                    a.fired_at.elapsed()
                        < Duration::from_millis(ALARM_RIPPLE_MS as u64)
                })
                .count();
            if rippling >= ALARM_MAX_SOURCES {
                break;
            }
            let Some((_, alarm)) =
                candidates.iter().find(|(i, _)| *i == idx)
            else {
                continue;
            };
            let alarm = *alarm;
            let coin = self.ripple_rows[idx].item.market.coin.clone();
            if self.ripple_alarms.iter().any(|a| a.coin == coin) {
                continue;
            }
            if !self.ripple_alarm_gate.admit(&coin, &alarm, now) {
                continue;
            }
            let active = ActiveRippleAlarm {
                coin,
                alarm,
                changes: cells[idx].changes,
                fired_at: Instant::now(),
            };
            self.ripple_alarms.push(active.clone());
            // The card shows the strongest of a batch
            // (first in firing order), not the weakest
            // one the loop happened to end on.
            if batch_first.is_none() {
                batch_first = Some(active);
            }
            if !on_page {
                self.ripple_alarm_unseen += 1;
            }
        }
        if let Some(first) = batch_first {
            self.ripple_last_alarm = Some(first);
        }
    }

    pub(crate) fn ui_ripple(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, texts: &i18n::T) {
        let zh = self.settings.lang == Lang::Zh;
        self.poll_ripple_load();
        // Wheel over the grid adjusts points, exactly like
        // the Wall (same state, same direction, clamp
        // 60-180); paging is PgUp/PgDn + the pager strip.
        let avail_rect = ui.available_rect_before_wrap();
        let pointer_over = ui
            .ctx()
            .input(|i| i.pointer.hover_pos())
            .map(|p| avail_rect.contains(p))
            .unwrap_or(false);
        // Collapsed card blocks (2.10.61; header row
        // 2.10.66, Yip: "擺上去"): geometry comes from
        // the header anchor ui_header measured this
        // frame (row 2 right side / narrow own row), so
        // it is known before the cells are drawn and no
        // grid cell sits under a block any more. The
        // pointer resting on the blocks (or on last
        // frame's expanded card) must not hover / click
        // / wheel the cell underneath, or the detail
        // coin would switch away under its own card.
        // Fallback (first frame, no anchor yet): the old
        // grid top-right, replaced next frame.
        let anchor = self.ripple_blocks_anchor.unwrap_or(avail_rect);
        let card_blocks: [Rect; 3] = ripple_card_blocks(
            (anchor.left(), anchor.top(), anchor.right(), anchor.bottom()),
            168.0,
            32.0,
            8.0,
        )
        .map(|(l, t, r, b)| Rect::from_min_max(Pos2::new(l, t), Pos2::new(r, b)));
        let pointer_pos = ui.ctx().input(|i| i.pointer.hover_pos());
        let pointer_on_cards = pointer_pos
            .map(|pt| {
                card_blocks.iter().any(|r| r.contains(pt))
                    || self
                        .ripple_expanded_card
                        .map(|(_, r)| r.contains(pt))
                        .unwrap_or(false)
            })
            .unwrap_or(false);
        if pointer_over {
            let mouse_input = ui.ctx().input(|i| {
                i.pointer.delta() != egui::Vec2::ZERO
                    || i.pointer.any_pressed()
                    || i.raw_scroll_delta.x.abs() > 0.01
                    || i.raw_scroll_delta.y.abs() > 0.01
            });
            if mouse_input {
                self.wall_mouse_input_at = Some(Instant::now());
            }
            let smooth_y = ui.ctx().input(|i| i.smooth_scroll_delta.y);
            if smooth_y != 0.0 && !pointer_on_cards {
                self.wheel_accum_px += smooth_y;
                let (points, remainder) =
                    wall_wheel_points(self.settings.points, self.wheel_accum_px);
                self.wheel_accum_px = remainder;
                self.wheel_set_points(points);
                ui.ctx().request_repaint();
            }
        }

        let cells = self.ripple_snapshot();
        let order = self.ripple_display(&cells);
        let pool_len = cells.len();
        let pages = wall_page_count(pool_len);
        self.ripple_page = wall_page_clamp(self.ripple_page, pool_len);
        let range = wall_page_range(self.ripple_page, pool_len);

        // Raffle: every 5s while the page is on screen,
        // volatility-weighted over the whole pool. The
        // card states the weighting; quiet coins keep a
        // base weight so the draw is not just the top mover
        // on repeat.
        if pool_len > 0 {
            let due = self
                .ripple_raffle
                .as_ref()
                .map(|(_, at)| at.elapsed() >= Duration::from_secs(5))
                .unwrap_or(true);
            if due {
                let weights: Vec<f64> = cells
                    .iter()
                    .map(|c| ripple_raffle_weight(c.volatility))
                    .collect();
                let nanos = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_nanos() as u64)
                    .unwrap_or(0);
                // xorshift mix so consecutive draws differ
                // even inside one timer tick.
                let mut x = nanos ^ (pool_len as u64).wrapping_mul(0x9E37_79B9);
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                let u = (x % 1_000_000) as f64 / 1_000_000.0;
                if let Some(idx) = ripple_raffle_pick(&weights, u) {
                    self.ripple_raffle = Some((
                        self.ripple_rows[idx].item.market.coin.clone(),
                        Instant::now(),
                    ));
                }
            }
            if let Some((_, at)) = &self.ripple_raffle {
                // 100ms cadence keeps the event block's
                // countdown bar (2.10.62) moving smoothly
                // and still lands the next draw on time.
                let remain = Duration::from_secs(5).saturating_sub(at.elapsed());
                ui.ctx().request_repaint_after(
                    remain.min(Duration::from_millis(100)).max(Duration::from_millis(16)),
                );
            }
        }

        let avail = avail_rect.size();
        let gap = 8.0;
        let note_h = 24.0;
        let cols = if avail.x >= 1150.0 { 6 } else { 4 };
        self.ripple_cols = cols;
        let rows = (24 + cols - 1) / cols;
        // No bottom event strip (2.10.59): the raffle
        // card floats top-right, the grid takes the
        // strip's 62px + gap back.
        let grid_h = (avail.y - note_h - gap).max(80.0);
        let cell_w = (avail.x - gap * (cols as f32 - 1.0)) / cols as f32;
        let cell_h = (grid_h - gap * (rows as f32 - 1.0)) / rows as f32;
        let origin = avail_rect.min;
        let grid_rect = Rect::from_min_size(origin, Vec2::new(avail.x, grid_h));

        // Selection frame idles out on the Wall rule
        // (2.10.24): input-timed, still mouse = no frame.
        let force_selection =
            std::env::var("HLTERMINAL_SELECTION").as_deref() == Ok("1");
        let cursor_alpha = if force_selection {
            1.0
        } else {
            let mouse = if pointer_over {
                wall_selection_alpha(
                    self.wall_mouse_input_at.map(|t| t.elapsed().as_secs_f32()),
                )
            } else {
                0.0
            };
            let key = wall_selection_alpha(
                self.wall_key_input_at.map(|t| t.elapsed().as_secs_f32()),
            );
            mouse.max(key)
        };
        if !force_selection && cursor_alpha > 0.0 {
            ui.ctx().request_repaint_after(Duration::from_millis(120));
        }

        // Pass 1: allocate + backgrounds (semantic tint by
        // 24h% amplitude, capped so text stays readable in
        // both themes; hover lifts one surface step like
        // the Wall, pure preview).
        struct Geom {
            rect: Rect,
            pool_idx: usize,
            resp: egui::Response,
        }
        let mut geoms: Vec<Geom> = Vec::new();
        // Alarm lookup for frames / markers / rings.
        let alarm_of = |coin: &str| -> Option<&ActiveRippleAlarm> {
            self.ripple_alarms.iter().find(|a| a.coin == coin)
        };
        for slot in 0..24usize {
            let Some(&pool_idx) = order.get(range.start + slot) else {
                break;
            };
            let (r, c) = (slot / cols, slot % cols);
            let rect = Rect::from_min_size(
                Pos2::new(
                    origin.x + c as f32 * (cell_w + gap),
                    origin.y + r as f32 * (cell_h + gap),
                ),
                Vec2::new(cell_w, cell_h),
            );
            let resp = ui.allocate_rect(rect, egui::Sense::click());
            let cell = &cells[pool_idx];
            let ch24 = cell.market.change_24h_pct();
            let tint_col = if ch24 >= 0.0 { pal.up } else { pal.down };
            let tint = ((ch24.abs() / 8.0).min(1.0) * 0.10) as f32;
            let ht = anim::hover_t(
                ui.ctx(),
                resp.id.with("ripple-hover"),
                resp.hovered(),
            );
            let base = anim::blend(pal.cell_bg, pal.raised_bg, ht);
            let fill = anim::blend(base, tint_col, tint);
            let painter = ui.painter_at(rect);
            painter.rect(
                rect,
                8.0,
                fill,
                egui::Stroke::new(1.0_f32, pal.hairline),
                egui::StrokeKind::Inside,
            );
            if let Some(up) = cell.resonance {
                // Resonance frame: semantic colour, inside
                // the cell rect, no second ring outside it.
                let col = if up { pal.up } else { pal.down };
                painter.rect_stroke(
                    rect.shrink(0.75),
                    7.25,
                    egui::Stroke::new(
                        1.5_f32,
                        egui::Color32::from_rgba_unmultiplied(
                            col.r(),
                            col.g(),
                            col.b(),
                            170,
                        ),
                    ),
                    egui::StrokeKind::Inside,
                );
            }
            if let Some(active) = alarm_of(&cell.market.coin) {
                // Alarm frame: 2px semantic frame inside
                // the cell rect (radius 8 language, no
                // second ring outside), stays while the
                // alert card is readable.
                let col = if active.alarm.up { pal.up } else { pal.down };
                painter.rect_stroke(
                    rect.shrink(1.0),
                    7.0,
                    egui::Stroke::new(2.0_f32, col),
                    egui::StrokeKind::Inside,
                );
            }
            geoms.push(Geom { rect, pool_idx, resp });
        }

        if pool_len == 0 {
            let painter = ui.painter_at(grid_rect);
            let msg = if self.ripple_loading {
                if zh {
                    "計緊最近7日量（DB 5m 主幹）…"
                } else {
                    "Measuring 7-day volume (DB 5m trunk)..."
                }
            } else if zh {
                "未有數據：等市場數據到咗先有池"
            } else {
                "No data yet: the pool appears once market data lands"
            };
            painter.text(
                grid_rect.center(),
                egui::Align2::CENTER_CENTER,
                msg,
                egui::FontId::proportional(13.0),
                pal.muted,
            );
            if self.ripple_loading {
                ui.ctx().request_repaint_after(Duration::from_millis(120));
            }
        }

        // Alarm cell wave (2.10.54; spring propagation
        // 2.10.57): the wave travels through the grid
        // itself -- source cell frame + fill lights
        // first, then Manhattan steps light in turn
        // (75ms/step, diamond), weaker per step, two
        // waves. Painted over the cell backgrounds and
        // under the pass-2 text, so numbers stay fully
        // readable; no circles over the cells (the
        // 2.10.53 concentric rings are retired -- Yip:
        // 不是這種 事grip ripple uiux 裡面看). A wave on
        // this page still always means an alarm fired.
        // Repaint only while a wave is running.
        let mut any_rippling = false;
        for active in &self.ripple_alarms {
            let age = active.fired_at.elapsed();
            if age >= Duration::from_millis(ALARM_RIPPLE_MS as u64) {
                continue;
            }
            let Some(src_slot) = geoms
                .iter()
                .position(|g| cells[g.pool_idx].market.coin == active.coin)
            else {
                continue;
            };
            any_rippling = true;
            let col = if active.alarm.up { pal.up } else { pal.down };
            let (src_r, src_c) = (src_slot / cols, src_slot % cols);
            for (slot, geom) in geoms.iter().enumerate() {
                let (r, c) = (slot / cols, slot % cols);
                let distance = r.abs_diff(src_r) + c.abs_diff(src_c);
                let painter = ui.painter_at(geom.rect);
                anim::ripple_cell_glow(
                    &painter,
                    geom.rect,
                    age.as_secs_f32(),
                    col,
                    RippleTier::Alarm,
                    active.alarm.strength,
                    distance,
                );
            }
        }
        if any_rippling {
            ui.ctx().request_repaint();
        }

        // Pass 2: one data row on top, last-hour chart
        // below (2.10.55), interaction per cell. The row
        // shows the 5m change only; 15m/1h/4h and the
        // per-minute detail are in the hover card.
        let mut action: Option<(wall::CellAction, usize)> = None;
        let raffle_coin = self.ripple_raffle.as_ref().map(|(c, _)| c.clone());
        let hover_env = std::env::var("HLTERMINAL_RIPPLE_HOVER").ok();
        let force_hover = hover_env.as_deref() == Some("1");
        let suppress_hover = hover_env.as_deref() == Some("0");
        // Shot hook: pin the hovered display slot so
        // Detail-follows-hover can be photographed with
        // two different slots (2.10.66).
        let force_hover_idx: Option<usize> =
            std::env::var("HLTERMINAL_RIPPLE_HOVER_IDX")
                .ok()
                .and_then(|v| v.parse().ok());
        let mut hovered: Option<(usize, Rect)> = None;
        for (gi, geom) in geoms.iter().enumerate() {
            let pool_idx = geom.pool_idx;
            let cell = &cells[pool_idx];
            let row = &self.ripple_rows[pool_idx];
            let rect = geom.rect;
            let painter = ui.painter_at(rect);
            // No shake (2.10.57): content never offsets;
            // the alarm cell wave above is the signal.
            let inner = rect.shrink(8.0);
            let sc = (rect.height() / 134.0).min(rect.width() / 200.0).clamp(0.62, 1.15);
            let measure = |text: &str, size: f32| -> f32 {
                ui.ctx().fonts(|f| {
                    f.layout_no_wrap(
                        text.to_string(),
                        egui::FontId::proportional(size),
                        pal.text,
                    )
                    .size()
                    .x
                })
            };
            let (data_h, chart_h) = ripple_cell_layout(inner.height(), sc);
            let tier = ripple_top_tier(inner.width());
            let y1 = inner.top() + data_h / 2.0;
            // --- Top row: #rank COIN [pill] price [24h%]
            //     [vol score] ... 5m % #rank (right) ---
            // Measured shedding: vol score first, then
            // 24h%, then the resonance pill, then the 5m
            // rank; coin auto-fits; price and the 5m %
            // never shed, nothing truncates.
            let rank_text = format!("#{}", pool_idx + 1);
            let coin_text = cell.market.short_name().to_string();
            let price_text = fmt_price(cell.market.price);
            let ch24 = cell.market.change_24h_pct();
            let ch24_text = format!("24h {}", fmt_pct(ch24));
            let vol_text = match cell.volatility {
                Some(v) => {
                    if zh { format!("波動 {v:.2}") } else { format!("vol {v:.2}") }
                }
                None => {
                    if zh { "波動 —".to_string() } else { "vol —".to_string() }
                }
            };
            let cell_alarm = alarm_of(&cell.market.coin);
            let pill: Option<(String, egui::Color32, bool)> =
                if let Some(active) = cell_alarm {
                    Some((
                        alarm_kind_label(active.alarm.kind, zh).to_string(),
                        if active.alarm.up { pal.up } else { pal.down },
                        true,
                    ))
                } else if let Some(up) = cell.resonance {
                    Some((
                        if zh { "共振".to_string() } else { "resonance".to_string() },
                        if up { pal.up } else { pal.down },
                        false,
                    ))
                } else {
                    None
                };
            // 5m missing is stated, not a bare dash
            // (2.10.66): no reference close yet, fill queued.
            let five_text = match cell.changes[0] {
                Some(v) => format!("5m {}", fmt_horizon_pct(v)),
                None => {
                    if zh { "5m 未補".to_string() } else { "5m pending".to_string() }
                }
            };
            let five_rank_text = cell.ranks[0].map(|r| format!("#{r}"));
            let gap = 7.0 * sc;
            let w_rank = measure(&rank_text, 11.5 * sc);
            let w_ch24 = measure(&ch24_text, 11.0 * sc);
            let w_vol = measure(&vol_text, 10.5 * sc);
            let w_five = measure(&five_text, 12.5 * sc);
            // Right block first (2.10.66 pill-overlap fix,
            // Yip's "Resonance surge" shot): the 5m% is
            // reserved on the right BEFORE the left flow
            // is laid out, and every left segment must fit
            // the remaining budget. The old flow drew
            // rank/coin/pill/price left-to-right with the
            // coin shrink floored at 9.5pt -- once the
            // floor was hit the pill simply ran into the
            // right-aligned 5m%. Priority now: 5m% and
            // price never shed; pill shortens, then sheds
            // whole; 24h%/vol shed before the pill.
            let mut w_five_rank = five_rank_text
                .as_ref()
                .map(|t| measure(t, 10.0 * sc) + 4.0 * sc)
                .unwrap_or(0.0);
            if tier == RippleTopTier::Minimal {
                w_five_rank = 0.0;
            }
            let mut left_budget = inner.width() - w_five - w_five_rank - gap;
            if left_budget < w_rank + gap + 40.0 {
                // Even the 5m rank sheds before price does.
                w_five_rank = 0.0;
                left_budget = inner.width() - w_five - gap;
            }
            let show_five_rank = w_five_rank > 0.0;
            // Coin + price are the protected pair: shrink
            // the coin first, then the price, until both
            // fit the budget beside the rank.
            let mut coin_size = 15.0 * sc;
            let mut price_size = 13.0 * sc;
            while coin_size > 8.5
                && w_rank + gap + measure(&coin_text, coin_size) + gap
                    + measure(&price_text, price_size)
                    > left_budget
            {
                coin_size -= 0.5;
            }
            while price_size > 10.0
                && w_rank + gap + measure(&coin_text, coin_size) + gap
                    + measure(&price_text, price_size)
                    > left_budget
            {
                price_size -= 0.5;
            }
            let w_coin = measure(&coin_text, coin_size);
            let w_price = measure(&price_text, price_size);
            let mut used = w_rank + gap + w_coin + gap + w_price;
            // Pill: full label, then short label, then
            // smaller -- only while it fits the budget.
            let mut pill_draw: Option<(String, egui::Color32, bool, f32, f32)> = None;
            if let Some((label, col, is_alarm)) = &pill {
                let short = if *is_alarm {
                    cell_alarm
                        .map(|a| alarm_kind_short_label(a.alarm.kind, zh).to_string())
                        .unwrap_or_else(|| label.clone())
                } else {
                    label.clone()
                };
                for (text, size) in [
                    (label.clone(), 10.0 * sc),
                    (short.clone(), 10.0 * sc),
                    (short, 9.0 * sc),
                ] {
                    let w = measure(&text, size) + 10.0;
                    if used + gap + w <= left_budget {
                        pill_draw = Some((text, *col, *is_alarm, size, w));
                        used += gap + w;
                        break;
                    }
                }
            }
            let show_ch24 = tier == RippleTopTier::Full
                && used + gap + w_ch24 <= left_budget;
            if show_ch24 {
                used += gap + w_ch24;
            }
            let show_vol = tier == RippleTopTier::Full
                && used + gap + w_vol <= left_budget;
            let mut x = inner.left();
            painter.text(
                Pos2::new(x, y1),
                egui::Align2::LEFT_CENTER,
                &rank_text,
                egui::FontId::proportional(11.5 * sc),
                pal.faint,
            );
            x += w_rank + gap;
            painter.text(
                Pos2::new(x, y1),
                egui::Align2::LEFT_CENTER,
                &coin_text,
                egui::FontId::proportional(coin_size),
                pal.text,
            );
            x += w_coin + gap;
            painter.text(
                Pos2::new(x, y1),
                egui::Align2::LEFT_CENTER,
                &price_text,
                egui::FontId::proportional(price_size),
                pal.text,
            );
            x += w_price + gap;
            if let Some((label, col, is_alarm, size, w_pill)) = &pill_draw {
                let pill_rect = Rect::from_min_size(
                    Pos2::new(x, y1 - 8.0 * sc),
                    Vec2::new(*w_pill, 16.0 * sc),
                );
                painter.rect_filled(
                    pill_rect,
                    8.0,
                    egui::Color32::from_rgba_unmultiplied(
                        col.r(),
                        col.g(),
                        col.b(),
                        if pal.dark {
                            if *is_alarm { 64 } else { 46 }
                        } else if *is_alarm {
                            48
                        } else {
                            34
                        },
                    ),
                );
                if *is_alarm {
                    painter.rect_stroke(
                        pill_rect,
                        8.0,
                        egui::Stroke::new(1.0_f32, *col),
                        egui::StrokeKind::Inside,
                    );
                }
                painter.text(
                    pill_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(*size),
                    *col,
                );
                x += w_pill + gap;
            }
            if show_ch24 {
                painter.text(
                    Pos2::new(x, y1),
                    egui::Align2::LEFT_CENTER,
                    &ch24_text,
                    egui::FontId::proportional(11.0 * sc),
                    if ch24 >= 0.0 { pal.up } else { pal.down },
                );
                x += w_ch24 + gap;
            }
            if show_vol {
                painter.text(
                    Pos2::new(x, y1),
                    egui::Align2::LEFT_CENTER,
                    &vol_text,
                    egui::FontId::proportional(10.5 * sc),
                    pal.muted,
                );
            }
            // 5m block right-aligned in its reserved
            // space: the one horizon on the cell face.
            let five_col = match cell.changes[0] {
                Some(v) if v >= 0.0 => pal.up,
                Some(_) => pal.down,
                None => pal.faint,
            };
            let mut rx = inner.right();
            if show_five_rank {
                if let Some(t) = &five_rank_text {
                    painter.text(
                        Pos2::new(rx, y1),
                        egui::Align2::RIGHT_CENTER,
                        t,
                        egui::FontId::proportional(10.0 * sc),
                        pal.faint,
                    );
                    rx -= measure(t, 10.0 * sc) + 4.0 * sc;
                }
            }
            painter.text(
                Pos2::new(rx, y1),
                egui::Align2::RIGHT_CENTER,
                &five_text,
                egui::FontId::proportional(12.5 * sc),
                five_col,
            );
            // --- Chart below: last hour, 1m candles ---
            if chart_h > 0.0 {
                let chart_rect = Rect::from_min_size(
                    Pos2::new(inner.left(), inner.top() + data_h + 4.0 * sc),
                    Vec2::new(inner.width(), chart_h),
                );
                painter.rect(
                    chart_rect,
                    8.0,
                    pal.inset_bg,
                    egui::Stroke::new(1.0_f32, pal.hairline),
                    egui::StrokeKind::Inside,
                );
                let cap_h = (14.0 * sc).min(chart_h * 0.4);
                let now = now_ms();
                match &row.spark {
                    Some((kind, cs)) => {
                        let label = ripple_spark_label(*kind, cs, now);
                        painter.text(
                            Pos2::new(chart_rect.left() + 6.0, chart_rect.top() + cap_h / 2.0),
                            egui::Align2::LEFT_CENTER,
                            &label,
                            egui::FontId::proportional(9.5 * sc),
                            pal.faint,
                        );
                        // Window change of the chart itself,
                        // right of the caption.
                        if let (Some(first), Some(last)) = (cs.first(), cs.last()) {
                            if first.open > 0.0 {
                                let win = (cell.market.price / first.open - 1.0) * 100.0;
                                let _ = last;
                                painter.text(
                                    Pos2::new(
                                        chart_rect.right() - 6.0,
                                        chart_rect.top() + cap_h / 2.0,
                                    ),
                                    egui::Align2::RIGHT_CENTER,
                                    fmt_horizon_pct(win),
                                    egui::FontId::proportional(9.5 * sc),
                                    if win >= 0.0 { pal.up } else { pal.down },
                                );
                            }
                        }
                        let plot = Rect::from_min_max(
                            Pos2::new(chart_rect.left() + 4.0, chart_rect.top() + cap_h),
                            Pos2::new(chart_rect.right() - 4.0, chart_rect.bottom() - 3.0),
                        );
                        if plot.height() >= 10.0 {
                            let live_cs = ripple_spark_with_live(
                                cs,
                                cell.market.price,
                                now,
                                *kind,
                            );
                            chart::draw_mini_candles(&painter, plot, &live_cs, pal);
                        }
                    }
                    None => {
                        // Skeleton: caption + honest empty
                        // state, no invented line.
                        painter.text(
                            Pos2::new(chart_rect.left() + 6.0, chart_rect.top() + cap_h / 2.0),
                            egui::Align2::LEFT_CENTER,
                            "1m·1h",
                            egui::FontId::proportional(9.5 * sc),
                            pal.faint,
                        );
                        let mid_y = chart_rect.top() + cap_h
                            + (chart_rect.height() - cap_h) / 2.0;
                        for dy in [-8.0_f32, 0.0, 8.0] {
                            let y = mid_y + dy * sc;
                            if y > chart_rect.top() + cap_h && y < chart_rect.bottom() - 2.0 {
                                painter.line_segment(
                                    [
                                        Pos2::new(chart_rect.left() + 10.0, y),
                                        Pos2::new(chart_rect.right() - 10.0, y),
                                    ],
                                    egui::Stroke::new(1.0_f32, pal.hairline),
                                );
                            }
                        }
                        painter.text(
                            Pos2::new(chart_rect.center().x, mid_y),
                            egui::Align2::CENTER_CENTER,
                            if zh { "未有分鐘數據·補緊" } else { "no minute data yet" },
                            egui::FontId::proportional(10.0 * sc),
                            pal.muted,
                        );
                    }
                }
            }
            // Watchlist star, Wall position.
            if self.settings.watchlist.iter().any(|c| c == &cell.market.coin) {
                painter.text(
                    Pos2::new(rect.right() - 12.0, rect.bottom() - 12.0),
                    egui::Align2::CENTER_CENTER,
                    "★",
                    egui::FontId::proportional(13.0),
                    pal.accent,
                );
            }
            // Raffle marker on the drawn coin's cell.
            if raffle_coin.as_deref() == Some(cell.market.coin.as_str()) {
                painter.circle_filled(
                    Pos2::new(rect.left() + 10.0, rect.top() + 10.0),
                    3.5,
                    pal.accent,
                );
                painter.circle_stroke(
                    Pos2::new(rect.left() + 10.0, rect.top() + 10.0),
                    6.5,
                    egui::Stroke::new(1.4_f32, pal.accent),
                );
            }
            // Hover by geometry (2.10.66 Detail fix):
            // the cell under the pointer is the hovered
            // cell, full stop. resp.hovered() could be
            // stolen by foreground Areas (blocks / cards
            // / menus registered over the grid), leaving
            // Detail stuck on a stale coin while the
            // mouse had clearly moved on. Clicks still
            // go through the cell response.
            if force_hover_idx == Some(gi) || (force_hover && gi == 0) {
                hovered = Some((pool_idx, rect));
            } else if !force_hover
                && force_hover_idx.is_none()
                && !suppress_hover
                && !pointer_on_cards
                && pointer_pos.map(|pt| rect.contains(pt)).unwrap_or(false)
            {
                hovered = Some((pool_idx, rect));
            }
            // Interaction: same contract as a Wall cell.
            let starred = self.settings.watchlist.iter().any(|c| c == &cell.market.coin);
            let mut cell_action = match click_intent(
                geom.resp.clicked(),
                geom.resp.double_clicked(),
            ) {
                2 => wall::CellAction::Open,
                1 => wall::CellAction::Select,
                _ => wall::CellAction::None,
            };
            let menu = |ui: &mut egui::Ui| {
                if wall::menu_item(ui, pal, 0, texts.open_hl, true, true) {
                    cell_action = wall::CellAction::OpenHl;
                    ui.close();
                }
                if wall::menu_item(
                    ui,
                    pal,
                    2,
                    if starred { texts.remove_watch } else { texts.add_watch },
                    false,
                    false,
                ) {
                    cell_action = wall::CellAction::ToggleWatch;
                    ui.close();
                }
                if wall::menu_item(ui, pal, 4, texts.copy_coin, false, false) {
                    cell_action = wall::CellAction::CopyCoin;
                    ui.close();
                }
            };
            if !pointer_on_cards {
                geom.resp.context_menu(menu);
            }
            if cell_action != wall::CellAction::None {
                action = Some((cell_action, pool_idx));
            }
        }

        // Collapsed card blocks (2.10.61; header row
        // 2.10.66): three blocks at the header's right
        // (event / detail / alarm); hovering a block
        // expands its full card below the row, leaving
        // collapses it. Hovering a cell re-points the
        // detail block (selection does too, 2.10.66),
        // a fresh alarm / new draw only updates its
        // block -- nothing pops over the grid by itself.
        let mut alarm_clicked = false;
        let mut event_clicked = false;
        let alarm_fresh = self
            .ripple_last_alarm
            .as_ref()
            .map(|a| {
                a.fired_at.elapsed() < Duration::from_secs(ALARM_CARD_SECS)
                    && self.ripple_rows.iter().any(|r| r.item.market.coin == a.coin)
            })
            .unwrap_or(false);
        // Detail follows the last event (2.10.66, Yip:
        // "Detail 未跟鼠標定選定需要查"): hovering a
        // NEW cell re-points it immediately; selection
        // (click / arrows / card jump, via
        // select_focus_coin) re-points it too. A resting
        // mouse does not re-assert its cell over a
        // keyboard selection, and travelling from a cell
        // up to the Detail block keeps that cell's coin
        // in the card being read. Root cause of the
        // stale coin: only hover ever wrote this field,
        // selection never did, and hover itself could
        // be suppressed/stolen (blocks over the top row,
        // resp.hovered layer stealing).
        let hover_coin = hovered.map(|(pool_idx, _)| {
            self.ripple_rows[pool_idx].item.market.coin.clone()
        });
        if hover_coin.is_some() && hover_coin != self.ripple_hover_coin {
            self.ripple_detail_coin = hover_coin.clone();
        }
        self.ripple_hover_coin = hover_coin;
        // Screenshot hooks: HLTERMINAL_RIPPLE_CARD=
        // event|detail|alarm|none pins one open / all
        // shut; the older HLTERMINAL_RIPPLE_HOVER=1|0
        // pins detail / none.
        let forced: Option<Option<u8>> =
            match std::env::var("HLTERMINAL_RIPPLE_CARD").ok().as_deref() {
                Some("event") => Some(Some(0)),
                Some("detail") => Some(Some(1)),
                Some("alarm") => Some(Some(2)),
                Some("none") => Some(None),
                _ if force_hover => Some(Some(1)),
                _ if suppress_hover => Some(None),
                _ => None,
            };
        // Detail coin: the last hover/selection event's
        // coin; before either, the selected (cursor)
        // coin -- Detail always names the coin the user
        // is looking at or has selected, never a stale
        // one and never an empty hint while a selection
        // exists (2.10.66, supersedes the 2.10.62
        // hover-only hint).
        let detail_idx = self
            .ripple_detail_coin
            .as_ref()
            .and_then(|coin| {
                self.ripple_rows
                    .iter()
                    .position(|r| &r.item.market.coin == coin)
            })
            .or_else(|| {
                if pool_len > 0 {
                    Some(self.ripple_cursor.min(pool_len - 1))
                } else {
                    None
                }
            });
        let available = [pool_len > 0, detail_idx.is_some(), alarm_fresh];
        let hover_block = pointer_pos.and_then(|pt| {
            card_blocks
                .iter()
                .position(|r| r.contains(pt))
                .map(|i| i as u8)
        });
        // Hover dwell (2.10.62): the candidate block must
        // be hovered RIPPLE_BLOCK_DWELL_MS before its
        // card expands, so sweeping across the row never
        // flashes cards; the hover frame still reacts
        // instantly, and an open card holds during the
        // dwell (model::ripple_expand_decision).
        let dwell_ready = match (hover_block, self.ripple_block_candidate) {
            (Some(kind), Some((cand, since))) if cand == kind => {
                since.elapsed() >= Duration::from_millis(RIPPLE_BLOCK_DWELL_MS)
            }
            (Some(kind), _) => {
                self.ripple_block_candidate = Some((kind, Instant::now()));
                ui.ctx().request_repaint_after(Duration::from_millis(
                    RIPPLE_BLOCK_DWELL_MS,
                ));
                false
            }
            (None, _) => {
                self.ripple_block_candidate = None;
                false
            }
        };
        if hover_block.is_some() && !dwell_ready && forced.is_none() {
            ui.ctx().request_repaint_after(Duration::from_millis(16));
        }
        let prev_expanded = self.ripple_expanded_card.map(|(k, _)| k);
        let pointer_on_prev_card = self
            .ripple_expanded_card
            .and_then(|(_, rect)| pointer_pos.map(|pt| rect.contains(pt)))
            .unwrap_or(false);
        let expanded: Option<u8> = match forced {
            Some(kind) => kind.filter(|k| available[*k as usize]),
            None => ripple_expand_decision(
                hover_block,
                dwell_ready,
                prev_expanded,
                pointer_on_prev_card,
                available,
            ),
        };
        // Entrance (2.10.62): fade + slide down <=4px
        // over 180ms ease-out (anim::entrance) when a
        // card newly expands; collapse is instant -- no
        // ghost card lingering over the data.
        // HLTERMINAL_RIPPLE_ENTRANCE=0..1 pins mid-
        // entrance for shots; forced cards sit settled.
        let entrance_t = match expanded {
            Some(kind) => {
                if self.ripple_card_open.map(|(k, _)| k) != Some(kind) {
                    let at = if forced.is_some() {
                        Instant::now() - Duration::from_secs(1)
                    } else {
                        Instant::now()
                    };
                    self.ripple_card_open = Some((kind, at));
                }
                let t = self
                    .ripple_card_open
                    .map(|(_, at)| anim::entrance(at.elapsed().as_secs_f32()))
                    .unwrap_or(1.0);
                if t < 1.0 {
                    ui.ctx().request_repaint();
                }
                match std::env::var("HLTERMINAL_RIPPLE_ENTRANCE")
                    .ok()
                    .and_then(|v| v.parse::<f32>().ok())
                {
                    Some(pin) => pin.clamp(0.0, 1.0),
                    None => t,
                }
            }
            None => {
                self.ripple_card_open = None;
                1.0
            }
        };
        if !floating_layer_open(ui.ctx()) && pool_len > 0 {
            self.ui_ripple_card_blocks(
                ui,
                pal,
                &card_blocks,
                expanded,
                hover_block,
                &cells,
                detail_idx,
                alarm_fresh,
            );
            match expanded {
                Some(kind) => {
                    // One card size for all three (2.10.66
                    // UIUX unify): 340x270, same surface /
                    // radius / type ladder. Hangs below its
                    // header block; bounds are the screen
                    // above the status bar so a short window
                    // never pushes it over the header buttons.
                    let size = (
                        340.0f32.min(ui.ctx().screen_rect().width() - 16.0),
                        270.0f32,
                    );
                    let screen = ui.ctx().screen_rect();
                    let (cx, cy) = ripple_expanded_card_place(
                        (
                            grid_rect.left(),
                            screen.top(),
                            grid_rect.right(),
                            screen.bottom() - 48.0,
                        ),
                        card_blocks[kind as usize].right(),
                        card_blocks[0].bottom(),
                        size,
                    );
                    let card = Rect::from_min_size(
                        Pos2::new(cx, cy),
                        Vec2::new(size.0, size.1),
                    );
                    // Stored rect includes the 6px bridge
                    // under the block row; it is the
                    // settled rect -- the entrance slide
                    // only offsets the drawing.
                    self.ripple_expanded_card = Some((
                        kind,
                        Rect::from_min_max(
                            Pos2::new(card.left(), card_blocks[0].bottom()),
                            card.max,
                        ),
                    ));
                    match kind {
                        0 => {
                            event_clicked = self.ui_ripple_event_card(
                                ui, pal, texts, card, entrance_t, &cells, &order,
                            );
                        }
                        1 => {
                            if let Some(pool_idx) = detail_idx {
                                self.ui_ripple_hover_card(
                                    ui, pal, texts, card, entrance_t, pool_idx, &cells,
                                );
                            }
                        }
                        _ => {
                            alarm_clicked = self.ui_ripple_alarm_card(
                                ui, pal, card, entrance_t, &cells, &order,
                            );
                        }
                    }
                }
                None => {
                    self.ripple_expanded_card = None;
                }
            }
        } else {
            self.ripple_expanded_card = None;
            self.ripple_block_candidate = None;
            self.ripple_card_open = None;
            // Blocks hidden (picker/dropdown/empty pool):
            // orb hides with them and its phase clock
            // resets, so it never jumps on return.
            self.ripple_orb_last = None;
        }

        // Selection frame (Wall language, idle-faded).
        if cursor_alpha > 0.01 {
            if let Some(geom) = geoms.iter().find(|g| g.pool_idx == self.ripple_cursor) {
                let a = pal.accent;
                ui.painter().rect_stroke(
                    geom.rect.shrink(0.75),
                    7.25,
                    egui::Stroke::new(
                        1.5_f32,
                        egui::Color32::from_rgba_unmultiplied(
                            a.r(),
                            a.g(),
                            a.b(),
                            (150.0 * cursor_alpha) as u8,
                        ),
                    ),
                    egui::StrokeKind::Inside,
                );
            }
        }

        // Note/pager strip (the event card floats
        // top-right now, 2.10.59 -- no bottom strip).
        let note_rect = Rect::from_min_size(
            Pos2::new(origin.x, origin.y + grid_h + gap),
            Vec2::new(avail.x, note_h),
        );
        self.ui_ripple_note(ui, pal, texts, note_rect, pool_len, pages);

        // An alarm/event-card click already selected its
        // coin; never let the cell underneath act too.
        // Same for any click on the blocks / expanded
        // detail card (2.10.61).
        if !alarm_clicked && !event_clicked && !pointer_on_cards {
        if let Some((cell_action, pool_idx)) = action {
            let coin = self.ripple_rows[pool_idx].item.market.coin.clone();
            match cell_action {
                wall::CellAction::Select => {
                    self.ripple_cursor = pool_idx;
                    self.select_focus_coin(&coin);
                    self.wall_mouse_input_at = Some(Instant::now());
                    ui.ctx().request_repaint();
                }
                wall::CellAction::Open => {
                    self.ripple_cursor = pool_idx;
                    self.select_focus_coin(&coin);
                    self.switch_view(View::Focus);
                    self.chart_view.offset = 0;
                }
                wall::CellAction::CopyCoin => ui.ctx().copy_text(coin),
                wall::CellAction::ToggleWatch => self.toggle_watch(&coin),
                wall::CellAction::OpenHl => open_hl_page(&coin),
                wall::CellAction::None => {}
            }
        }
        }
    }

    /// Collapsed card blocks (2.10.61, Yip: "這些卡收
    /// 起來 縮成三個block 在右上角 懸浮才出現"): event /
    /// detail / alarm as three 168x32 blocks in the
    /// header row (2.10.66), each naming its coin plus its
    /// direction / 5m / alarm kind, so the state reads
    /// without opening anything. The expanded (or
    /// hovered) block takes the accent frame -- one
    /// hover frame on the block rect, radius 8; a fresh
    /// alarm block keeps its semantic frame until
    /// hovered. No alarm is an honest dim block, never
    /// a stale coin. The event orb rides the event
    /// block's top frame line (2.10.63, badge-style,
    /// half out / half in on a backing disc that breaks
    /// the frame line behind it), so its five states
    /// read without expanding; the expanded event card
    /// keeps only the state label, no second orb.
    /// Foreground layer; the blocks take
    /// their own click so the cell underneath never
    /// acts. Expansion itself is the caller's hover
    /// state machine.
    fn ui_ripple_card_blocks(
        &mut self,
        ui: &mut egui::Ui,
        pal: &theme::Palette,
        blocks: &[Rect; 3],
        expanded: Option<u8>,
        hover_block: Option<u8>,
        cells: &[RippleCell],
        detail_idx: Option<usize>,
        alarm_fresh: bool,
    ) {
        let zh = self.settings.lang == Lang::Zh;
        // (label, main, tail, main_is_live, frame)
        let mut items: Vec<(
            &'static str,
            String,
            Option<(String, egui::Color32)>,
            bool,
            Option<egui::Color32>,
        )> = Vec::new();
        // Event block: the current raffle draw.
        let event_idx = self.ripple_raffle.as_ref().and_then(|(coin, _)| {
            self.ripple_rows
                .iter()
                .position(|r| &r.item.market.coin == coin)
        });
        match event_idx {
            Some(idx) => {
                let cell = &cells[idx];
                let (dir_text, dir_col) = match cell.direction {
                    RippleDir::Long => ("Long", pal.up),
                    RippleDir::Short => ("Short", pal.down),
                    RippleDir::Neutral => {
                        if zh { ("中性", pal.muted) } else { ("Neutral", pal.muted) }
                    }
                };
                items.push((
                    if zh { "事件" } else { "Event" },
                    format!("#{} {}", idx + 1, cell.market.short_name()),
                    Some((dir_text.to_string(), dir_col)),
                    true,
                    None,
                ));
            }
            None => items.push((
                if zh { "事件" } else { "Event" },
                "—".to_string(),
                Some((
                    if zh { "等抽選".to_string() } else { "drawing".to_string() },
                    pal.muted,
                )),
                false,
                None,
            )),
        }
        // Detail block: last hovered cell (sticky).
        match detail_idx {
            Some(idx) => {
                let cell = &cells[idx];
                let tail = match cell.changes[0] {
                    Some(v) => (
                        format!("5m {}", fmt_horizon_pct(v)),
                        if v >= 0.0 { pal.up } else { pal.down },
                    ),
                    None => (
                        if zh { "5m 未補".to_string() } else { "5m pending".to_string() },
                        pal.muted,
                    ),
                };
                items.push((
                    if zh { "詳細" } else { "Detail" },
                    format!("#{} {}", idx + 1, cell.market.short_name()),
                    Some(tail),
                    true,
                    None,
                ));
            }
            // No pool coin yet: honest hint; auto-fit
            // shrinks it whole. (With a pool, Detail
            // falls back to the selected coin, 2.10.66.)
            None => items.push((
                if zh { "詳細" } else { "Detail" },
                if zh {
                    "懸浮格仔睇詳細".to_string()
                } else {
                    "Hover a cell".to_string()
                },
                None,
                false,
                None,
            )),
        }
        // Alarm block: fresh alarm only, semantic frame.
        let alarm_idx = if alarm_fresh {
            self.ripple_last_alarm.as_ref().and_then(|a| {
                self.ripple_rows
                    .iter()
                    .position(|r| r.item.market.coin == a.coin)
                    .map(|idx| (idx, a.clone()))
            })
        } else {
            None
        };
        match alarm_idx {
            Some((idx, active)) => {
                let col = if active.alarm.up { pal.up } else { pal.down };
                items.push((
                    if zh { "警報" } else { "Alarm" },
                    format!("#{} {}", idx + 1, cells[idx].market.short_name()),
                    Some((alarm_kind_label(active.alarm.kind, zh).to_string(), col)),
                    true,
                    Some(col),
                ));
            }
            None => items.push((
                if zh { "警報" } else { "Alarm" },
                if zh { "無警報".to_string() } else { "No alarm".to_string() },
                None,
                false,
                None,
            )),
        }

        // Event orb spec (2.10.63): same state / colour
        // / agitation the expanded card used to draw --
        // direction + volatility of the drawn coin, or
        // Searching before the first draw. The
        // HLTERMINAL_RIPPLE_ORB pin overrides for shots.
        let (orb_state, orb_color, orb_agitation) = match event_idx {
            Some(idx) => {
                let cell = &cells[idx];
                let col = match cell.direction {
                    RippleDir::Long => pal.up,
                    RippleDir::Short => pal.down,
                    RippleDir::Neutral => pal.accent,
                };
                (
                    ripple_event_orb_state(true, cell.direction, cell.volatility),
                    col,
                    ripple_event_orb_agitation(cell.volatility),
                )
            }
            None => (OrbState::Searching, pal.accent, 0.3),
        };
        let (orb_state, orb_color, orb_agitation, _orb_label, orb_pin_phase) =
            resolve_event_orb(pal, orb_state, orb_color, orb_agitation, zh);
        let row = blocks[0].union(blocks[2]);
        egui::Area::new(egui::Id::new("ripple_card_blocks"))
            .fixed_pos(row.min)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                let (row_rect, _) =
                    ui.allocate_exact_size(row.size(), egui::Sense::hover());
                let measure = |text: &str, size: f32| -> f32 {
                    ui.ctx().fonts(|f| {
                        f.layout_no_wrap(
                            text.to_string(),
                            egui::FontId::proportional(size),
                            pal.text,
                        )
                        .size()
                        .x
                    })
                };
                for (i, (label, main, tail, live, frame)) in
                    items.iter().enumerate()
                {
                    let rect = Rect::from_min_size(
                        Pos2::new(
                            row_rect.left()
                                + (blocks[i].left() - row.left()),
                            row_rect.top(),
                        ),
                        blocks[i].size(),
                    );
                    let resp = ui.interact(
                        rect,
                        egui::Id::new("ripple_card_block").with(i),
                        egui::Sense::click(),
                    );
                    let is_open = expanded == Some(i as u8);
                    // One hover frame at a time (2.10.62):
                    // the hovered block takes the accent
                    // frame immediately (dwell feedback);
                    // the open card's block keeps it only
                    // while no other block is hovered.
                    let framed = hover_block == Some(i as u8)
                        || (hover_block.is_none() && is_open);
                    // Alarm arrival pulse (2.10.62): one
                    // soft hump in the first 0.9s after a
                    // fresh alarm fires -- tint + frame
                    // swell, then the semantic frame alone
                    // remains. Never auto-expands, never
                    // keeps blinking.
                    // HLTERMINAL_RIPPLE_PULSE=0..1 pins it
                    // for shots.
                    let pulse = if i == 2 && alarm_fresh {
                        let age = self
                            .ripple_last_alarm
                            .as_ref()
                            .map(|a| a.fired_at.elapsed().as_secs_f32())
                            .unwrap_or(9.9);
                        if age < 0.9 {
                            ui.ctx().request_repaint();
                        }
                        match std::env::var("HLTERMINAL_RIPPLE_PULSE")
                            .ok()
                            .and_then(|v| v.parse::<f32>().ok())
                        {
                            Some(pin) => pin.clamp(0.0, 1.0),
                            None => ripple_alarm_pulse(age),
                        }
                    } else {
                        0.0
                    };
                    // Clip reaches 14px above the block so the
                    // event orb disc riding the top frame
                    // line (2.10.63) is never cut off.
                    let painter =
                        ui.painter_at(rect.expand2(Vec2::new(9.0, 26.0)));
                    let (fill, stroke) = if framed {
                        (pal.hover_bg, egui::Stroke::new(1.5_f32, pal.accent))
                    } else if let Some(col) = frame {
                        (
                            pal.raised_bg,
                            egui::Stroke::new(1.5_f32 + 1.2 * pulse, *col),
                        )
                    } else {
                        (pal.raised_bg, egui::Stroke::new(1.0_f32, pal.border))
                    };
                    anim::soft_shadow(&painter, rect, 0.8);
                    painter.rect(rect, 8.0, fill, stroke, egui::StrokeKind::Inside);
                    if pulse > 0.01 {
                        if let Some(col) = frame {
                            painter.rect_filled(
                                rect.shrink(1.0),
                                7.0,
                                egui::Color32::from_rgba_unmultiplied(
                                    col.r(),
                                    col.g(),
                                    col.b(),
                                    (44.0 * pulse) as u8,
                                ),
                            );
                        }
                    }
                    // Label left, coin auto-fits, tail
                    // right; tail sheds whole before the
                    // coin ever truncates, then the coin
                    // and finally the label shrink -- at
                    // narrow widths nothing clips (2.10.62).
                    let inner = rect.shrink2(Vec2::new(10.0, 0.0));
                    let cy = rect.center().y;
                    let mut tail = tail.clone();
                    let mut main_size = 12.5f32;
                    let mut label_size = 11.0f32;
                    loop {
                        let w_tail = tail
                            .as_ref()
                            .map(|(t, _)| measure(t, 11.0) + 6.0)
                            .unwrap_or(0.0);
                        if measure(label, label_size)
                            + 6.0
                            + measure(main, main_size)
                            + w_tail
                            <= inner.width()
                        {
                            break;
                        }
                        if main_size > 10.0 {
                            main_size -= 0.5;
                        } else if tail.is_some() {
                            tail = None;
                        } else if main_size > 8.5 {
                            main_size -= 0.5;
                        } else if label_size > 9.0 {
                            label_size -= 0.5;
                        } else {
                            break;
                        }
                    }
                    let w_label = measure(label, label_size);
                    painter.text(
                        Pos2::new(inner.left(), cy),
                        egui::Align2::LEFT_CENTER,
                        *label,
                        egui::FontId::proportional(label_size),
                        pal.faint,
                    );
                    painter.text(
                        Pos2::new(inner.left() + w_label + 6.0, cy),
                        egui::Align2::LEFT_CENTER,
                        main,
                        egui::FontId::proportional(main_size),
                        if *live { pal.text } else { pal.muted },
                    );
                    if let Some((tail_text, tail_col)) = &tail {
                        painter.text(
                            Pos2::new(inner.right(), cy),
                            egui::Align2::RIGHT_CENTER,
                            tail_text,
                            egui::FontId::proportional(11.0),
                            *tail_col,
                        );
                    }
                    // Event countdown bar (2.10.62): 1.5px
                    // linear strip along the block's
                    // bottom inside edge -- width is the
                    // 5s raffle cycle elapsed, full means
                    // the next draw (same basis as the
                    // event card). Below the text, never
                    // over it; empty track before the
                    // first draw.
                    if i == 0 {
                        let bar = Rect::from_min_max(
                            Pos2::new(inner.left(), rect.bottom() - 5.0),
                            Pos2::new(inner.right(), rect.bottom() - 3.5),
                        );
                        painter.rect_filled(bar, 0.75, pal.hairline);
                        let frac = self
                            .ripple_raffle
                            .as_ref()
                            .map(|(_, at)| {
                                ripple_raffle_progress(at.elapsed().as_secs_f32())
                            })
                            .unwrap_or(0.0);
                        if frac > 0.0 {
                            let mut fill_bar = bar;
                            fill_bar.set_width(bar.width() * frac);
                            painter.rect_filled(fill_bar, 0.75, pal.accent);
                        }
                        // Event orb on the frame (2.10.63,
                        // Yip: "擺上去 ... 是在框上面"):
                        // centre on the event block's top
                        // edge near the right end, backing
                        // disc in the block's own fill so
                        // the frame line breaks behind it
                        // (no line through the orb, no
                        // double hover ring -- the disc rim
                        // takes the frame colour instead).
                        // Drawn last, over frame + text
                        // row's empty top strip; the disc
                        // bottom stays above the glyphs.
                        // 32px header block (2.10.66): orb
                        // radius 7 / disc 9.5 so the disc
                        // bottom stays above the glyphs.
                        let (ocx, ocy) = ripple_event_orb_center(
                            (rect.left(), rect.top(), rect.right(), rect.bottom()),
                            7.0,
                        );
                        let center = Pos2::new(ocx, ocy);
                        painter.circle_filled(center, 9.5, fill);
                        painter.circle_stroke(
                            center,
                            9.5,
                            if framed {
                                egui::Stroke::new(1.5_f32, pal.accent)
                            } else {
                                egui::Stroke::new(1.0_f32, pal.border)
                            },
                        );
                        // Phase integrates frame by frame
                        // while the blocks are visible, so
                        // a pace change on the next draw
                        // never jumps the orb; the shot pin
                        // freezes it. Repaint is scoped to
                        // this page + visible blocks (the
                        // caller suppresses blocks under
                        // picker/dropdown), never app-wide.
                        let phase = match orb_pin_phase {
                            Some(pin) => pin,
                            None => {
                                let now = Instant::now();
                                let dt = self
                                    .ripple_orb_last
                                    .map(|at| {
                                        now.duration_since(at)
                                            .as_secs_f32()
                                            .min(0.1)
                                    })
                                    .unwrap_or(0.0);
                                self.ripple_orb_last = Some(now);
                                let speed = match orb_state {
                                    OrbState::Calm => 0.35,
                                    OrbState::Searching => 0.8,
                                    OrbState::Violent => 2.6,
                                    OrbState::Long | OrbState::Short => {
                                        0.6 + 1.8 * orb_agitation
                                    }
                                };
                                self.ripple_orb_phase =
                                    (self.ripple_orb_phase + speed * dt)
                                        .rem_euclid(std::f32::consts::TAU);
                                self.ripple_orb_phase
                            }
                        };
                        anim::thinking_orb(
                            &painter,
                            center,
                            7.0,
                            phase,
                            orb_agitation,
                            orb_state,
                            orb_color,
                        );
                        ui.ctx().request_repaint();
                    }
                }
            });
    }

    /// Hover detail card (2.10.55, Yip: "懸浮顯示詳細
    /// 分鐘變動" + "一列只出5m"): everything the one-row
    /// cell face no longer prints -- 15m/1h/4h changes with
    /// pool ranks, volatility score, 7-day volume with its
    /// honesty label, 24h volume rank/share -- plus the
    /// detailed minute changes from the same spark trunk
    /// as the cell chart: 1/3/5/10/15/30/60m on 1m bars
    /// (5/15/30/60m, labelled, on the 5m fallback; an
    /// honest empty state with no bars) and a per-minute
    /// % bar strip for the last 30 minutes. Anchored to
    /// the hovered cell, flipped above when the screen
    /// bottom is near, clamped inside the screen.
    fn ui_ripple_hover_card(
        &self,
        ui: &mut egui::Ui,
        pal: &theme::Palette,
        texts: &i18n::T,
        card: Rect,
        entrance_t: f32,
        pool_idx: usize,
        cells: &[RippleCell],
    ) {
        let zh = self.settings.lang == Lang::Zh;
        let Some(cell) = cells.get(pool_idx) else { return };
        let Some(row) = self.ripple_rows.get(pool_idx) else { return };
        // Entrance (2.10.62): fade + slide down <=4px;
        // settled geometry/content unchanged.
        let card = card.translate(Vec2::new(0.0, -4.0 * (1.0 - entrance_t)));
        let card_w = card.width();
        let mut p = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("ripple_hover_card"),
        ));
        p.set_opacity(entrance_t);
        anim::soft_shadow(&p, card, 1.0);
        p.rect(
            card,
            8.0,
            pal.raised_bg,
            egui::Stroke::new(1.0_f32, pal.border),
            egui::StrokeKind::Inside,
        );
        let lx = card.left() + 12.0;
        let rx = card.right() - 12.0;
        // Title: #rank COIN ... price 24h%
        let ch24 = cell.market.change_24h_pct();
        p.text(
            Pos2::new(lx, card.top() + 16.0),
            egui::Align2::LEFT_CENTER,
            format!("#{} {}", pool_idx + 1, cell.market.short_name()),
            egui::FontId::proportional(15.0),
            pal.text,
        );
        p.text(
            Pos2::new(rx, card.top() + 16.0),
            egui::Align2::RIGHT_CENTER,
            format!("{} 24h {}", fmt_price(cell.market.price), fmt_pct(ch24)),
            egui::FontId::proportional(12.5),
            if ch24 >= 0.0 { pal.up } else { pal.down },
        );
        // All four horizons (2.10.66: 5m joins the card
        // so a missing 5m states its reason here too --
        // no reference close yet, fill queued -- instead
        // of a bare dash on the block).
        let mut hy = card.top() + 38.0;
        for h in 0..4usize {
            let label = horizon_label(h);
            let (val, col) = match cell.changes[h] {
                Some(v) => (
                    fmt_horizon_pct(v),
                    if v >= 0.0 { pal.up } else { pal.down },
                ),
                None => (
                    if zh {
                        "未有參考價·補緊".to_string()
                    } else {
                        "no reference yet, filling".to_string()
                    },
                    pal.faint,
                ),
            };
            let rank = cell.ranks[h]
                .map(|r| {
                    if zh {
                        format!("池內幅度#{r}")
                    } else {
                        format!("pool #{r}")
                    }
                })
                .unwrap_or_default();
            p.text(
                Pos2::new(lx, hy),
                egui::Align2::LEFT_CENTER,
                label,
                egui::FontId::proportional(11.5),
                pal.faint,
            );
            p.text(
                Pos2::new(lx + 34.0, hy),
                egui::Align2::LEFT_CENTER,
                val,
                egui::FontId::proportional(12.5),
                col,
            );
            p.text(
                Pos2::new(rx, hy),
                egui::Align2::RIGHT_CENTER,
                rank,
                egui::FontId::proportional(11.0),
                pal.faint,
            );
            hy += 17.5;
        }
        // Volatility score + 7-day volume (honesty label
        // always attached) + 24h volume rank/share.
        let vol_score = match cell.volatility {
            Some(v) => {
                if zh { format!("波動 {v:.2}") } else { format!("volatility {v:.2}") }
            }
            None => {
                if zh { "波動 —".to_string() } else { "volatility —".to_string() }
            }
        };
        let kind_label = match row.vol7.kind() {
            Vol7Kind::Measured => String::new(),
            Vol7Kind::Partial => {
                if zh {
                    format!("（已有{:.1}日）", row.vol7.coverage_days)
                } else {
                    format!(" ({:.1}d data)", row.vol7.coverage_days)
                }
            }
            Vol7Kind::Estimate24h => {
                if zh { "（估算24h×7）".to_string() } else { " (est. 24h×7)".to_string() }
            }
        };
        let share = vol_share_pct(cell.market.day_volume, self.vol_total())
            .map(fmt_vol_share)
            .unwrap_or_else(|| "—".to_string());
        let rank24 = self
            .combined_rank(&cell.market.coin)
            .map(|r| {
                if zh { format!("24h量#{r}") } else { format!("24h vol #{r}") }
            })
            .unwrap_or_default();
        p.text(
            Pos2::new(lx, hy),
            egui::Align2::LEFT_CENTER,
            format!(
                "{} · {} {}{}",
                vol_score,
                if zh { "7日量" } else { "7d vol" },
                fmt_usd(row.score),
                kind_label
            ),
            egui::FontId::proportional(11.5),
            pal.muted,
        );
        hy += 19.0;
        p.text(
            Pos2::new(lx, hy),
            egui::Align2::LEFT_CENTER,
            format!(
                "{} {} · {} {}",
                texts.vol_inline,
                fmt_usd(cell.market.day_volume),
                share,
                rank24
            ),
            egui::FontId::proportional(11.5),
            pal.muted,
        );
        hy += 14.0;
        p.line_segment(
            [Pos2::new(lx, hy), Pos2::new(rx, hy)],
            egui::Stroke::new(1.0_f32, pal.hairline),
        );
        hy += 14.0;
        // Detailed minute changes, same trunk as the chart.
        let now = now_ms();
        match &row.spark {
            Some((kind, cs)) => {
                let basis = match kind {
                    RippleSparkKind::OneMin => {
                        if zh { "分鐘變動（1m·最近1h）" } else { "Minute changes (1m, last 1h)" }
                    }
                    RippleSparkKind::FiveMin => {
                        if zh {
                            "分鐘變動（未有1m·用5m·最近1h）"
                        } else {
                            "Minute changes (no 1m yet, 5m, last 1h)"
                        }
                    }
                };
                p.text(
                    Pos2::new(lx, hy),
                    egui::Align2::LEFT_CENTER,
                    basis,
                    egui::FontId::proportional(11.5),
                    pal.muted,
                );
                hy += 20.0;
                let changes =
                    ripple_minute_changes(cs, *kind, cell.market.price, now);
                let col_w = (card_w - 24.0) / 4.0;
                for (i, (mins, val)) in changes.iter().enumerate() {
                    let cx = lx + (i % 4) as f32 * col_w;
                    let cy = hy + (i / 4) as f32 * 20.0;
                    let (txt, col) = match val {
                        Some(v) => (
                            fmt_horizon_pct(*v),
                            if *v >= 0.0 { pal.up } else { pal.down },
                        ),
                        None => ("—".to_string(), pal.faint),
                    };
                    p.text(
                        Pos2::new(cx, cy),
                        egui::Align2::LEFT_CENTER,
                        format!("{mins}m"),
                        egui::FontId::proportional(10.5),
                        pal.faint,
                    );
                    p.text(
                        Pos2::new(cx + 30.0, cy),
                        egui::Align2::LEFT_CENTER,
                        txt,
                        egui::FontId::proportional(11.5),
                        col,
                    );
                }
                hy += ((changes.len() + 3) / 4) as f32 * 20.0 + 4.0;
                // Per-bar % strip: last 30 minutes on 1m,
                // last hour of 5m bars on the fallback.
                let n = match kind {
                    RippleSparkKind::OneMin => 30,
                    RippleSparkKind::FiveMin => 12,
                };
                let per = ripple_per_bar_changes(cs, n);
                let strip = Rect::from_min_max(
                    Pos2::new(lx, hy),
                    Pos2::new(rx, card.bottom() - 22.0),
                );
                if strip.height() >= 16.0 && !per.is_empty() {
                    let max_abs = per.iter().fold(0.05f64, |a, v| a.max(v.abs()));
                    let zero_y = strip.center().y;
                    p.line_segment(
                        [Pos2::new(strip.left(), zero_y), Pos2::new(strip.right(), zero_y)],
                        egui::Stroke::new(1.0_f32, pal.hairline),
                    );
                    let step = strip.width() / per.len() as f32;
                    for (i, v) in per.iter().enumerate() {
                        let h = (*v / max_abs) as f32 * (strip.height() / 2.0 - 2.0);
                        let bx = strip.left() + step * (i as f32 + 0.5);
                        let col = if *v >= 0.0 { pal.up } else { pal.down };
                        p.line_segment(
                            [Pos2::new(bx, zero_y), Pos2::new(bx, zero_y - h)],
                            egui::Stroke::new((step * 0.55).max(1.0), col),
                        );
                    }
                    let span_label = match kind {
                        RippleSparkKind::OneMin => "-30m",
                        RippleSparkKind::FiveMin => "-60m",
                    };
                    p.text(
                        Pos2::new(strip.left(), card.bottom() - 11.0),
                        egui::Align2::LEFT_CENTER,
                        span_label,
                        egui::FontId::proportional(9.5),
                        pal.faint,
                    );
                    p.text(
                        Pos2::new(strip.right(), card.bottom() - 11.0),
                        egui::Align2::RIGHT_CENTER,
                        if zh { "而家" } else { "now" },
                        egui::FontId::proportional(9.5),
                        pal.faint,
                    );
                    if let Some((idx, v)) = per
                        .iter()
                        .enumerate()
                        .max_by(|a, b| a.1.abs().partial_cmp(&b.1.abs()).unwrap())
                    {
                        let ago = (per.len() - idx) as i64 * kind.bar_min();
                        p.text(
                            Pos2::new(strip.center().x, card.bottom() - 11.0),
                            egui::Align2::CENTER_CENTER,
                            if zh {
                                format!("最勁 {}m前 {}", ago, fmt_horizon_pct(*v))
                            } else {
                                format!("strongest {}m ago {}", ago, fmt_horizon_pct(*v))
                            },
                            egui::FontId::proportional(9.5),
                            pal.muted,
                        );
                    }
                }
            }
            None => {
                p.text(
                    Pos2::new(lx, hy),
                    egui::Align2::LEFT_CENTER,
                    if zh {
                        "分鐘變動：未有分鐘數據，盈餘隊補緊1m"
                    } else {
                        "Minute changes: no minute data yet, 1m fill queued"
                    },
                    egui::FontId::proportional(11.5),
                    pal.muted,
                );
            }
        }
    }

    /// Event orb state label (2.10.63): the orb itself
    /// rides the event block's top frame line now (see
    /// ui_ripple_card_blocks), so the expanded card
    /// keeps only the short state label at the label
    /// row's right end -- never a second orb. The
    /// label resolves through the same pin as the
    /// block orb, so card and badge always agree.
    #[allow(clippy::too_many_arguments)]
    fn draw_event_orb_label(
        &self,
        painter: &egui::Painter,
        pal: &theme::Palette,
        inner: Rect,
        entrance_t: f32,
        state: OrbState,
        color: egui::Color32,
        agitation: f32,
    ) {
        let zh = self.settings.lang == Lang::Zh;
        let (_state, color, _agitation, label, _pin) =
            resolve_event_orb(pal, state, color, agitation, zh);
        let mut p = painter.clone();
        p.set_opacity(entrance_t);
        p.text(
            Pos2::new(inner.right(), inner.top() + 7.0),
            egui::Align2::RIGHT_CENTER,
            label,
            egui::FontId::proportional(10.5),
            color,
        );
    }

    /// Event card (2.10.59 placement): the 5s raffle
    /// card floats in the grid's top-right corner
    /// (caller places it, yielding around the alarm /
    /// hover cards), Foreground layer, radius 8, raised
    /// surface so it reads as a floating card over the
    /// grid like the alarm card. Content is the old
    /// strip's, reflowed vertical: label + weighting
    /// note, #rank coin + direction pill, why-this-coin
    /// segments over two measured lines (shed from the
    /// end, never truncated mid-segment), disclaimer.
    /// Click selects the drawn coin and jumps the grid
    /// to its page. Returns clicked.
    fn ui_ripple_event_card(
        &mut self,
        ui: &mut egui::Ui,
        pal: &theme::Palette,
        texts: &i18n::T,
        rect: Rect,
        entrance_t: f32,
        cells: &[RippleCell],
        order: &[usize],
    ) -> bool {
        let zh = self.settings.lang == Lang::Zh;
        let mut clicked = false;
        // Foreground Area so the card takes its own click
        // above the grid cells it floats over (same as
        // the alarm card).
        egui::Area::new(egui::Id::new("ripple_event_card"))
            .fixed_pos(rect.min)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                let (rect, resp) =
                    ui.allocate_exact_size(rect.size(), egui::Sense::click());
                if resp.clicked() {
                    clicked = true;
                }
                let mut painter = ui.painter_at(rect.expand(26.0));
                // Entrance (2.10.62): fade in; the slide
                // offsets the drawn card below. Interact
                // rect never moves.
                painter.set_opacity(entrance_t);
                // Spring entrance on each draw (2.10.50
                // language): settles from a slight shrink
                // + fade; the interact rect never moves,
                // numbers never move once settled.
                let age = self
                    .ripple_raffle
                    .as_ref()
                    .map(|(_, at)| at.elapsed().as_secs_f32())
                    .unwrap_or(9.9);
                let pop = anim::spring_pop(age);
                if age < 0.6 {
                    ui.ctx().request_repaint();
                }
                let card = Rect::from_center_size(
                    rect.center(),
                    Vec2::new(
                        rect.width() * (0.985 + 0.015 * pop.min(1.0)),
                        rect.height() * (0.92 + 0.08 * pop.min(1.0)),
                    ),
                )
                .translate(Vec2::new(0.0, -4.0 * (1.0 - entrance_t)));
                let fade = (0.35 + 0.65 * pop.min(1.0)).clamp(0.0, 1.0);
                let with_fade = |c: egui::Color32| {
                    egui::Color32::from_rgba_unmultiplied(
                        c.r(),
                        c.g(),
                        c.b(),
                        (c.a() as f32 * fade) as u8,
                    )
                };
                anim::soft_shadow(&painter, card, fade);
                painter.rect(
                    card,
                    8.0,
                    with_fade(if resp.hovered() {
                        pal.hover_bg
                    } else {
                        pal.raised_bg
                    }),
                    egui::Stroke::new(1.0_f32, with_fade(pal.border)),
                    egui::StrokeKind::Inside,
                );
                let measure = |text: &str, size: f32| -> f32 {
                    ui.ctx().fonts(|f| {
                        f.layout_no_wrap(
                            text.to_string(),
                            egui::FontId::proportional(size),
                            pal.text,
                        )
                        .size()
                        .x
                    })
                };
                let inner = card.shrink2(Vec2::new(12.0, 8.0));
                // Label row: 事件卡 left, weighting right.
                let label = if zh { "事件卡" } else { "Event" };
                painter.text(
                    Pos2::new(inner.left(), inner.top() + 7.0),
                    egui::Align2::LEFT_CENTER,
                    label,
                    egui::FontId::proportional(11.0),
                    with_fade(pal.faint),
                );
                let Some((coin, _)) = self.ripple_raffle.clone() else {
                    // Searching (2.10.62): no event yet,
                    // honestly sweeping -- the orb on the
                    // block frame shows it; card keeps
                    // the label only (2.10.63).
                    self.draw_event_orb_label(
                        &painter, pal, inner, entrance_t,
                        OrbState::Searching, pal.accent, 0.3,
                    );
                    painter.text(
                        Pos2::new(inner.left(), inner.top() + 38.0),
                        egui::Align2::LEFT_CENTER,
                        if zh {
                            "等池載入後每5秒波動加權抽一隻"
                        } else {
                            "Volatility-weighted draw every 5s once the pool loads"
                        },
                        egui::FontId::proportional(12.5),
                        with_fade(pal.muted),
                    );
                    return;
                };
                let Some(pool_idx) = self
                    .ripple_rows
                    .iter()
                    .position(|r| r.item.market.coin == coin)
                else {
                    return;
                };
                let cell = &cells[pool_idx];
                // Title row: #rank coin + direction pill
                // on the right (pill never sheds; the coin
                // auto-fits beside it).
                let (dir_text, dir_col) = match cell.direction {
                    RippleDir::Long => ("Long", pal.up),
                    RippleDir::Short => ("Short", pal.down),
                    RippleDir::Neutral => {
                        if zh {
                            ("中性", pal.muted)
                        } else {
                            ("Neutral", pal.muted)
                        }
                    }
                };
                let pill_w = measure(dir_text, 12.5) + 20.0;
                let title = format!("#{} {}", pool_idx + 1, cell.market.short_name());
                let mut title_size = 17.0f32;
                while title_size > 11.0
                    && measure(&title, title_size) + 12.0 + pill_w > inner.width()
                {
                    title_size -= 0.5;
                }
                painter.text(
                    Pos2::new(inner.left(), inner.top() + 30.0),
                    egui::Align2::LEFT_CENTER,
                    &title,
                    egui::FontId::proportional(title_size),
                    with_fade(pal.text),
                );
                let pill = Rect::from_min_size(
                    Pos2::new(inner.right() - pill_w, inner.top() + 18.0),
                    Vec2::new(pill_w, 24.0),
                );
                painter.rect_filled(
                    pill,
                    8.0,
                    with_fade(egui::Color32::from_rgba_unmultiplied(
                        dir_col.r(),
                        dir_col.g(),
                        dir_col.b(),
                        if pal.dark { 52 } else { 38 },
                    )),
                );
                painter.text(
                    pill.center(),
                    egui::Align2::CENTER_CENTER,
                    dir_text,
                    egui::FontId::proportional(12.5),
                    with_fade(dir_col),
                );
                // Event orb state label (2.10.63): the
                // orb rides the event block's top frame
                // line; the card keeps only the label --
                // five states, colour follows direction,
                // pace (on the block) follows the
                // printed volatility score. Never over
                // the coin, pill or numbers.
                {
                    let state = ripple_event_orb_state(
                        true,
                        cell.direction,
                        cell.volatility,
                    );
                    let orb_col = match cell.direction {
                        RippleDir::Neutral => pal.accent,
                        _ => dir_col,
                    };
                    self.draw_event_orb_label(
                        &painter,
                        pal,
                        inner,
                        entrance_t,
                        state,
                        orb_col,
                        ripple_event_orb_agitation(cell.volatility),
                    );
                }
                // Why this coin, structured (2.10.66,
                // Yip: "整理一下文字和資訊"): two labelled
                // lines in the card's one type ladder --
                // strongest horizon + pool rank, resonance,
                // volatility; then 24h, 24h volume,
                // direction basis. Segments shed whole
                // from the end of a line, never truncated,
                // never mixed-language.
                let best_h_of = |c: &RippleCell| -> Option<usize> {
                    (0..4)
                        .filter(|&h| c.changes[h].is_some())
                        .max_by(|&a, &b| {
                            let ka = c.changes[a].unwrap().abs()
                                / (RIPPLE_HORIZONS_MIN[a] as f64).sqrt();
                            let kb = c.changes[b].unwrap().abs()
                                / (RIPPLE_HORIZONS_MIN[b] as f64).sqrt();
                            ka.partial_cmp(&kb).unwrap_or(std::cmp::Ordering::Equal)
                        })
                };
                let fit_line = |segs: &[String]| -> String {
                    let mut line = segs.join(" · ");
                    let mut keep = segs.len();
                    while keep > 1 && measure(&line, 12.0) > inner.width() {
                        keep -= 1;
                        line = segs[..keep].join(" · ");
                    }
                    line
                };
                let mut line1: Vec<String> = Vec::new();
                if let Some(h) = best_h_of(cell) {
                    let v = cell.changes[h].unwrap();
                    line1.push(if zh {
                        format!("最強 {} {}", horizon_label(h), fmt_horizon_pct(v))
                    } else {
                        format!("Strongest {} {}", horizon_label(h), fmt_horizon_pct(v))
                    });
                    if let Some(r) = cell.ranks[h] {
                        line1.push(if zh {
                            format!("池內幅度#{r}")
                        } else {
                            format!("pool amplitude #{r}")
                        });
                    }
                }
                match cell.resonance {
                    Some(true) => line1.push(if zh {
                        "四周期共振向上".to_string()
                    } else {
                        "resonance up".to_string()
                    }),
                    Some(false) => line1.push(if zh {
                        "四周期共振向下".to_string()
                    } else {
                        "resonance down".to_string()
                    }),
                    None => {}
                }
                if let Some(v) = cell.volatility {
                    line1.push(if zh {
                        format!("波動分 {v:.2}")
                    } else {
                        format!("volatility {v:.2}")
                    });
                }
                let basis = match (cell.resonance, cell.dir_basis) {
                    (Some(_), _) => {
                        if zh { "方向跟共振".to_string() } else { "direction from resonance".to_string() }
                    }
                    (None, Some(h)) => {
                        if zh {
                            format!("方向跟{}變化", horizon_label(h))
                        } else {
                            format!("direction from {} change", horizon_label(h))
                        }
                    }
                    (None, None) => {
                        if zh { "方向跟24h變化".to_string() } else { "direction from 24h change".to_string() }
                    }
                };
                let line2 = vec![
                    format!("24h {}", fmt_pct(cell.market.change_24h_pct())),
                    format!("{} {}", texts.volume24, fmt_usd(cell.market.day_volume)),
                    basis,
                ];
                for (i, segs) in [&line1, &line2].iter().enumerate() {
                    if segs.is_empty() {
                        continue;
                    }
                    painter.text(
                        Pos2::new(inner.left(), inner.top() + 54.0 + i as f32 * 18.0),
                        egui::Align2::LEFT_CENTER,
                        fit_line(segs),
                        egui::FontId::proportional(12.0),
                        with_fade(pal.text),
                    );
                }
                // Top 5 draw pool (2.10.66): the head of
                // the same volatility-weighted pool the
                // 5s draw picks from, by draw weight --
                // #rank, coin, direction, strongest
                // horizon, volatility score. The drawn
                // coin's row is highlighted and tagged;
                // clicking a row jumps to that coin,
                // clicking elsewhere jumps to the drawn
                // coin. Zero extra fetch: cells in hand.
                let div_y = inner.top() + 88.0;
                painter.line_segment(
                    [Pos2::new(inner.left(), div_y), Pos2::new(inner.right(), div_y)],
                    egui::Stroke::new(1.0_f32, with_fade(pal.hairline)),
                );
                painter.text(
                    Pos2::new(inner.left(), inner.top() + 102.0),
                    egui::Align2::LEFT_CENTER,
                    if zh { "波動加權頭五名" } else { "Top 5 by draw weight" },
                    egui::FontId::proportional(12.5),
                    with_fade(pal.text),
                );
                painter.text(
                    Pos2::new(inner.right(), inner.top() + 102.0),
                    egui::Align2::RIGHT_CENTER,
                    if zh { "每5秒抽一次·唔係均勻隨機" } else { "every 5s, not uniform" },
                    egui::FontId::proportional(10.5),
                    with_fade(pal.faint),
                );
                let col_rank = inner.left();
                let col_coin = inner.left() + 44.0;
                let col_dir = inner.left() + 148.0;
                let col_best = inner.left() + 204.0;
                let head_y = inner.top() + 119.0;
                for (x, label) in [
                    (col_rank, "#"),
                    (col_coin, if zh { "幣" } else { "Coin" }),
                    (col_dir, if zh { "方向" } else { "Dir" }),
                    (col_best, if zh { "最強" } else { "Strongest" }),
                ] {
                    painter.text(
                        Pos2::new(x, head_y),
                        egui::Align2::LEFT_CENTER,
                        label,
                        egui::FontId::proportional(10.5),
                        with_fade(pal.faint),
                    );
                }
                painter.text(
                    Pos2::new(inner.right(), head_y),
                    egui::Align2::RIGHT_CENTER,
                    if zh { "波動分" } else { "Vol" },
                    egui::FontId::proportional(10.5),
                    with_fade(pal.faint),
                );
                let weights: Vec<f64> = cells
                    .iter()
                    .map(|c| ripple_raffle_weight(c.volatility))
                    .collect();
                let top5 = ripple_top_by_weight(&weights, 5);
                let mut jump_idx = pool_idx;
                let mut jump_coin = coin.clone();
                for (i, &idx) in top5.iter().enumerate() {
                    let c = &cells[idx];
                    let row_y = inner.top() + 135.0 + i as f32 * 19.0;
                    let row_rect = Rect::from_min_max(
                        Pos2::new(inner.left() - 4.0, row_y - 9.5),
                        Pos2::new(inner.right() + 4.0, row_y + 9.5),
                    );
                    let drawn = idx == pool_idx;
                    if drawn {
                        painter.rect(
                            row_rect,
                            8.0,
                            with_fade(pal.active_bg),
                            egui::Stroke::new(1.0_f32, with_fade(pal.accent)),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if clicked
                        && resp
                            .interact_pointer_pos()
                            .map(|pt| row_rect.contains(pt))
                            .unwrap_or(false)
                    {
                        jump_idx = idx;
                        jump_coin = c.market.coin.clone();
                    }
                    let (dtext, dcol) = match c.direction {
                        RippleDir::Long => ("Long", pal.up),
                        RippleDir::Short => ("Short", pal.down),
                        RippleDir::Neutral => {
                            if zh { ("中性", pal.muted) } else { ("Neutral", pal.muted) }
                        }
                    };
                    painter.text(
                        Pos2::new(col_rank, row_y),
                        egui::Align2::LEFT_CENTER,
                        format!("#{}", idx + 1),
                        egui::FontId::proportional(11.5),
                        with_fade(pal.faint),
                    );
                    let coin_name = c.market.short_name().to_string();
                    painter.text(
                        Pos2::new(col_coin, row_y),
                        egui::Align2::LEFT_CENTER,
                        &coin_name,
                        egui::FontId::proportional(12.5),
                        with_fade(pal.text),
                    );
                    if drawn {
                        let tag = if zh { "抽中" } else { "drawn" };
                        let tx = col_coin + measure(&coin_name, 12.5) + 6.0;
                        let tw = measure(tag, 10.0) + 10.0;
                        if tx + tw <= col_dir - 4.0 {
                            let tag_rect = Rect::from_min_size(
                                Pos2::new(tx, row_y - 8.0),
                                Vec2::new(tw, 16.0),
                            );
                            painter.rect_filled(
                                tag_rect,
                                8.0,
                                with_fade(egui::Color32::from_rgba_unmultiplied(
                                    pal.accent.r(),
                                    pal.accent.g(),
                                    pal.accent.b(),
                                    if pal.dark { 64 } else { 48 },
                                )),
                            );
                            painter.text(
                                tag_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                tag,
                                egui::FontId::proportional(10.0),
                                with_fade(pal.accent),
                            );
                        }
                    }
                    painter.text(
                        Pos2::new(col_dir, row_y),
                        egui::Align2::LEFT_CENTER,
                        dtext,
                        egui::FontId::proportional(11.5),
                        with_fade(dcol),
                    );
                    let best_text = match best_h_of(c) {
                        Some(h) => format!(
                            "{} {}",
                            horizon_label(h),
                            fmt_horizon_pct(c.changes[h].unwrap())
                        ),
                        None => {
                            if zh { "未補".to_string() } else { "pending".to_string() }
                        }
                    };
                    let best_col = match best_h_of(c) {
                        Some(h) if c.changes[h].unwrap() >= 0.0 => pal.up,
                        Some(_) => pal.down,
                        None => pal.faint,
                    };
                    painter.text(
                        Pos2::new(col_best, row_y),
                        egui::Align2::LEFT_CENTER,
                        best_text,
                        egui::FontId::proportional(11.5),
                        with_fade(best_col),
                    );
                    painter.text(
                        Pos2::new(inner.right(), row_y),
                        egui::Align2::RIGHT_CENTER,
                        match c.volatility {
                            Some(v) => format!("{v:.2}"),
                            None => "—".to_string(),
                        },
                        egui::FontId::proportional(11.5),
                        with_fade(pal.muted),
                    );
                }
                // Drawn coin outside the Top 5: say so on
                // its own highlighted line instead of
                // leaving the list with no drawn marker.
                if !top5.contains(&pool_idx) {
                    let y = inner.top() + 229.0;
                    let row_rect = Rect::from_min_max(
                        Pos2::new(inner.left() - 4.0, y - 9.5),
                        Pos2::new(inner.right() + 4.0, y + 9.5),
                    );
                    painter.rect(
                        row_rect,
                        8.0,
                        with_fade(pal.active_bg),
                        egui::Stroke::new(1.0_f32, with_fade(pal.accent)),
                        egui::StrokeKind::Inside,
                    );
                    painter.text(
                        Pos2::new(col_rank, y),
                        egui::Align2::LEFT_CENTER,
                        if zh {
                            format!(
                                "抽中 #{} {} · 波動分 {}（唔喺頭五）",
                                pool_idx + 1,
                                cell.market.short_name(),
                                cell.volatility
                                    .map(|v| format!("{v:.2}"))
                                    .unwrap_or_else(|| "—".to_string())
                            )
                        } else {
                            format!(
                                "Drawn #{} {} - vol {} (outside Top 5)",
                                pool_idx + 1,
                                cell.market.short_name(),
                                cell.volatility
                                    .map(|v| format!("{v:.2}"))
                                    .unwrap_or_else(|| "—".to_string())
                            )
                        },
                        egui::FontId::proportional(11.5),
                        with_fade(pal.text),
                    );
                }
                // Disclaimer, always visible.
                painter.text(
                    Pos2::new(inner.left(), inner.bottom() - 7.0),
                    egui::Align2::LEFT_CENTER,
                    if zh {
                        "未校準·純指標·唔係投資建議"
                    } else {
                        "Uncalibrated - indicator only - not investment advice"
                    },
                    egui::FontId::proportional(11.0),
                    with_fade(pal.muted),
                );
                // Click the card: select the coin and
                // jump the grid to its page (the draw is
                // pool-wide, the coin may sit on another
                // page).
                if clicked {
                    self.ripple_cursor = jump_idx;
                    if let Some(pos) = order.iter().position(|&i| i == jump_idx) {
                        self.ripple_page = pos / 24;
                    }
                    self.select_focus_coin(&jump_coin);
                    self.wall_mouse_input_at = Some(Instant::now());
                }
            });
        clicked
    }

    /// Alert card (2.10.53 content, 2.10.56 placement):
    /// coin, class pill, plain intro with the 1-4h
    /// horizon, live 5m/15m/1h numbers with pool ranks,
    /// price/24h, and the uncalibrated label -- the
    /// information layer that separates the alarm tier
    /// from the Wall light ring. Floats right of the
    /// hover card top-aligned (grid top-right corner
    /// with no hover; caller places it), Foreground
    /// layer, radius 8, semantic border. Click selects
    /// the coin and jumps the grid to its page, same
    /// contract as the old strip card. Returns clicked.
    fn ui_ripple_alarm_card(
        &mut self,
        ui: &mut egui::Ui,
        pal: &theme::Palette,
        card: Rect,
        entrance_t: f32,
        cells: &[RippleCell],
        order: &[usize],
    ) -> bool {
        let zh = self.settings.lang == Lang::Zh;
        let Some(active) = self.ripple_last_alarm.clone() else {
            return false;
        };
        if active.fired_at.elapsed() >= Duration::from_secs(ALARM_CARD_SECS) {
            return false;
        }
        let Some(pool_idx) = self
            .ripple_rows
            .iter()
            .position(|r| r.item.market.coin == active.coin)
        else {
            return false;
        };
        let cell = &cells[pool_idx];
        let col = if active.alarm.up { pal.up } else { pal.down };
        let mut clicked = false;
        // Foreground Area so the card takes its own click
        // above the grid cells it floats over.
        egui::Area::new(egui::Id::new("ripple_alarm_card"))
            .fixed_pos(card.min)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                let (rect, resp) =
                    ui.allocate_exact_size(card.size(), egui::Sense::click());
                if resp.clicked() {
                    clicked = true;
                }
                let mut painter = ui.painter_at(rect.expand(26.0));
                painter.set_opacity(entrance_t);
                // Spring entrance on fire (2.10.50 language):
                // settles from a slight shrink; the interact
                // rect never moves, numbers never move once
                // settled.
                let age = active.fired_at.elapsed().as_secs_f32();
                let pop = anim::spring_pop(age);
                if age < 0.6 {
                    ui.ctx().request_repaint();
                }
                let draw = Rect::from_center_size(
                    rect.center(),
                    Vec2::new(
                        rect.width() * (0.985 + 0.015 * pop.min(1.0)),
                        rect.height() * (0.92 + 0.08 * pop.min(1.0)),
                    ),
                )
                .translate(Vec2::new(0.0, -4.0 * (1.0 - entrance_t)));
                anim::soft_shadow(&painter, draw, 1.0);
                painter.rect(
                    draw,
                    8.0,
                    if resp.hovered() { pal.hover_bg } else { pal.raised_bg },
                    egui::Stroke::new(1.5_f32, col),
                    egui::StrokeKind::Inside,
                );
                let measure = |text: &str, size: f32| -> f32 {
                    ui.ctx().fonts(|f| {
                        f.layout_no_wrap(
                            text.to_string(),
                            egui::FontId::proportional(size),
                            pal.text,
                        )
                        .size()
                        .x
                    })
                };
                let lx = draw.left() + 12.0;
                let rx = draw.right() - 12.0;
                // Label + fired-ago, coin + class pill.
                let label = if zh {
                    "警報 · 短線1–4h機會提示"
                } else {
                    "Alert - short-term 1-4h opportunity hint"
                };
                painter.text(
                    Pos2::new(lx, draw.top() + 16.0),
                    egui::Align2::LEFT_CENTER,
                    label,
                    egui::FontId::proportional(11.0),
                    col,
                );
                let ago = age as u64;
                painter.text(
                    Pos2::new(rx, draw.top() + 16.0),
                    egui::Align2::RIGHT_CENTER,
                    if zh {
                        format!("{ago}秒前")
                    } else {
                        format!("{ago}s ago")
                    },
                    egui::FontId::proportional(10.5),
                    pal.faint,
                );
                let title = format!("#{} {}", pool_idx + 1, cell.market.short_name());
                let kind_label = alarm_kind_label(active.alarm.kind, zh);
                let pill_w = measure(kind_label, 12.5) + 20.0;
                // Coin auto-fits beside the pill; the pill
                // (the alarm's identity) never sheds.
                let mut title_size = 17.0f32;
                while title_size > 11.0
                    && measure(&title, title_size) + 10.0 + pill_w > rx - lx
                {
                    title_size -= 0.5;
                }
                painter.text(
                    Pos2::new(lx, draw.top() + 40.0),
                    egui::Align2::LEFT_CENTER,
                    &title,
                    egui::FontId::proportional(title_size),
                    pal.text,
                );
                let pill = Rect::from_min_size(
                    Pos2::new(rx - pill_w, draw.top() + 28.0),
                    Vec2::new(pill_w, 24.0),
                );
                painter.rect_filled(
                    pill,
                    8.0,
                    egui::Color32::from_rgba_unmultiplied(
                        col.r(),
                        col.g(),
                        col.b(),
                        if pal.dark { 64 } else { 48 },
                    ),
                );
                painter.rect_stroke(
                    pill,
                    8.0,
                    egui::Stroke::new(1.0_f32, col),
                    egui::StrokeKind::Inside,
                );
                painter.text(
                    pill.center(),
                    egui::Align2::CENTER_CENTER,
                    kind_label,
                    egui::FontId::proportional(12.5),
                    col,
                );
                // Price + 24h under the title.
                let ch24 = cell.market.change_24h_pct();
                painter.text(
                    Pos2::new(lx, draw.top() + 62.0),
                    egui::Align2::LEFT_CENTER,
                    format!("{} 24h {}", fmt_price(cell.market.price), fmt_pct(ch24)),
                    egui::FontId::proportional(12.5),
                    if ch24 >= 0.0 { pal.up } else { pal.down },
                );
                let mut y = draw.top() + 78.0;
                painter.line_segment(
                    [Pos2::new(lx, y), Pos2::new(rx, y)],
                    egui::Stroke::new(1.0_f32, pal.hairline),
                );
                y += 12.0;
                // Plain intro, wrapped whole -- never
                // truncated (the strip card shed it when
                // narrow; the floating card has the height).
                let intro = alarm_intro(active.alarm.kind, active.alarm.up, zh);
                let galley = ui.ctx().fonts(|f| {
                    f.layout(
                        intro.to_string(),
                        egui::FontId::proportional(12.5),
                        pal.text,
                        rx - lx,
                    )
                });
                let intro_h = galley.size().y;
                painter.galley(Pos2::new(lx, y), galley, pal.text);
                y += intro_h + 14.0;
                // Live horizons with pool amplitude ranks,
                // same row language as the hover card. 4h
                // joins the strip card's 5m/15m/1h: the
                // floating card has the height, and 4h is
                // part of the resonance read. Row spacing
                // adapts to the wrapped intro height so a
                // long English intro never pushes rows
                // into the bottom honesty lines.
                let rows_bottom = draw.bottom() - 56.0;
                let row_h = ((rows_bottom - y) / 5.0).clamp(17.0, 22.0);
                for h in 0..4usize {
                    let (val, vcol) = match cell.changes[h] {
                        Some(v) => (
                            fmt_horizon_pct(v),
                            if v >= 0.0 { pal.up } else { pal.down },
                        ),
                        None => ("—".to_string(), pal.faint),
                    };
                    let mut rank = cell.ranks[h]
                        .map(|r| {
                            if zh {
                                format!("池內幅度#{r}")
                            } else {
                                format!("pool #{r}")
                            }
                        })
                        .unwrap_or_default();
                    if h == active.alarm.trigger_horizon {
                        if zh {
                            rank.push_str(" · 觸發");
                        } else {
                            rank.push_str(" - trigger");
                        }
                    }
                    painter.text(
                        Pos2::new(lx, y),
                        egui::Align2::LEFT_CENTER,
                        horizon_label(h),
                        egui::FontId::proportional(11.5),
                        pal.faint,
                    );
                    painter.text(
                        Pos2::new(lx + 34.0, y),
                        egui::Align2::LEFT_CENTER,
                        val,
                        egui::FontId::proportional(12.5),
                        vcol,
                    );
                    painter.text(
                        Pos2::new(rx, y),
                        egui::Align2::RIGHT_CENTER,
                        rank,
                        egui::FontId::proportional(11.0),
                        if h == active.alarm.trigger_horizon {
                            col
                        } else {
                            pal.faint
                        },
                    );
                    y += row_h;
                }
                // Trigger strength vs the anomaly line the
                // classification already uses (uncalibrated,
                // labelled as such below).
                if y + 8.0 <= rows_bottom {
                    painter.text(
                        Pos2::new(lx, y),
                        egui::Align2::LEFT_CENTER,
                        if zh {
                            format!(
                                "觸發強度 {:.1}× 異動線",
                                active.alarm.strength
                            )
                        } else {
                            format!(
                                "Trigger strength {:.1}x anomaly line",
                                active.alarm.strength
                            )
                        },
                        egui::FontId::proportional(11.0),
                        pal.muted,
                    );
                }
                // Honesty + anti-spam terms pinned to the
                // card bottom, always visible.
                let disclaimer = if zh {
                    "未校準·純指標·唔係投資建議"
                } else {
                    "Uncalibrated - indicator only - not investment advice"
                };
                let terms = if zh {
                    "同一幣冷卻15分鐘 · 同時最多3格"
                } else {
                    "15m cooldown per coin - max 3 cells"
                };
                painter.line_segment(
                    [
                        Pos2::new(lx, draw.bottom() - 48.0),
                        Pos2::new(rx, draw.bottom() - 48.0),
                    ],
                    egui::Stroke::new(1.0_f32, pal.hairline),
                );
                painter.text(
                    Pos2::new(lx, draw.bottom() - 34.0),
                    egui::Align2::LEFT_CENTER,
                    disclaimer,
                    egui::FontId::proportional(11.5),
                    pal.muted,
                );
                painter.text(
                    Pos2::new(lx, draw.bottom() - 16.0),
                    egui::Align2::LEFT_CENTER,
                    terms,
                    egui::FontId::proportional(10.5),
                    pal.faint,
                );
            });
        if clicked {
            self.ripple_cursor = pool_idx;
            if let Some(pos) = order.iter().position(|&i| i == pool_idx) {
                self.ripple_page = pos / 24;
            }
            self.select_focus_coin(&active.coin);
            self.wall_mouse_input_at = Some(Instant::now());
        }
        clicked
    }


    fn ui_ripple_note(
        &mut self,
        ui: &mut egui::Ui,
        pal: &theme::Palette,
        _texts: &i18n::T,
        rect: Rect,
        pool_len: usize,
        pages: usize,
    ) {
        let zh = self.settings.lang == Lang::Zh;
        let (eff_scope, eff_watch) =
            ripple_effective_scope(self.scope, self.wall_watch);
        let scope_label = if eff_watch {
            if zh { "自選" } else { "Watchlist" }
        } else {
            eff_scope.label()
        };
        let note = if zh {
            format!(
                "池＝{scope_label}7日量頭{} · #＝7日量排名 · 一列只出5m · 下圖1m最近1h（標明口徑）· 抬頭三block懸浮展開 · 雙擊入單圖",
                pool_len.min(100)
            )
        } else {
            format!(
                "Pool = {scope_label} top {} 7d volume - # = 7d rank - top row 5m only - 1m last-1h chart below - header blocks expand on hover - double-click Single",
                pool_len.min(100)
            )
        };
        let page_label = if zh {
            format!("第{}/{}頁", self.ripple_page + 1, pages)
        } else {
            format!("Page {}/{}", self.ripple_page + 1, pages)
        };
        let prev_label = if zh { "‹ 上一頁" } else { "‹ Prev" };
        let next_label = if zh { "下一頁 ›" } else { "Next ›" };
        let font = egui::FontId::proportional(11.0);
        let measure = |t: &str| {
            ui.ctx().fonts(|f| {
                f.layout_no_wrap(t.to_string(), font.clone(), pal.muted)
                    .size()
                    .x
            })
        };
        let prev_w = measure(prev_label) + 16.0;
        let next_w = measure(next_label) + 16.0;
        let label_w = measure(&page_label);
        let pager_w = prev_w + 8.0 + label_w + 8.0 + next_w;
        // Two-tier legend (2.10.53 tiers, 2.10.54 cell
        // wave): light own-cell pulse vs alarm wave
        // spreading cell to cell, drawn as vector mini
        // cell frames + one short line. Reserved width
        // -- the pool note sheds first, the legend never
        // truncates.
        let legend = if zh {
            "輕脈動＝Wall 1m即時提示 · 警報波逐格擴散＝短線1–4h機會提示"
        } else {
            "Light pulse = Wall 1m nudge - Alarm wave spreads cell to cell = 1-4h hint"
        };
        let legend_icons_w = 46.0;
        let legend_w = legend_icons_w + measure(legend);
        let note_w = (rect.width() - pager_w - legend_w - 24.0).max(60.0);
        let mut note_text = note;
        if measure(&note_text) > note_w {
            while !note_text.is_empty()
                && measure(&format!("{note_text}…")) > note_w
            {
                note_text.pop();
            }
            note_text.push('…');
        }
        let painter = ui.painter_at(rect);
        painter.text(
            Pos2::new(rect.left(), rect.center().y),
            egui::Align2::LEFT_CENTER,
            &note_text,
            font.clone(),
            pal.muted,
        );
        // Legend mini cells: one faint single frame
        // (light: own cell only) beside a 3x3 mini grid
        // with the centre strongest and neighbours lit
        // weaker (alarm: wave spreads cell to cell) --
        // the same encoding the cells use, no circles.
        let legend_x = rect.right() - pager_w - 12.0 - legend_w;
        let cy = rect.center().y;
        painter.rect_stroke(
            Rect::from_center_size(Pos2::new(legend_x + 8.0, cy), Vec2::new(13.0, 13.0)),
            3.0,
            egui::Stroke::new(1.2_f32, pal.muted),
            egui::StrokeKind::Inside,
        );
        for dr in -1i32..=1 {
            for dc in -1i32..=1 {
                let centre = dr == 0 && dc == 0;
                let (w, a) = if centre { (1.8_f32, 255u8) } else { (1.0, 110) };
                let cell = Rect::from_center_size(
                    Pos2::new(
                        legend_x + 30.0 + dc as f32 * 7.0,
                        cy + dr as f32 * 7.0,
                    ),
                    Vec2::new(6.0, 6.0),
                );
                if centre {
                    painter.rect_filled(
                        cell,
                        1.5,
                        egui::Color32::from_rgba_unmultiplied(
                            pal.accent.r(),
                            pal.accent.g(),
                            pal.accent.b(),
                            60,
                        ),
                    );
                }
                painter.rect_stroke(
                    cell,
                    1.5,
                    egui::Stroke::new(
                        w,
                        egui::Color32::from_rgba_unmultiplied(
                            pal.accent.r(),
                            pal.accent.g(),
                            pal.accent.b(),
                            a,
                        ),
                    ),
                    egui::StrokeKind::Inside,
                );
            }
        }
        painter.text(
            Pos2::new(legend_x + legend_icons_w, cy),
            egui::Align2::LEFT_CENTER,
            legend,
            font.clone(),
            pal.muted,
        );
        let mut px = rect.right() - pager_w;
        let mut page_dir: i32 = 0;
        for (label, w, dir, enabled) in [
            (prev_label, prev_w, -1i32, self.ripple_page > 0),
            (next_label, next_w, 1i32, self.ripple_page + 1 < pages),
        ] {
            if dir > 0 {
                painter.text(
                    Pos2::new(px + label_w / 2.0, rect.center().y),
                    egui::Align2::CENTER_CENTER,
                    &page_label,
                    font.clone(),
                    pal.text,
                );
                px += label_w + 8.0;
            }
            let btn = Rect::from_min_size(
                Pos2::new(px, rect.top() + 2.0),
                Vec2::new(w, 20.0),
            );
            // Hit area (2.10.64): visual 20 tall, hit
            // -8y into the grid gap / +2y to the strip
            // bottom, +-4x into label gaps = 30 tall.
            let resp = ui.allocate_rect(
                anim::hit_rect(btn, Vec2::new(w + 8.0, 36.0), (4.0, 8.0, 4.0, 2.0)),
                egui::Sense::click(),
            );
            let hovered = enabled && resp.hovered();
            let bp = ui.painter_at(btn);
            bp.rect(
                btn,
                8.0,
                if hovered { pal.raised_bg } else { pal.cell_bg },
                egui::Stroke::new(
                    1.0_f32,
                    if hovered { pal.accent } else { pal.border },
                ),
                egui::StrokeKind::Inside,
            );
            bp.text(
                btn.center(),
                egui::Align2::CENTER_CENTER,
                label,
                font.clone(),
                if enabled { pal.text } else { pal.faint },
            );
            if enabled && resp.clicked() {
                page_dir = dir;
            }
            px += w + 8.0;
        }
        if page_dir != 0 {
            self.ripple_page = wall_page_step(self.ripple_page, pool_len, page_dir);
        }
    }
}

impl App {
    /// Arrow-key cell selection on Grid Ripple, Wall
    /// contract: arrows move the cursor in display order
    /// (page follows, header follows), Enter opens Single.
    /// Left/right wrap the pool like the Wall cursor;
    /// up/down step one visual row and clamp at the ends.
    pub(crate) fn ripple_key_move(&mut self, dx: i32, dy: i32, enter: bool) {
        if self.ripple_rows.is_empty() {
            return;
        }
        let cells = self.ripple_snapshot();
        let order = self.ripple_display(&cells);
        let pos = order
            .iter()
            .position(|&i| i == self.ripple_cursor)
            .unwrap_or(0) as i32;
        let n = order.len() as i32;
        let cols = self.ripple_cols.max(1) as i32;
        let next = if dx != 0 {
            (pos + dx).rem_euclid(n)
        } else if dy != 0 {
            (pos + dy * cols).clamp(0, n - 1)
        } else {
            pos
        };
        self.ripple_cursor = order[next as usize];
        self.ripple_page = (next as usize) / 24;
        let coin = self.ripple_rows[self.ripple_cursor]
            .item
            .market
            .coin
            .clone();
        self.select_focus_coin(&coin);
        if enter {
            self.switch_view(View::Focus);
            self.chart_view.offset = 0;
        }
    }
}
