//! Market ranking, scopes, timeframes and formatting (split from model.rs in 2.10.42; behaviour unchanged).

use super::*;

use serde::{Deserialize, Serialize};

/// Market scope: HL = Crypto main dex + xyz dex merged and re-ranked.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Scope {
    Hl,
    Crypto,
    Xyz,
}

impl Scope {
    pub fn label(self) -> &'static str {
        match self {
            Scope::Hl => "HL",
            Scope::Crypto => "Crypto",
            Scope::Xyz => "xyz",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Scope::Hl => "hl",
            Scope::Crypto => "crypto",
            Scope::Xyz => "xyz",
        }
    }
    pub fn from_key(s: &str) -> Scope {
        match s {
            "crypto" => Scope::Crypto,
            "xyz" => Scope::Xyz,
            _ => Scope::Hl,
        }
    }
    pub const ALL: [Scope; 3] = [Scope::Hl, Scope::Crypto, Scope::Xyz];

    /// Keyboard shortcut digit shown on the scope buttons:
    /// 1 = HL, 2 = Crypto, 3 = xyz.
    pub fn hotkey_digit(self) -> usize {
        match self {
            Scope::Hl => 1,
            Scope::Crypto => 2,
            Scope::Xyz => 3,
        }
    }

    pub fn from_hotkey_digit(digit: usize) -> Option<Scope> {
        Scope::ALL.iter().copied().find(|s| s.hotkey_digit() == digit)
    }

    /// Index into per-scope arrays, following Scope::ALL order
    /// (HL=0, Crypto=1, xyz=2 — same as the 1/2/3 hotkeys).
    pub fn index(self) -> usize {
        match self {
            Scope::Hl => 0,
            Scope::Crypto => 1,
            Scope::Xyz => 2,
        }
    }
}

/// Counts for the list-header market selector (2.10.44):
/// [HL combined, Crypto, xyz, watchlist]. One trunk -- the
/// same all_markets universe the rows and ranks come from,
/// so the header numbers can never disagree with the list.
pub fn market_selector_counts(all: &[TickerItem], watchlist_len: usize) -> [usize; 4] {
    let crypto = all.iter().filter(|t| t.source == Scope::Crypto).count();
    let xyz = all.iter().filter(|t| t.source == Scope::Xyz).count();
    [all.len(), crypto, xyz, watchlist_len]
}

/// Selected index (0 HL / 1 Crypto / 2 xyz / 3 watchlist)
/// for the market selector. An open picker owns the state
/// (2.10.44): the list header the user is looking at is the
/// picker's, so it must show -- and switch -- the picker
/// market, not the page behind it.
pub fn market_selector_index(picker: Option<(Scope, bool)>, fallback: usize) -> usize {
    match picker {
        Some((_, true)) => 3,
        Some((scope, false)) => scope.index(),
        None => fallback.min(3),
    }
}

/// Sidebar page order (2.6): Wall first, Top 48 second, K-Line
/// (single chart) third, Settings fourth. F1..F4 follow this order.
pub const NAV_ORDER: [&str; 4] = ["wall", "list", "single", "settings"];

pub const TIMEFRAMES: [&str; 8] = ["1m", "3m", "5m", "15m", "30m", "1h", "4h", "1d"];

/// Step the timeframe through TIMEFRAMES, clamped at both ends
/// (2.9.13): 1m and 1d stop, no wrap-around. Applies to the TF
/// button wheel/click and the T key alike. `dir` is +1 or -1.
pub fn cycle_tf(current: &str, dir: i32) -> &'static str {
    let idx = TIMEFRAMES.iter().position(|tf| *tf == current).unwrap_or(3) as i32;
    let n = TIMEFRAMES.len() as i32;
    TIMEFRAMES[(idx + dir).clamp(0, n - 1) as usize]
}

/// T key TF step (2.9.20): wraps around; wheel stays clamped.
pub fn cycle_tf_wrap(current: &str, dir: i32) -> &'static str {
    let idx = TIMEFRAMES.iter().position(|tf| *tf == current).unwrap_or(3) as i32;
    TIMEFRAMES[(idx + dir).rem_euclid(TIMEFRAMES.len() as i32) as usize]
}

/// Coin-button wheel (2.9.22): loop through the FULL volume
/// ranking of the current 1/2/3 filter (not just Top 48),
/// wrapping at both ends. The Wall pages through the same
/// pool 24 cells at a time (2.10.40); rank label is the
/// combined 24h-volume rank.
pub fn full_rank_loop_idx(current: usize, steps: i32, market_len: usize) -> usize {
    let n = market_len as i32;
    if n <= 0 { return 0; }
    (current as i32 + steps).rem_euclid(n) as usize
}

/// Wall grid modes, cycled with G / the grid button (2.9.2):
/// 24 cells (6x4 full wall) -> 1 -> 2x2 (4) -> 2 rows x 4 cols (8) -> 24.
/// Wall24 pages through the whole pool (2.10.40).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum GridMode {
    Wall24,
    Single1,
    Grid2x2,
    Grid2x4,
}

impl GridMode {
    pub fn cells(self) -> usize {
        match self {
            GridMode::Wall24 => 24,
            GridMode::Single1 => 1,
            GridMode::Grid2x2 => 4,
            GridMode::Grid2x4 => 8,
        }
    }
    /// (cols, rows) for the mode. Wall24 follows the columns setting /
    /// window width in the GUI layer, so this is only its default.
    pub fn cols_rows(self) -> (usize, usize) {
        match self {
            GridMode::Wall24 => (6, 4),
            GridMode::Single1 => (1, 1),
            GridMode::Grid2x2 => (2, 2),
            GridMode::Grid2x4 => (4, 2),
        }
    }
    pub fn next(self) -> GridMode {
        match self {
            GridMode::Wall24 => GridMode::Single1,
            GridMode::Single1 => GridMode::Grid2x2,
            GridMode::Grid2x2 => GridMode::Grid2x4,
            GridMode::Grid2x4 => GridMode::Wall24,
        }
    }
    pub fn prev(self) -> GridMode {
        match self {
            GridMode::Wall24 => GridMode::Grid2x4,
            GridMode::Single1 => GridMode::Wall24,
            GridMode::Grid2x2 => GridMode::Single1,
            GridMode::Grid2x4 => GridMode::Grid2x2,
        }
    }
    /// Stepped with ends (2.9.17): order 24 -> 1 -> 4 -> 8,
    /// stops at both ends, never wraps (wheel / click / G).
    pub fn stepped(self, dir: i32) -> GridMode {
        let order = [GridMode::Wall24, GridMode::Single1, GridMode::Grid2x2, GridMode::Grid2x4];
        let i = order.iter().position(|m| *m == self).unwrap_or(0) as i32;
        order[(i + dir).clamp(0, order.len() as i32 - 1) as usize]
    }
    pub fn label(self) -> &'static str {
        match self {
            GridMode::Wall24 => "24",
            GridMode::Single1 => "1",
            GridMode::Grid2x2 => "4", // 2.9.13: face shows cell count, not shape
            GridMode::Grid2x4 => "8",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            GridMode::Wall24 => "24",
            GridMode::Single1 => "1",
            GridMode::Grid2x2 => "2x2",
            GridMode::Grid2x4 => "2x4",
        }
    }
    pub fn from_key(s: &str) -> GridMode {
        match s {
            "1" => GridMode::Single1,
            "2x2" => GridMode::Grid2x2,
            "2x4" | "2x6" => GridMode::Grid2x4, // "2x6" = pre-2.4.1 saved mode, migrated
            _ => GridMode::Wall24,
        }
    }
    /// Number of non-overlapping pages over a pool of `total` markets.
    pub fn page_count(self, total: usize) -> usize {
        if total == 0 {
            return 1;
        }
        (total + self.cells() - 1) / self.cells()
    }
    /// Rank indices shown on `page` (wraps page into range).
    pub fn page_range(self, page: usize, total: usize) -> std::ops::Range<usize> {
        if total == 0 {
            return 0..0;
        }
        let pages = self.page_count(total);
        let start = (page % pages) * self.cells();
        start..(start + self.cells()).min(total)
    }
}

/// Auto grid capacity from the wall area size (2.6): big window
/// 24 cells, medium 8 (2x4), smaller 4 (2x2), smallest 1.
/// Breakpoints are on the wall content area (after sidebar/header),
/// sized so a cell stays wide/tall enough for its text.
/// Hysteresis: upgrading needs the new tier's breakpoint +40px,
/// downgrading happens 40px below the current tier's breakpoint,
/// so dragging across a boundary never flaps between modes.
pub fn grid_capacity(current: GridMode, width: f32, height: f32) -> GridMode {
    // (mode, min width, min height), largest first
    const TIERS: [(GridMode, f32, f32); 4] = [
        (GridMode::Wall24, 1080.0, 520.0),
        (GridMode::Grid2x4, 760.0, 340.0),
        (GridMode::Grid2x2, 520.0, 300.0),
        (GridMode::Single1, 0.0, 0.0),
    ];
    const HYST: f32 = 40.0;
    let raw = TIERS
        .iter()
        .find(|(_, w, h)| width >= *w && height >= *h)
        .map(|(m, _, _)| *m)
        .unwrap_or(GridMode::Single1);
    if raw.cells() > current.cells() {
        // upgrade only with margin past the breakpoint
        let (_, w, h) = TIERS.iter().find(|(m, _, _)| *m == raw).unwrap();
        if width >= w + HYST && height >= h + HYST {
            raw
        } else {
            current
        }
    } else if raw.cells() < current.cells() {
        // downgrade only once clearly below current breakpoint
        let (_, w, h) = TIERS.iter().find(|(m, _, _)| *m == current).unwrap();
        if width < w - HYST || height < h - HYST {
            raw
        } else {
            current
        }
    } else {
        current
    }
}

/// Effective grid = the smaller of the user's manual preference
/// and what fits: Enter/manual choice sticks while it fits, a
/// shrinking window auto-downgrades, enlarging restores the manual
/// choice (default preference 24 = fully automatic 1/4/8/24).
pub fn effective_grid(preference: GridMode, capacity: GridMode) -> GridMode {
    if preference.cells() <= capacity.cells() {
        preference
    } else {
        capacity
    }
}

/// One ticker-tape entry: a market plus which dex it came from
/// (Crypto main dex or xyz; the HL scope is the two merged).
#[derive(Clone, Debug)]
pub struct TickerItem {
    pub market: Market,
    pub source: Scope, // Scope::Crypto or Scope::Xyz
    /// 1-based rank by 24h volume within the list it came from
    /// (per-market Top-48, or combined all-market for search).
    pub rank: usize,
}

/// Merge the two dexes into one ticker pool: de-duplicated by coin,
/// ranked by rolling 24h volume, top `limit` (48 by default, so the
/// tape carries more than the 24 wall cells).
pub fn merge_ticker(crypto: Vec<Market>, xyz: Vec<Market>, limit: usize) -> Vec<TickerItem> {
    let mut seen = std::collections::HashSet::new();
    let mut all: Vec<TickerItem> = Vec::new();
    for (markets, source) in [(crypto, Scope::Crypto), (xyz, Scope::Xyz)] {
        for m in markets {
            if m.day_volume > 0.0 && m.price > 0.0 && seen.insert(m.coin.clone()) {
                all.push(TickerItem { market: m, source, rank: 0 });
            }
        }
    }
    all.sort_by(|a, b| {
        b.market
            .day_volume
            .partial_cmp(&a.market.day_volume)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    all.truncate(limit);
    for (i, item) in all.iter_mut().enumerate() {
        item.rank = i + 1;
    }
    all
}

/// EVERY market on both dexes (2.7 full-market search): no volume/
/// price filter — illiquid coins are still findable — de-duplicated
/// by coin id, ranked by 24h volume. Derived from the same meta
/// payload as the ranking/ticker/Top-48 lists, so search never
/// fires an extra request.
pub fn all_markets(crypto: Vec<Market>, xyz: Vec<Market>) -> Vec<TickerItem> {
    let mut seen = std::collections::HashSet::new();
    let mut all: Vec<TickerItem> = Vec::new();
    for (markets, source) in [(crypto, Scope::Crypto), (xyz, Scope::Xyz)] {
        for m in markets {
            if !m.coin.is_empty() && seen.insert(m.coin.clone()) {
                all.push(TickerItem { market: m, source, rank: 0 });
            }
        }
    }
    all.sort_by(|a, b| {
        b.market
            .day_volume
            .partial_cmp(&a.market.day_volume)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for (i, item) in all.iter_mut().enumerate() {
        item.rank = i + 1;
    }
    all
}

/// Mini mode pool size (2.9.25): HL Top 48 by 24h volume.
pub const MINI_POOL: usize = 48;

/// Dock window size 660x515 (1.28:1, 2.9.43): one-line
/// info bar on top (incl. window %), full-width 16:9
/// chart (644x362), five ticker cells flat in one
/// horizontal single-line strip under it, bottom
/// toggle/hint/clock row. Freely draggable; position is
/// recorded in the DB and restored, defaulting to the
/// top-right corner (dock_top_right_pos_exact) only when
/// never moved.
pub const DOCK_W: f32 = 660.0;
pub const DOCK_H: f32 = 515.0; // 660 / 1.28 (2.9.43)

/// Next index in the mini Top-48 pool. `cur` is None when the
/// current coin sits outside the pool: stepping forward lands
/// on #1, backward on #48. Auto carousel wraps; wheel stops
/// at both ends.
pub fn mini_next_idx(cur: Option<usize>, len: usize, dir: i32, wrap: bool) -> Option<usize> {
    if len == 0 { return None; }
    let n = len as i32;
    Some(match cur {
        Some(i) if wrap => (i as i32 + dir).rem_euclid(n) as usize,
        Some(i) => (i as i32 + dir).clamp(0, n - 1) as usize,
        // 2.10.28: current coin outside the pool must
        // never teleport to the last coin on one wheel
        // notch (Yip bug); enter the pool at its head.
        // Callers that know the full ranking pass the
        // clamped full-list index instead (dock.rs).
        None => 0,
    })
}

/// Dock ticker window (2.9.32): five pool indices in the
/// thin strip above the bottom row — one before, the showing
/// coin always lit in the SECOND slot, then +1/+2/+3 —
/// wrapping inside the Top-48 pool. When the progress inside
/// the showing slot finishes, the next coin lights up, still
/// in slot two; the strip shifts under it. Pools shorter
/// than five return whole.
pub fn dock_window_indices(cur: usize, len: usize) -> Vec<usize> {
    if len == 0 { return Vec::new(); }
    if len <= 5 { return (0..len).collect(); }
    let n = len as i32;
    (-1..=3)
        .map(|d| (cur as i32 + d).rem_euclid(n) as usize)
        .collect()
}

/// Full-market search (2.7): case-insensitive match across BOTH
/// dexes (xyz coins keep their `xyz:` prefix), ranked by relevance
/// — exact name, then prefix, then substring — and by 24h volume
/// inside each tier. Returns (top `limit` rows, total matches) so
/// the UI can show "50 / 123".
pub fn search_markets(
    all: &[TickerItem],
    query: &str,
    limit: usize,
) -> (Vec<TickerItem>, usize) {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return (Vec::new(), 0);
    }
    let mut hits: Vec<(u8, &TickerItem)> = Vec::new();
    for item in all {
        let coin = item.market.coin.to_lowercase();
        let short = item.market.short_name().to_lowercase();
        let tier = if coin == q || short == q {
            0
        } else if coin.starts_with(&q) || short.starts_with(&q) {
            1
        } else if coin.contains(&q) {
            2
        } else {
            continue;
        };
        hits.push((tier, item));
    }
    hits.sort_by(|a, b| {
        a.0.cmp(&b.0).then_with(|| {
            b.1.market
                .day_volume
                .partial_cmp(&a.1.market.day_volume)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    });
    let total = hits.len();
    (
        hits.into_iter().take(limit).map(|(_, i)| i.clone()).collect(),
        total,
    )
}

/// List sort order (2.7): picker / List mode / watchlist. The wall
/// ranking itself always stays 24h-volume order. `Custom` is the
/// watchlist's manual order (only meaningful there).
/// Every sortable column has an ascending and a descending mode
/// (2.9.10): clicking a List/picker column header toggles between
/// the pair, arrow shows the direction. The plain names keep the
/// historical default direction (Volume/Price/Funding = descending,
/// Name = ascending) so stored settings keys stay compatible.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SortMode {
    Volume,
    VolumeAsc,
    ChangeDesc,
    ChangeAsc,
    Price,
    PriceAsc,
    Name,
    NameDesc,
    Funding,
    FundingAsc,
    Custom,
}
impl SortMode {
    pub const ALL: [SortMode; 11] = [
        SortMode::Volume,
        SortMode::VolumeAsc,
        SortMode::ChangeDesc,
        SortMode::ChangeAsc,
        SortMode::Price,
        SortMode::PriceAsc,
        SortMode::Name,
        SortMode::NameDesc,
        SortMode::Funding,
        SortMode::FundingAsc,
        SortMode::Custom,
    ];
    pub fn key(self) -> &'static str {
        match self {
            SortMode::Volume => "volume",
            SortMode::VolumeAsc => "volume_asc",
            SortMode::ChangeDesc => "change_desc",
            SortMode::ChangeAsc => "change_asc",
            SortMode::Price => "price",
            SortMode::PriceAsc => "price_asc",
            SortMode::Name => "name",
            SortMode::NameDesc => "name_desc",
            SortMode::Funding => "funding",
            SortMode::FundingAsc => "funding_asc",
            SortMode::Custom => "custom",
        }
    }
    pub fn from_key(v: &str) -> SortMode {
        match v {
            "volume_asc" => SortMode::VolumeAsc,
            "change_desc" => SortMode::ChangeDesc,
            "change_asc" => SortMode::ChangeAsc,
            "price" => SortMode::Price,
            "price_asc" => SortMode::PriceAsc,
            "name" => SortMode::Name,
            "name_desc" => SortMode::NameDesc,
            "funding" => SortMode::Funding,
            "funding_asc" => SortMode::FundingAsc,
            "custom" => SortMode::Custom,
            _ => SortMode::Volume,
        }
    }
    /// True when rows run small -> large (header arrow up).
    pub fn is_ascending(self) -> bool {
        matches!(
            self,
            SortMode::VolumeAsc
                | SortMode::ChangeAsc
                | SortMode::PriceAsc
                | SortMode::Name
                | SortMode::FundingAsc
        )
    }
    /// The opposite direction of the same column (header re-click).
    pub fn toggled(self) -> SortMode {
        match self {
            SortMode::Volume => SortMode::VolumeAsc,
            SortMode::VolumeAsc => SortMode::Volume,
            SortMode::ChangeDesc => SortMode::ChangeAsc,
            SortMode::ChangeAsc => SortMode::ChangeDesc,
            SortMode::Price => SortMode::PriceAsc,
            SortMode::PriceAsc => SortMode::Price,
            SortMode::Name => SortMode::NameDesc,
            SortMode::NameDesc => SortMode::Name,
            SortMode::Funding => SortMode::FundingAsc,
            SortMode::FundingAsc => SortMode::Funding,
            SortMode::Custom => SortMode::Custom,
        }
    }
    /// True when `self` sorts the same column as `other`
    /// (either direction) — header active-state test.
    pub fn same_column(self, other: SortMode) -> bool {
        self == other || self.toggled() == other
    }
}

/// Sort list rows in place. Custom = keep the given order (the
/// watchlist's stored sequence); every other mode is a stable
/// sort so equal values keep volume order.
pub fn sort_items(items: &mut [TickerItem], mode: SortMode) {
    use std::cmp::Ordering;
    match mode {
        SortMode::Custom => {}
        SortMode::Volume => items.sort_by(|a, b| {
            b.market.day_volume.partial_cmp(&a.market.day_volume).unwrap_or(Ordering::Equal)
        }),
        SortMode::VolumeAsc => items.sort_by(|a, b| {
            a.market.day_volume.partial_cmp(&b.market.day_volume).unwrap_or(Ordering::Equal)
        }),
        SortMode::ChangeDesc => items.sort_by(|a, b| {
            b.market.change_24h_pct().partial_cmp(&a.market.change_24h_pct()).unwrap_or(Ordering::Equal)
        }),
        SortMode::ChangeAsc => items.sort_by(|a, b| {
            a.market.change_24h_pct().partial_cmp(&b.market.change_24h_pct()).unwrap_or(Ordering::Equal)
        }),
        SortMode::Price => items.sort_by(|a, b| {
            b.market.price.partial_cmp(&a.market.price).unwrap_or(Ordering::Equal)
        }),
        SortMode::PriceAsc => items.sort_by(|a, b| {
            a.market.price.partial_cmp(&b.market.price).unwrap_or(Ordering::Equal)
        }),
        SortMode::Name => items.sort_by(|a, b| a.market.coin.cmp(&b.market.coin)),
        SortMode::NameDesc => items.sort_by(|a, b| b.market.coin.cmp(&a.market.coin)),
        SortMode::Funding => items.sort_by(|a, b| {
            b.market.funding.partial_cmp(&a.market.funding).unwrap_or(Ordering::Equal)
        }),
        SortMode::FundingAsc => items.sort_by(|a, b| {
            a.market.funding.partial_cmp(&b.market.funding).unwrap_or(Ordering::Equal)
        }),
    }
}

/// Watchlist toggle: add at the end if absent, remove if present.
/// Returns true when the coin is now IN the watchlist.
pub fn toggle_watchlist(list: &mut Vec<String>, coin: &str) -> bool {
    if let Some(i) = list.iter().position(|c| c == coin) {
        list.remove(i);
        false
    } else {
        list.push(coin.to_string());
        true
    }
}

/// Move a watchlist coin one step up (-1) / down (+1), clamped.
pub fn move_watchlist(list: &mut [String], coin: &str, dir: i32) {
    let Some(i) = list.iter().position(|c| c == coin) else { return };
    let j = i as i32 + dir;
    if j >= 0 && (j as usize) < list.len() {
        list.swap(i, j as usize);
    }
}

/// Per-market Top-48 lists for the exchange-style coin picker
/// (2.6): HL = both dexes merged, Crypto = main dex only,
/// xyz = xyz dex only — each ranked by 24h volume, capped at 48.
/// Derived from the same meta payload as the wall ranking and the
/// ticker tape, so opening a picker never refetches.
pub fn top48_lists(
    crypto: Vec<Market>,
    xyz: Vec<Market>,
) -> [Vec<TickerItem>; 3] {
    let hl = merge_ticker(crypto.clone(), xyz.clone(), 48);
    let crypto48 = merge_ticker(crypto, Vec::new(), 48);
    let xyz48 = merge_ticker(Vec::new(), xyz, 48);
    let mut out: [Vec<TickerItem>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    out[Scope::Hl.index()] = hl;
    out[Scope::Crypto.index()] = crypto48;
    out[Scope::Xyz.index()] = xyz48;
    out
}

/// Seconds until the next hourly funding settlement (Hyperliquid
/// settles funding every hour on the hour, UTC).
pub fn secs_to_next_funding(now_ms: i64) -> i64 {
    let hour = 3_600_000i64;
    let into = now_ms.rem_euclid(hour);
    ((hour - into) / 1000).max(0)
}

/// One price alert (2.8): fires once when price crosses target.
#[derive(Clone, Debug, PartialEq)]
pub struct PriceAlert {
    pub coin: String,
    pub target: f64,
    /// true = fires crossing up through target, false = down.
    pub above: bool,
}
impl PriceAlert {
    pub fn to_line(&self) -> String {
        format!("{}|{}|{}", self.coin, self.target, if self.above { 1 } else { 0 })
    }
    pub fn from_line(line: &str) -> Option<PriceAlert> {
        let mut it = line.split('|');
        let coin = it.next()?.trim().to_string();
        let target: f64 = it.next()?.parse().ok()?;
        let above = it.next()? == "1";
        if coin.is_empty() || target <= 0.0 {
            return None;
        }
        Some(PriceAlert { coin, target, above })
    }
    /// Cross detection between two successive prices. A first
    /// observation already past the target also fires (prev<=0).
    pub fn triggered(&self, prev: f64, now: f64) -> bool {
        if now <= 0.0 {
            return false;
        }
        if self.above {
            now >= self.target && (prev <= 0.0 || prev < self.target)
        } else {
            now <= self.target && (prev <= 0.0 || prev > self.target)
        }
    }
}


/// Yip's 2.10.34 convention). |delta| >= 3 is emphasised
/// (full up/down colour); smaller moves stay muted, the
/// same noise filter the ticker capsule uses.
pub const RANK_MOVE_TOP: usize = 48;
pub const RANK_MOVE_EMPHASIS: i32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RankMove {
    /// Rank 0 (unranked placeholder) or below the Top 48:
    /// render nothing.
    OutsideTop48,
    /// Inside the Top 48 but no ~1m-ago baseline yet
    /// (startup, or just climbed in): render "—".
    NoBaseline,
    /// Baseline exists and the rank did not move: "--".
    Flat,
    /// Climbed (+) or dropped (-) this many places.
    Moved(i32),
}

/// Rank delta vs the baseline snapshot: positive = climbed
/// (old rank number bigger than the new one).
pub fn rank_delta(old_rank: usize, new_rank: usize) -> i32 {
    old_rank as i32 - new_rank as i32
}

pub fn rank_move(rank: usize, delta: Option<i32>) -> RankMove {
    if rank == 0 || rank > RANK_MOVE_TOP {
        return RankMove::OutsideTop48;
    }
    match delta {
        None => RankMove::NoBaseline,
        Some(0) => RankMove::Flat,
        Some(d) => RankMove::Moved(d),
    }
}

pub fn rank_move_emphasised(delta: i32) -> bool {
    delta.abs() >= RANK_MOVE_EMPHASIS
}

/// List 24h rank label (2.10.39, Yip: "list 顯示 24h 排行
/// 順位"): every row prints its true combined-market 24h
/// volume rank as "#N" -- the whole market, not just the
/// Top 48 -- and the number never follows display order:
/// sorting, scope filter, search and watchlist all clone
/// the TickerItem with its rank intact (all_markets assigns
/// it once from day_volume; sort_items only reorders rows).
/// Rank 0 is the unranked watchlist placeholder (coin not
/// in the loaded universe yet): honest "—", never a fake
/// position. Distinct from the 1m rank-MOVE column beside
/// it, which is a delta, not a position.
pub fn rank_label(rank: usize) -> String {
    if rank > 0 {
        format!("#{rank}")
    } else {
        "\u{2014}".to_string()
    }
}

/// Wall 24h rank-change bubble (2.10.40, Yip: "再詳細
/// 右上角，照樣用氣泡呈現二十四小時排行變化，wall 上"):
/// ONE floating bubble straddling each Wall cell's top
/// frame at the top-right corner, back in the 2.10.35/36
/// bubble form but rank-only -- the flame / 90m heat
/// statistics deleted in 2.10.37 stay deleted. Content is
/// more detailed than the old bubble: hand-drawn podium
/// triangle (theme::draw_rank_triangle, 2.10.36 icon
/// language, never an emoji or ▲/▼ glyph) + "24h" label +
/// places moved vs the long-window baseline (2.10.43:
/// full-market rank snapshots persisted in the DB, delta
/// vs ~24h ago, label showing the true window while
/// history builds -- the 2.10.40 ~1m comparison under a
/// "24h" label only ever read flat). The List "1m順位"
/// column keeps its own honest 1-minute window. Every
/// rank carries a baseline; before the first one (or a
/// coin newer than it) the bubble reads "24h —", never
/// a dressed-up number; unchanged reads "--".
/// |delta| >= 3 is full up/down colour, smaller moves
/// stay muted (the ticker noise rule). Narrow cells drop
/// the "24h" label and keep icon + number (compact tier,
/// measured widths, never truncated).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PillTier {
    Up,
    Down,
    Muted,
}

/// Bubble visibility (2.10.35 gate, restored 2.10.40):
/// hovered (pointer resting on the cell -- pure preview,
/// 2.10.37: showing the bubble never selects), selected
/// (cursor cell while its selection frame is visible,
/// see wall_badge_selected), or inside the 15-minute
/// rank-change trigger window. Every other cell is clean.
/// Bubble visibility (2.10.50, Yip: "排名永遠按滾動24算
/// 怎麼變動了沒有正確顯示"): ranking is ALWAYS the
/// rolling-24h-volume combined rank (HL dayNtlVlm,
/// Crypto+xyz merged), and the bubble delta is that
/// rank now vs the rank ~24h ago. A real non-flat move
/// is therefore always on screen -- before this, the
/// bubble only appeared on hover / selection / a
/// 15-minute trigger, so genuine 24h moves sat hidden
/// at rest and the Wall looked like nothing ever moved.
/// Flat / unknown stays hover-or-selected only (flat
/// never camps on the Wall, 2.10.43 rule kept).
pub fn wall_badge_visible(
    hovered: bool,
    selected: bool,
    triggered: bool,
    delta: Option<i32>,
) -> bool {
    hovered || selected || triggered || matches!(delta, Some(d) if d != 0)
}

/// Rank deltas vs a baseline snapshot (2.10.50):
/// delta = baseline_rank - current_rank, so positive
/// means the coin climbed (rank number fell). Coins
/// absent from the baseline get no delta (unknown,
/// never a fake flat); coins absent now are dropped.
pub fn rank_deltas_vs_baseline(
    current: &std::collections::HashMap<String, usize>,
    baseline: &std::collections::HashMap<String, usize>,
) -> std::collections::HashMap<String, i32> {
    current
        .iter()
        .filter_map(|(coin, rank)| {
            baseline
                .get(coin)
                .map(|old| (coin.clone(), rank_delta(*old, *rank)))
        })
        .collect()
}

/// Whether the cursor cell counts as "selected" for the
/// bubble: only while its selection frame is visible
/// (2.10.24 input recency); once the frame fades the
/// bubble goes with it and the Wall returns to clean.
pub fn wall_badge_selected(is_cursor: bool, selection_alpha: f32) -> bool {
    is_cursor && selection_alpha > 0.01
}

/// Rank-change trigger window (2.10.35, restored
/// 2.10.40): from the moment a coin's combined 24h-volume
/// rank position changes, its bubble stays up for 15
/// minutes without hover; another change inside the
/// window restarts the 15 minutes; no new change folds it
/// away (hover/selected only after that). Persisted in
/// the settings kv ("wall_rank_trigger_15m", the same key
/// 2.10.35 used -- stale values from an old DB parse
/// tolerantly and expired ones are dropped, never crash)
/// so an unexpired trigger survives a restart.
pub const RANK_TRIGGER_MS: i64 = 15 * 60_000;

/// Record one rank observation: a position change against
/// the previous snapshot (re)starts the trigger at
/// `now_ms` and returns true. No previous snapshot (first
/// sighting / no baseline, the "—" state) never triggers,
/// and an unchanged rank (the "--" state) never triggers
/// or extends an existing window.
pub fn rank_trigger_record(
    map: &mut std::collections::HashMap<String, i64>,
    coin: &str,
    prev_rank: Option<usize>,
    rank: usize,
    now_ms: i64,
) -> bool {
    match prev_rank {
        Some(prev) if prev != rank => {
            map.insert(coin.to_string(), now_ms);
            true
        }
        _ => false,
    }
}

/// True while `triggered_at` is inside the 15-minute
/// window. Future stamps do not count as active (the
/// parser clamps small clock skew before this is asked).
pub fn rank_trigger_active(triggered_at: Option<i64>, now_ms: i64) -> bool {
    match triggered_at {
        Some(at) => now_ms >= at && now_ms - at < RANK_TRIGGER_MS,
        None => false,
    }
}

/// Serialise rank triggers for the settings kv: a "v1"
/// header, then "coin<TAB>triggered_ms" per coin, expired
/// entries omitted, coins sorted for stable output.
pub fn rank_trigger_serialize(
    map: &std::collections::HashMap<String, i64>,
    now_ms: i64,
) -> String {
    let mut out = String::from("v1\n");
    let mut coins: Vec<&String> = map.keys().collect();
    coins.sort();
    for coin in coins {
        if rank_trigger_active(Some(map[coin]), now_ms) {
            out.push_str(&format!("{coin}\t{}\n", map[coin]));
        }
    }
    out
}

/// Parse the settings-kv rank triggers, tolerating any
/// corruption: bad lines/numbers skipped, expired and
/// far-future stamps dropped (2m clock-skew allowance,
/// clamped to now so the window never runs long). An old
/// DB's stale value therefore loads as empty, not a crash.
pub fn rank_trigger_parse(
    text: &str,
    now_ms: i64,
) -> std::collections::HashMap<String, i64> {
    let mut map = std::collections::HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line == "v1" {
            continue;
        }
        let Some((coin, stamp)) = line.split_once('\t') else {
            continue;
        };
        let coin = coin.trim();
        if coin.is_empty() {
            continue;
        }
        if let Ok(raw) = stamp.trim().parse::<i64>() {
            let ts = raw.min(now_ms);
            if raw - now_ms <= 120_000 && rank_trigger_active(Some(ts), now_ms) {
                map.insert(coin.to_string(), ts);
            }
        }
    }
    map
}

/// Rank-history baseline (2.10.43, Yip screenshot: every
/// bubble read "24h --"): the 2.10.40 bubble labelled
/// "24h" but compared against a ~1-minute-ago snapshot,
/// and a 24h-volume rank essentially never moves in one
/// minute, so flat was the only state anyone ever saw --
/// while the 15-minute trigger kept those flat bubbles
/// up long after the flicker that raised them. The fix
/// is a real long-window baseline: full-market rank
/// snapshots sampled every 5 minutes and persisted in
/// the DB for 26h, delta vs the snapshot closest to
/// 24h ago. Until a day of history exists the oldest
/// snapshot at least 10 minutes old is the baseline and
/// the bubble label says its true age ("10m", "6h",
/// then "24h") -- never a dressed-up window. All ranks
/// carry a baseline (not just the Top 48), so cells
/// below #48 show their move too.
pub const RANK_HISTORY_SAMPLE_MS: i64 = 5 * 60_000;
pub const RANK_HISTORY_KEEP_MS: i64 = 26 * 3_600_000;
pub const RANK_BASELINE_TARGET_MS: i64 = 24 * 3_600_000;
pub const RANK_BASELINE_MIN_AGE_MS: i64 = 10 * 60_000;

/// Pick the baseline snapshot timestamp from ascending
/// snapshot times: the one closest to 24h ago once any
/// snapshot is at least ~23h old; before that, the
/// oldest snapshot that clears the minimum age (so the
/// window grows honestly toward 24h). None while every
/// snapshot is younger than the minimum.
pub fn rank_baseline_pick(times: &[i64], now_ms: i64) -> Option<i64> {
    let eligible: Vec<i64> = times
        .iter()
        .copied()
        .filter(|ts| now_ms - ts >= RANK_BASELINE_MIN_AGE_MS)
        .collect();
    let oldest = *eligible.first()?;
    if now_ms - oldest >= RANK_BASELINE_TARGET_MS - 3_600_000 {
        let target = now_ms - RANK_BASELINE_TARGET_MS;
        eligible
            .into_iter()
            .min_by_key(|ts| (ts - target).abs())
    } else {
        Some(oldest)
    }
}

/// Bubble window label from the baseline's true age:
/// minutes under 90m, rounded hours after ("24h" once
/// the day-old snapshot is in reach).
pub fn rank_baseline_label(age_ms: i64) -> String {
    let mins = (age_ms.max(0) / 60_000).max(1);
    if mins < 90 {
        format!("{mins}m")
    } else {
        format!("{}h", (mins + 30) / 60)
    }
}

/// A triggered bubble only stays up while its content
/// is a real move: the 2.10.40 gate kept 15-minute
/// triggers visible with "--" content (the 1-minute
/// delta had already returned to flat), which is the
/// screenshot Yip flagged. Hover/selected still show
/// flat honestly; the trigger alone never does.
pub fn wall_badge_triggered(active: bool, delta: Option<i32>) -> bool {
    active && matches!(delta, Some(d) if d != 0)
}

/// Rank bubble content (2.10.40, window fixed 2.10.43):
/// (podium-triangle direction -- Some(true) up /
/// Some(false) down / None for flat or unknown, which
/// draw no triangle --, the window label when the tier
/// carries it, the value text, colour tier). Detailed
/// tier: label ("24h", or the true younger age while
/// history builds) + places; compact (narrow cell): no
/// label, icon + places only. Flat reads "--", no
/// baseline reads "—" so unknown never poses as no-move.
pub fn rank_bubble(
    delta: Option<i32>,
    compact: bool,
    window_label: &str,
) -> (Option<bool>, Option<String>, String, PillTier) {
    let label = if compact {
        None
    } else {
        Some(window_label.to_string())
    };
    match delta {
        Some(d) if d > 0 => (
            Some(true),
            label,
            format!("{d}"),
            if d >= RANK_MOVE_EMPHASIS { PillTier::Up } else { PillTier::Muted },
        ),
        Some(d) if d < 0 => (
            Some(false),
            label,
            format!("{}", -d),
            if d <= -RANK_MOVE_EMPHASIS { PillTier::Down } else { PillTier::Muted },
        ),
        Some(_) => (None, label, "--".to_string(), PillTier::Muted),
        None => (None, label, "\u{2014}".to_string(), PillTier::Muted),
    }
}

/// Bubble tier from measured widths (2.10.40): the
/// detailed bubble (icon + "24h" + value) is used while
/// the cell is wide enough for it to sit on the top frame
/// without crowding the header row beneath; narrow cells
/// (or a very wide value) fall back to the compact
/// icon + value form. Widths are real font measurements
/// from the caller -- the bubble is never truncated.
pub fn wall_bubble_compact(cell_w: f32, detailed_w: f32) -> bool {
    cell_w < 170.0 || detailed_w > cell_w - 24.0
}

/// Corner-bubble geometry (2.10.35, restored 2.10.40 for
/// the single rank bubble): height 16 with the centre ON
/// the cell's top border line, so exactly half (8) floats
/// above the cell -- the Wall grid gap is 8, so the
/// bubble fills the gap and touches but never covers the
/// cell above or its data; radius 8 is both the app frame
/// radius and half the bubble height (full pill). The
/// right edge overhangs the cell's right frame by 4 (half
/// the 8 gap), so it never reaches the neighbouring cell;
/// the bottom half ends 8 below the top frame, clear of
/// the header-row glyphs. `width` is the measured bubble
/// width; returns (x, y, w, h).
pub const CORNER_BUBBLE_H: f32 = 16.0;
pub const CORNER_BUBBLE_RIGHT_OVERHANG: f32 = 4.0;
pub fn corner_bubble_rect(
    cell_x: f32,
    cell_y: f32,
    cell_w: f32,
    width: f32,
) -> (f32, f32, f32, f32) {
    (
        cell_x + cell_w + CORNER_BUBBLE_RIGHT_OVERHANG - width,
        cell_y - CORNER_BUBBLE_H / 2.0,
        width,
        CORNER_BUBBLE_H,
    )
}

/// Wall paging (2.10.40, Yip: "wall 的頁面可以以24格
/// 繼續瀏覽"): the Wall keeps its fixed 24-cell grid but
/// pages through the WHOLE ranked pool (24h-volume order,
/// same trunk as List, zero extra fetch) -- page 1 is
/// #1-24, page 2 #25-48, and so on to the tail. Cell rank
/// labels keep their true combined rank (never renumbered
/// per page). Paging clamps at both ends (first page
/// cannot go up, last page cannot go down -- no wrap, the
/// app-wide wheel rule); a pool shrink (scope filter /
/// watchlist switch) clamps the page into range instead
/// of landing on an empty page, and a ragged tail page
/// simply shows fewer cells (no fake filler cells).
pub const WALL_PAGE_CELLS: usize = 24;

pub fn wall_page_count(total: usize) -> usize {
    if total == 0 {
        return 1;
    }
    (total + WALL_PAGE_CELLS - 1) / WALL_PAGE_CELLS
}

/// Clamp `page` into the valid range for a pool of
/// `total` (scope-filter shrink lands on the last page,
/// never past it).
pub fn wall_page_clamp(page: usize, total: usize) -> usize {
    page.min(wall_page_count(total) - 1)
}

/// Step one page in `dir` (+1 next / -1 prev), clamped at
/// both ends.
pub fn wall_page_step(page: usize, total: usize, dir: i32) -> usize {
    let pages = wall_page_count(total) as i32;
    (wall_page_clamp(page, total) as i32 + dir).clamp(0, pages - 1) as usize
}

/// Pool indices shown on `page` (clamped first, so a
/// stale page after a shrink shows the tail, not nothing).
pub fn wall_page_range(page: usize, total: usize) -> std::ops::Range<usize> {
    if total == 0 {
        return 0..0;
    }
    let start = wall_page_clamp(page, total) * WALL_PAGE_CELLS;
    start..(start + WALL_PAGE_CELLS).min(total)
}

/// Page rank-range label from the first/last visible
/// cells' true combined ranks, e.g. "#25–48" on page 2 of
/// the combined ranking. Scope-filtered pools keep their
/// combined ranks, so the range can span wider than 24
/// numbers -- it prints the real first and last, never a
/// renumbered span. Unranked ends (0) read as the dash.
pub fn wall_page_range_label(first_rank: usize, last_rank: usize) -> String {
    if first_rank == 0 || last_rank == 0 {
        return "\u{2014}".to_string();
    }
    if first_rank == last_rank {
        format!("#{first_rank}")
    } else {
        format!("#{first_rank}\u{2013}{last_rank}")
    }
}

/// Top-48 picker search: case-insensitive substring on the full
/// coin id (so "ant" and "xyz:" both match xyz:ANT). Empty = all.
pub fn ticker_matches(item: &TickerItem, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.is_empty() || item.market.coin.to_lowercase().contains(&q)
}

pub fn tf_millis(tf: &str) -> i64 {
    match tf {
        "1m" => 60_000,
        "3m" => 180_000,
        "5m" => 300_000,
        "15m" => 900_000,
        "30m" => 1_800_000,
        "1h" => 3_600_000,
        "4h" => 14_400_000,
        "1d" => 86_400_000,
        _ => 900_000,
    }
}



#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    #[test]
    fn full_rank_wheel_loops() {
        // Full ranking (~393), not Top 48: #48 -> #49, tail wraps.
        assert_eq!(full_rank_loop_idx(47, 1, 393), 48);
        assert_eq!(full_rank_loop_idx(392, 1, 393), 0);
        assert_eq!(full_rank_loop_idx(0, -1, 393), 392);
        assert_eq!(full_rank_loop_idx(5, 1, 393), 6);
        assert_eq!(full_rank_loop_idx(2, 1, 3), 0);
        assert_eq!(full_rank_loop_idx(0, 1, 0), 0);
    }

    #[test]
    fn tf_cycles_and_wraps() {
        assert_eq!(cycle_tf("15m", 1), "30m");
        assert_eq!(cycle_tf("15m", -1), "5m");
        assert_eq!(cycle_tf("1d", 1), "1d"); // clamps at 1d, no wrap (2.9.13)
        assert_eq!(cycle_tf("1m", -1), "1m"); // clamps at 1m, no wrap
        assert_eq!(cycle_tf("junk", 1), "30m"); // unknown -> 15m index + 1
    }

    #[test]
    fn grid_mode_cycle_and_pages() {
        // Enter cycles 24 -> 1 -> 2x2 -> 2x4 -> 24
        let mut m = GridMode::Wall24;
        let seq: Vec<usize> = (0..5)
            .map(|_| {
                let c = m.cells();
                m = m.next();
                c
            })
            .collect();
        assert_eq!(seq, vec![24, 1, 4, 8, 24]);
        assert_eq!(GridMode::Grid2x4.cols_rows(), (4, 2));
        // paging over Top 24: non-overlapping, wraps
        assert_eq!(GridMode::Single1.page_count(24), 24);
        assert_eq!(GridMode::Grid2x2.page_count(24), 6);
        assert_eq!(GridMode::Grid2x4.page_count(24), 3);
        assert_eq!(GridMode::Wall24.page_count(24), 1);
        assert_eq!(GridMode::Grid2x2.page_range(0, 24), 0..4);
        assert_eq!(GridMode::Grid2x2.page_range(5, 24), 20..24);
        assert_eq!(GridMode::Grid2x2.page_range(6, 24), 0..4); // wraps
        assert_eq!(GridMode::Grid2x4.page_range(0, 24), 0..8);
        assert_eq!(GridMode::Grid2x4.page_range(1, 24), 8..16);
        assert_eq!(GridMode::Grid2x4.page_range(2, 24), 16..24);
        assert_eq!(GridMode::Grid2x4.page_range(3, 24), 0..8); // wraps after 3 pages
        assert_eq!(GridMode::Single1.page_range(23, 24), 23..24);
        assert_eq!(GridMode::Single1.page_range(24, 24), 0..1);
        // partial pool
        assert_eq!(GridMode::Grid2x2.page_range(1, 6), 4..6);
        assert_eq!(GridMode::from_key(GridMode::Grid2x4.key()), GridMode::Grid2x4);
        assert_eq!(GridMode::from_key("2x6"), GridMode::Grid2x4); // old DB migration
        assert_eq!(GridMode::from_key("junk"), GridMode::Wall24);
    }

    #[test]
    fn ticker_merge_dedupes_and_ranks() {
        let mk = |coin: &str, vol: f64| Market {
            coin: coin.into(),
            price: 100.0,
            prev_day_px: 90.0,
            day_volume: vol,
            funding: 0.0,
            open_interest: 0.0,
            day_high: 0.0,
            day_low: 0.0,
        };
        let crypto = vec![mk("BTC", 300.0), mk("ETH", 200.0), mk("ZERO", 0.0)];
        let xyz = vec![mk("xyz:ANT", 250.0), mk("BTC", 999.0)]; // dup coin
        let tape = merge_ticker(crypto, xyz, 48);
        let coins: Vec<&str> = tape.iter().map(|t| t.market.coin.as_str()).collect();
        assert_eq!(coins, vec!["BTC", "xyz:ANT", "ETH"]); // ranked, dup+zero gone
        assert_eq!(tape[1].source, Scope::Xyz);
        assert_eq!(tape[0].source, Scope::Crypto);
    }

    #[test]
    fn ticker_top48_limit_and_search() {
        let mk = |coin: String, vol: f64| Market {
            coin,
            price: 100.0,
            prev_day_px: 90.0,
            day_volume: vol,
            funding: 0.0,
            open_interest: 0.0,
            day_high: 0.0,
            day_low: 0.0,
        };
        // 60 crypto + 10 xyz, volumes descending with i
        let crypto: Vec<Market> = (0..60)
            .map(|i| mk(format!("C{i:02}"), 1000.0 - i as f64))
            .collect();
        let xyz: Vec<Market> = (0..10)
            .map(|i| mk(format!("xyz:X{i}"), 995.0 - i as f64))
            .collect();
        let tape = merge_ticker(crypto, xyz, 48);
        assert_eq!(tape.len(), 48); // capped at 48, more than wall 24
        assert_eq!(tape[0].market.coin, "C00");
        // strictly volume-descending, no duplicate coins
        for w in tape.windows(2) {
            assert!(w[0].market.day_volume >= w[1].market.day_volume);
            assert_ne!(w[0].market.coin, w[1].market.coin);
        }
        // search filter
        let ant = TickerItem { market: mk("xyz:ANT".into(), 1.0), source: Scope::Xyz, rank: 1 };
        assert!(ticker_matches(&ant, ""));
        assert!(ticker_matches(&ant, "ant"));
        assert!(ticker_matches(&ant, "XYZ:"));
        assert!(!ticker_matches(&ant, "btc"));
    }

    #[test]
    fn top48_lists_per_market() {
        let mk = |coin: String, vol: f64| Market {
            coin,
            price: 100.0,
            prev_day_px: 90.0,
            day_volume: vol,
            funding: 0.0,
            open_interest: 0.0,
            day_high: 0.0,
            day_low: 0.0,
        };
        let crypto: Vec<Market> = (0..60)
            .map(|i| mk(format!("C{i:02}"), 2000.0 - i as f64))
            .collect();
        let xyz: Vec<Market> = (0..60)
            .map(|i| mk(format!("xyz:X{i:02}"), 1995.0 - i as f64))
            .collect();
        let lists = top48_lists(crypto, xyz);
        // each of the 3 markets has its own full Top 48
        for list in &lists {
            assert_eq!(list.len(), 48);
            for w in list.windows(2) {
                assert!(w[0].market.day_volume >= w[1].market.day_volume);
            }
        }
        // HL mixes both dexes; Crypto/xyz lists stay pure
        assert!(lists[Scope::Hl.index()].iter().any(|t| t.source == Scope::Xyz));
        assert!(lists[Scope::Hl.index()].iter().any(|t| t.source == Scope::Crypto));
        assert!(lists[Scope::Crypto.index()]
            .iter()
            .all(|t| t.source == Scope::Crypto && !t.market.is_xyz()));
        assert!(lists[Scope::Xyz.index()]
            .iter()
            .all(|t| t.source == Scope::Xyz && t.market.is_xyz()));
        assert_eq!(lists[Scope::Crypto.index()][0].market.coin, "C00");
        assert_eq!(lists[Scope::Xyz.index()][0].market.coin, "xyz:X00");
        // scope index follows 1/2/3 hotkey order
        assert_eq!(Scope::Hl.index(), 0);
        assert_eq!(Scope::Crypto.index(), 1);
        assert_eq!(Scope::Xyz.index(), 2);
    }

    #[test]
    fn nav_order_wall_top48_kline_settings() {
        assert_eq!(NAV_ORDER, ["wall", "list", "single", "settings"]);
    }

    #[test]
    fn auto_grid_capacity_and_hysteresis() {
        // big -> 24, medium -> 8, smaller -> 4, smallest -> 1
        assert_eq!(grid_capacity(GridMode::Single1, 1300.0, 750.0), GridMode::Wall24);
        assert_eq!(grid_capacity(GridMode::Wall24, 900.0, 500.0), GridMode::Grid2x4);
        assert_eq!(grid_capacity(GridMode::Grid2x4, 650.0, 420.0), GridMode::Grid2x2);
        assert_eq!(grid_capacity(GridMode::Grid2x2, 420.0, 380.0), GridMode::Single1);
        // hysteresis: just below 24 breakpoint stays 24, clearly
        // below downgrades; just above does not upgrade yet
        assert_eq!(grid_capacity(GridMode::Wall24, 1060.0, 600.0), GridMode::Wall24);
        assert_eq!(grid_capacity(GridMode::Wall24, 1020.0, 600.0), GridMode::Grid2x4);
        assert_eq!(grid_capacity(GridMode::Grid2x4, 1100.0, 600.0), GridMode::Grid2x4);
        assert_eq!(grid_capacity(GridMode::Grid2x4, 1130.0, 600.0), GridMode::Wall24);
        // height matters too
        assert_eq!(grid_capacity(GridMode::Wall24, 1300.0, 420.0), GridMode::Grid2x4);
        // manual preference sticks while it fits, auto-downgrades
        // when the window shrinks, restores when enlarged
        assert_eq!(effective_grid(GridMode::Single1, GridMode::Wall24), GridMode::Single1);
        assert_eq!(effective_grid(GridMode::Wall24, GridMode::Grid2x2), GridMode::Grid2x2);
        assert_eq!(effective_grid(GridMode::Grid2x4, GridMode::Grid2x4), GridMode::Grid2x4);
        assert_eq!(effective_grid(GridMode::Grid2x4, GridMode::Wall24), GridMode::Grid2x4);
    }

    fn mkt(coin: &str, price: f64, prev: f64, vol: f64) -> Market {
        Market {
            coin: coin.into(),
            price,
            prev_day_px: prev,
            day_volume: vol,
            funding: 0.0,
            open_interest: 0.0,
            day_high: 0.0,
            day_low: 0.0,
        }
    }

    #[test]
    fn search_covers_full_market_cross_dex() {
        // 60 crypto + 5 xyz: search must find coins ranked past 48
        // and across both dexes, xyz keeping its prefix.
        let mut crypto: Vec<Market> = (0..60)
            .map(|i| mkt(&format!("COIN{i}"), 1.0, 1.0, 1000.0 - i as f64))
            .collect();
        crypto.push(mkt("PEPE", 0.001, 0.0009, 5.0)); // tiny volume, rank > 48
        crypto.push(mkt("ZERO", 0.0, 0.0, 0.0)); // illiquid, still findable
        let xyz = vec![mkt("xyz:PEPE", 2.0, 1.0, 50.0), mkt("xyz:NVDA", 100.0, 99.0, 900.0)];
        let all = all_markets(crypto, xyz);
        assert_eq!(all.len(), 64);
        let (hits, total) = search_markets(&all, "pepe", 50);
        assert_eq!(total, 2);
        // exact-name tier, volume order inside: xyz:PEPE (50) before PEPE (5)
        assert_eq!(hits[0].market.coin, "xyz:PEPE");
        assert_eq!(hits[0].source, Scope::Xyz);
        assert_eq!(hits[1].market.coin, "PEPE");
        assert!(hits[1].rank > 48, "rank past 48 kept: {}", hits[1].rank);
        // illiquid zero-volume coin still searchable
        let (hits, _) = search_markets(&all, "zero", 50);
        assert_eq!(hits.len(), 1);
        // prefix beats substring; cap + total reported
        let (hits, total) = search_markets(&all, "coin", 10);
        assert_eq!(total, 60);
        assert_eq!(hits.len(), 10);
        assert_eq!(hits[0].market.coin, "COIN0"); // biggest volume first
        // empty query = no search (UI shows Top-48 instead)
        assert_eq!(search_markets(&all, "  ", 50).1, 0);
    }

    #[test]
    fn sort_modes_order_rows() {
        let mut items = vec![
            TickerItem { market: mkt("AAA", 10.0, 5.0, 100.0), source: Scope::Crypto, rank: 2 },
            TickerItem { market: mkt("BBB", 1.0, 2.0, 300.0), source: Scope::Crypto, rank: 1 },
            TickerItem { market: mkt("CCC", 50.0, 50.0, 200.0), source: Scope::Crypto, rank: 3 },
        ];
        let names = |v: &[TickerItem]| v.iter().map(|i| i.market.coin.clone()).collect::<Vec<_>>();
        sort_items(&mut items, SortMode::Volume);
        assert_eq!(names(&items), ["BBB", "CCC", "AAA"]);
        sort_items(&mut items, SortMode::ChangeDesc); // AAA +100%, CCC 0%, BBB -50%
        assert_eq!(names(&items), ["AAA", "CCC", "BBB"]);
        sort_items(&mut items, SortMode::ChangeAsc);
        assert_eq!(names(&items), ["BBB", "CCC", "AAA"]);
        sort_items(&mut items, SortMode::Price);
        assert_eq!(names(&items), ["CCC", "AAA", "BBB"]);
        sort_items(&mut items, SortMode::Name);
        assert_eq!(names(&items), ["AAA", "BBB", "CCC"]);
        // 2.9.10: every column toggles asc/desc
        sort_items(&mut items, SortMode::VolumeAsc);
        assert_eq!(names(&items), ["AAA", "CCC", "BBB"]);
        sort_items(&mut items, SortMode::PriceAsc);
        assert_eq!(names(&items), ["BBB", "AAA", "CCC"]);
        sort_items(&mut items, SortMode::NameDesc);
        assert_eq!(names(&items), ["CCC", "BBB", "AAA"]);
        items[0].market.funding = 0.0003; // CCC
        items[1].market.funding = -0.0001; // BBB
        items[2].market.funding = 0.0001; // AAA
        sort_items(&mut items, SortMode::Funding);
        assert_eq!(names(&items), ["CCC", "AAA", "BBB"]);
        sort_items(&mut items, SortMode::FundingAsc);
        assert_eq!(names(&items), ["BBB", "AAA", "CCC"]);
        for m in SortMode::ALL {
            assert_eq!(m.toggled().toggled(), m);
            assert!(m.same_column(m.toggled()));
            if m != SortMode::Custom {
                assert_ne!(m.is_ascending(), m.toggled().is_ascending());
            }
        }
        assert!(!SortMode::Volume.same_column(SortMode::Price));
        sort_items(&mut items, SortMode::Custom); // untouched
        assert_eq!(names(&items), ["BBB", "AAA", "CCC"]);
        for m in SortMode::ALL {
            assert_eq!(SortMode::from_key(m.key()), m);
        }
        assert_eq!(SortMode::from_key("junk"), SortMode::Volume);
    }

    #[test]
    fn watchlist_toggle_and_reorder() {
        let mut wl: Vec<String> = Vec::new();
        assert!(toggle_watchlist(&mut wl, "BTC"));
        assert!(toggle_watchlist(&mut wl, "xyz:NVDA"));
        assert!(toggle_watchlist(&mut wl, "ETH"));
        assert_eq!(wl, ["BTC", "xyz:NVDA", "ETH"]);
        assert!(!toggle_watchlist(&mut wl, "xyz:NVDA")); // remove
        assert_eq!(wl, ["BTC", "ETH"]);
        move_watchlist(&mut wl, "ETH", -1);
        assert_eq!(wl, ["ETH", "BTC"]);
        move_watchlist(&mut wl, "ETH", -1); // clamped at top
        assert_eq!(wl, ["ETH", "BTC"]);
        move_watchlist(&mut wl, "BTC", 1); // clamped at bottom
        assert_eq!(wl, ["ETH", "BTC"]);
        move_watchlist(&mut wl, "NOPE", 1); // unknown = no-op
        assert_eq!(wl, ["ETH", "BTC"]);
    }

    #[test]
    fn funding_countdown_and_sort() {
        assert_eq!(secs_to_next_funding(0), 3600);
        assert_eq!(secs_to_next_funding(3_600_000), 3600);
        assert_eq!(secs_to_next_funding(3_600_000 - 61_000), 61);
        let mut items = vec![
            TickerItem { market: mkt("AAA", 1.0, 1.0, 1.0), source: Scope::Crypto, rank: 1 },
            TickerItem { market: mkt("BBB", 1.0, 1.0, 1.0), source: Scope::Crypto, rank: 2 },
        ];
        items[0].market.funding = -0.0002;
        items[1].market.funding = 0.0005;
        sort_items(&mut items, SortMode::Funding);
        assert_eq!(items[0].market.coin, "BBB");
        assert_eq!(SortMode::from_key("funding"), SortMode::Funding);
    }

    #[test]
    fn price_alert_crossing_and_roundtrip() {
        let up = PriceAlert { coin: "BTC".into(), target: 100.0, above: true };
        assert!(!up.triggered(90.0, 99.0));
        assert!(up.triggered(99.0, 100.0));
        assert!(!up.triggered(101.0, 102.0)); // already past, no re-fire
        assert!(up.triggered(0.0, 101.0)); // first sight past target
        let down = PriceAlert { coin: "xyz:NVDA".into(), target: 50.0, above: false };
        assert!(down.triggered(51.0, 50.0));
        assert!(!down.triggered(49.0, 48.0));
        assert_eq!(PriceAlert::from_line(&up.to_line()), Some(up));
        assert_eq!(PriceAlert::from_line(&down.to_line()), Some(down));
        assert_eq!(PriceAlert::from_line("junk"), None);
    }

    #[test]
    fn history_fresh_window_and_eta() {
        // 1m off-screen collection refreshes on a 30m
        // cycle (2.10.46, 16/s maths); 3m floors at 10 min;
        // larger TFs keep 2 bars.
        assert_eq!(history_fresh_window_ms("1m"), 1_800_000);
        assert_eq!(history_fresh_window_ms("3m"), 600_000);
        assert_eq!(history_fresh_window_ms("15m"), 1_800_000);
        assert_eq!(history_fresh_window_ms("1d"), 172_800_000);
        // Cold backfill ~102,180 weight at the 2.10.45
        // net refill 14/s (16/s guarantee minus meta
        // share) = ~122 min; cold 1m-first collection is
        // ~9,338 weight = ~11 min, 5m behind it ~8,253.
        assert_eq!(prefetch_eta_secs(102_180.0, 20), 7299);
        assert_eq!(prefetch_eta_secs(8_253.0, 20), 590);
        assert_eq!(prefetch_eta_secs(0.0, 20), 0);
        assert_eq!(CANDLE_BUDGET_DEFICIT_FLOOR, -168.0);
    }

    #[test]
    fn prefetch_frac_never_100_while_queued() {
        assert_eq!(prefetch_frac(0, 0, 0), 0.0);
        assert_eq!(prefetch_frac(50, 100, 50), 0.5);
        // wall done but 143 still queued: not 100%
        assert!(prefetch_frac(100, 100, 143) < 1.0);
        assert_eq!(prefetch_frac(100, 100, 0), 1.0);
    }

    #[test]
    fn rank_move_top48_states() {
        // Delta sign: climbed = positive, dropped = negative.
        assert_eq!(rank_delta(12, 7), 5);
        assert_eq!(rank_delta(7, 12), -5);
        assert_eq!(rank_delta(9, 9), 0);
        // Inside the Top 48: moved / flat / no baseline.
        assert_eq!(rank_move(7, Some(rank_delta(12, 7))), RankMove::Moved(5));
        assert_eq!(rank_move(12, Some(rank_delta(7, 12))), RankMove::Moved(-5));
        assert_eq!(rank_move(9, Some(0)), RankMove::Flat);
        assert_eq!(rank_move(9, None), RankMove::NoBaseline);
        // Boundary in: #48 with no ~1m-ago Top-48 baseline
        // (just climbed in) shows the no-baseline dash, and
        // #48 with a baseline shows its move.
        assert_eq!(rank_move(48, None), RankMove::NoBaseline);
        assert_eq!(rank_move(48, Some(2)), RankMove::Moved(2));
        assert_eq!(rank_move(1, Some(0)), RankMove::Flat);
        // Boundary out: below the Top 48 nothing renders,
        // even if a stale delta is still in the signal map
        // (dropped out since the baseline); unranked too.
        assert_eq!(rank_move(49, Some(-5)), RankMove::OutsideTop48);
        assert_eq!(rank_move(49, None), RankMove::OutsideTop48);
        assert_eq!(rank_move(393, Some(40)), RankMove::OutsideTop48);
        assert_eq!(rank_move(0, Some(3)), RankMove::OutsideTop48);
        // Emphasis tier: |delta| >= 3 full colour, else muted.
        assert!(rank_move_emphasised(3));
        assert!(rank_move_emphasised(-7));
        assert!(!rank_move_emphasised(2));
        assert!(!rank_move_emphasised(-1));
        assert!(!rank_move_emphasised(0));
    }

    #[test]
    fn rank_label_full_market_and_unranked() {
        // Whole market shows its position, not just Top 48.
        assert_eq!(rank_label(1), "#1");
        assert_eq!(rank_label(48), "#48");
        assert_eq!(rank_label(49), "#49");
        assert_eq!(rank_label(393), "#393");
        // Unranked placeholder: honest dash, no fake number.
        assert_eq!(rank_label(0), "\u{2014}");
    }

    #[test]
    fn wall_rank_bubble_gate_trigger_and_label() {
        // Gate: hover / selected / triggered, any one shows
        // it; none keeps the Wall clean.
        assert!(wall_badge_visible(true, false, false, None));
        assert!(wall_badge_visible(false, true, false, Some(0)));
        assert!(wall_badge_visible(false, false, true, Some(2)));
        assert!(!wall_badge_visible(false, false, false, None));
        // 2.10.50: a real 24h move shows at rest; flat
        // and unknown do not camp on the Wall.
        assert!(wall_badge_visible(false, false, false, Some(3)));
        assert!(wall_badge_visible(false, false, false, Some(-3)));
        assert!(!wall_badge_visible(false, false, false, Some(0)));
        // Selected only while the selection frame is up.
        assert!(wall_badge_selected(true, 1.0));
        assert!(!wall_badge_selected(true, 0.0));
        assert!(!wall_badge_selected(false, 1.0));
        // Trigger: a rank change starts the 15 minutes, a
        // re-change restarts it, flat / no-baseline never do.
        let mut map = std::collections::HashMap::new();
        assert!(!rank_trigger_record(&mut map, "BTC", None, 1, 1_000));
        assert!(!rank_trigger_record(&mut map, "BTC", Some(1), 1, 2_000));
        assert!(map.is_empty());
        assert!(rank_trigger_record(&mut map, "ETH", Some(5), 3, 10_000));
        assert!(rank_trigger_active(map.get("ETH").copied(), 10_000));
        assert!(rank_trigger_active(
            map.get("ETH").copied(),
            10_000 + RANK_TRIGGER_MS - 1
        ));
        assert!(!rank_trigger_active(
            map.get("ETH").copied(),
            10_000 + RANK_TRIGGER_MS
        ));
        // Re-change inside the window restarts the clock.
        assert!(rank_trigger_record(&mut map, "ETH", Some(3), 4, 500_000));
        assert!(rank_trigger_active(
            map.get("ETH").copied(),
            500_000 + RANK_TRIGGER_MS - 1
        ));
        // Persist roundtrip: unexpired survives, expired and
        // corrupt / stale-DB values drop without crashing.
        let text = rank_trigger_serialize(&map, 500_000);
        let back = rank_trigger_parse(&text, 500_000);
        assert_eq!(back.get("ETH"), Some(&500_000));
        assert!(rank_trigger_parse(&text, 500_000 + RANK_TRIGGER_MS).is_empty());
        assert!(rank_trigger_parse("garbage\n\t\nBTC\tnotanumber\n", 500_000).is_empty());
        assert!(rank_trigger_parse("", 500_000).is_empty());
        // Far-future stamp (clock skew beyond allowance) drops.
        let future = format!("v1\nBTC\t{}\n", 500_000 + 3_600_000);
        assert!(rank_trigger_parse(&future, 500_000).is_empty());
        // Detailed label: podium direction + "24h" + places;
        // emphasis at |delta| >= 3, muted below.
        assert_eq!(
            rank_bubble(Some(3), false, "24h"),
            (Some(true), Some("24h".into()), "3".into(), PillTier::Up)
        );
        assert_eq!(
            rank_bubble(Some(-5), false, "24h"),
            (Some(false), Some("24h".into()), "5".into(), PillTier::Down)
        );
        assert_eq!(rank_bubble(Some(2), false, "24h").3, PillTier::Muted);
        assert_eq!(rank_bubble(Some(-1), false, "24h").3, PillTier::Muted);
        // Flat "--" and no-baseline "—" draw no triangle.
        assert_eq!(
            rank_bubble(Some(0), false, "24h"),
            (None, Some("24h".into()), "--".into(), PillTier::Muted)
        );
        assert_eq!(
            rank_bubble(None, false, "24h"),
            (None, Some("24h".into()), "\u{2014}".into(), PillTier::Muted)
        );
        // Compact tier drops the "24h" label only.
        assert_eq!(
            rank_bubble(Some(3), true, "24h"),
            (Some(true), None, "3".into(), PillTier::Up)
        );
        assert_eq!(rank_bubble(None, true, "24h").2, "\u{2014}");
        // Tier choice from measured widths: wide cell keeps
        // the detailed bubble, narrow cell goes compact.
        assert!(!wall_bubble_compact(220.0, 64.0));
        assert!(wall_bubble_compact(150.0, 64.0));
        assert!(wall_bubble_compact(180.0, 170.0));
        // Geometry: centre on the top frame, half above,
        // right edge overhangs by 4 into the grid gap.
        let (x, y, w, h) = corner_bubble_rect(100.0, 200.0, 220.0, 64.0);
        assert_eq!((x, y, w, h), (260.0, 192.0, 64.0, 16.0));
        // Triggered bubbles need real content (2.10.43):
        // an active trigger with flat / unknown delta
        // stays down; hover still shows flat honestly.
        assert!(wall_badge_triggered(true, Some(2)));
        assert!(wall_badge_triggered(true, Some(-1)));
        assert!(!wall_badge_triggered(true, Some(0)));
        assert!(!wall_badge_triggered(true, None));
        assert!(!wall_badge_triggered(false, Some(2)));
        // Younger-window label rides the bubble as-is.
        assert_eq!(rank_bubble(Some(4), false, "6h").1, Some("6h".into()));
    }

    #[test]
    fn rank_baseline_pick_and_label() {
        let now = 100 * 3_600_000i64;
        // No snapshot old enough yet: no baseline.
        assert_eq!(rank_baseline_pick(&[], now), None);
        assert_eq!(rank_baseline_pick(&[now - 60_000], now), None);
        assert_eq!(
            rank_baseline_pick(&[now - RANK_BASELINE_MIN_AGE_MS + 1], now),
            None
        );
        // Young history: oldest eligible wins, window grows.
        let young = [now - 3_600_000, now - 1_800_000, now - 60_000];
        assert_eq!(rank_baseline_pick(&young, now), Some(now - 3_600_000));
        // A day of history: closest to 24h ago, not oldest.
        let day = [
            now - 26 * 3_600_000,
            now - 24 * 3_600_000 - 120_000,
            now - 23 * 3_600_000,
            now - 3_600_000,
        ];
        assert_eq!(
            rank_baseline_pick(&day, now),
            Some(now - 24 * 3_600_000 - 120_000)
        );
        // Gap across the target: nearest side wins.
        let gap = [now - 25 * 3_600_000, now - 20 * 3_600_000];
        assert_eq!(rank_baseline_pick(&gap, now), Some(now - 25 * 3_600_000));
        // Labels say the true age.
        assert_eq!(rank_baseline_label(10 * 60_000), "10m");
        assert_eq!(rank_baseline_label(89 * 60_000), "89m");
        assert_eq!(rank_baseline_label(90 * 60_000), "2h");
        assert_eq!(rank_baseline_label(6 * 3_600_000), "6h");
        assert_eq!(rank_baseline_label(24 * 3_600_000), "24h");
        assert_eq!(rank_baseline_label(25 * 3_600_000), "25h");
    }

    /// 2.10.50 synthetic rank-history fixture: ranks
    /// are rolling-24h-volume combined ranks; the
    /// bubble delta is now vs the snapshot closest to
    /// 24h ago (up green / down red / flat --), and a
    /// young history labels its true window.
    #[test]
    fn rank_delta_24h_fixture_up_down_flat_and_young_label() {
        use std::collections::HashMap;
        let hour = 3_600_000i64;
        let now = 200 * hour;
        // Snapshots every 5m for 26h; only the baseline
        // pick + the two endpoint maps matter here.
        let times: Vec<i64> = (0..=26 * 12).map(|i| now - 26 * hour + i * 300_000).collect();
        let base_ts = rank_baseline_pick(&times, now).unwrap();
        assert_eq!(base_ts, now - 24 * hour, "closest to 24h ago");
        assert_eq!(rank_baseline_label(now - base_ts), "24h");
        let baseline: HashMap<String, usize> = [
            ("BTC".into(), 1), ("ETH".into(), 2), ("SOL".into(), 5),
            ("DOGE".into(), 9), ("NEW".into(), 50),
        ].into_iter().collect();
        let current: HashMap<String, usize> = [
            ("BTC".into(), 1),   // flat
            ("ETH".into(), 4),   // fell 2
            ("SOL".into(), 2),   // climbed 3
            ("DOGE".into(), 9),  // flat
            ("FRESH".into(), 7), // no baseline -> unknown
        ].into_iter().collect();
        let deltas = rank_deltas_vs_baseline(&current, &baseline);
        assert_eq!(deltas["BTC"], 0);
        assert_eq!(deltas["ETH"], -2);
        assert_eq!(deltas["SOL"], 3);
        assert_eq!(deltas["DOGE"], 0);
        assert!(!deltas.contains_key("FRESH"));
        assert!(!deltas.contains_key("NEW"));
        // Bubble rendering of the same numbers.
        assert_eq!(rank_bubble(Some(deltas["SOL"]), false, "24h").0, Some(true));
        assert_eq!(rank_bubble(Some(deltas["ETH"]), false, "24h").0, Some(false));
        assert_eq!(rank_bubble(Some(deltas["BTC"]), false, "24h").2, "--");
        // Young history (6h): baseline is the oldest
        // eligible snapshot and the label says 6h --
        // never dressed up as 24h.
        let young: Vec<i64> = (0..=72).map(|i| now - 6 * hour + i * 300_000).collect();
        let young_base = rank_baseline_pick(&young, now).unwrap();
        assert_eq!(young_base, now - 6 * hour);
        assert_eq!(rank_baseline_label(now - young_base), "6h");
        // Under 10 minutes of history: no baseline.
        assert_eq!(rank_baseline_pick(&[now - 5 * 60_000, now], now), None);
    }

    #[test]
    fn wall_paging_24_per_page_clamps_and_labels() {
        // 393-coin market: 17 pages, tail page ragged (9).
        assert_eq!(wall_page_count(393), 17);
        assert_eq!(wall_page_count(24), 1);
        assert_eq!(wall_page_count(25), 2);
        assert_eq!(wall_page_count(0), 1);
        assert_eq!(wall_page_range(0, 393), 0..24);
        assert_eq!(wall_page_range(1, 393), 24..48);
        assert_eq!(wall_page_range(16, 393), 384..393);
        // Both ends clamp: first page cannot go up, last
        // page cannot go down (no wrap).
        assert_eq!(wall_page_step(0, 393, -1), 0);
        assert_eq!(wall_page_step(0, 393, 1), 1);
        assert_eq!(wall_page_step(16, 393, 1), 16);
        assert_eq!(wall_page_step(16, 393, -1), 15);
        // Scope-filter shrink: a stale deep page clamps to
        // the new last page instead of an empty page.
        assert_eq!(wall_page_clamp(16, 30), 1);
        assert_eq!(wall_page_range(16, 30), 24..30);
        assert_eq!(wall_page_clamp(5, 0), 0);
        assert_eq!(wall_page_range(5, 0), 0..0);
        // Rank-range label uses true combined ranks.
        assert_eq!(wall_page_range_label(25, 48), "#25\u{2013}48");
        assert_eq!(wall_page_range_label(1, 24), "#1\u{2013}24");
        assert_eq!(wall_page_range_label(2, 180), "#2\u{2013}180");
        assert_eq!(wall_page_range_label(0, 0), "\u{2014}");
        // Arrow keys cross page boundaries over the full
        // pool (caller flips grid_page = cursor / 24).
        assert_eq!(move_wall_cursor(23, 60, 6, 1, 0), 24);
        assert_eq!(move_wall_cursor(24, 60, 6, -1, 0), 23);
        assert_eq!(move_wall_cursor(42, 60, 6, 0, 1), 48);
        assert_eq!(move_wall_cursor(59, 60, 6, 1, 0), 0);
    }

    #[test]
    fn vol_share_of_hl_total_and_formats() {
        // Normal share: coin / combined-universe total.
        assert_eq!(vol_share_pct(184.0, 1000.0), Some(18.4));
        assert_eq!(fmt_vol_share(18.4), "18.4%");
        assert_eq!(fmt_vol_share(vol_share_pct(1.0, 3.0).unwrap()), "33.3%");
        // No total yet (unloaded / all zero): honest None,
        // the cell dashes instead of printing 0.0%.
        assert_eq!(vol_share_pct(100.0, 0.0), None);
        assert_eq!(vol_share_pct(0.0, 0.0), None);
        // Small shares keep resolution: two decimals under
        // 1%, "<0.1%" under that, true zero stays 0.0%.
        assert_eq!(fmt_vol_share(0.42), "0.42%");
        assert_eq!(fmt_vol_share(0.1), "0.10%");
        assert_eq!(fmt_vol_share(0.03), "<0.1%");
        assert_eq!(fmt_vol_share(0.0), "0.0%");
        assert_eq!(vol_share_pct(0.0, 1000.0), Some(0.0));
        // USD amount boundaries follow the existing fmt_usd
        // language (K/M/B, same decimals everywhere).
        assert_eq!(fmt_usd(999.0), "$999");
        assert_eq!(fmt_usd(1_000.0), "$1.0K");
        assert_eq!(fmt_usd(999_499.0), "$999.5K");
        assert_eq!(fmt_usd(1_000_000.0), "$1.0M");
        assert_eq!(fmt_usd(1_230_000_000.0), "$1.23B");
        assert_eq!(fmt_usd(0.0), "$0");
    }

    #[test]
    fn wall_vol_inline_tier_from_measured_widths() {
        // 2.10.41: vol $ + share inline right of the price
        // row 24h %; fullest measured tier that fits wins,
        // decoration sheds before data, None = retry at a
        // smaller row font (never truncate / overlap).
        assert_eq!(wall_vol_tier(120.0, 110.0, 90.0, 80.0), Some(WallVolTier::Full));
        assert_eq!(wall_vol_tier(110.0, 110.0, 90.0, 80.0), Some(WallVolTier::Full));
        assert_eq!(wall_vol_tier(100.0, 110.0, 90.0, 80.0), Some(WallVolTier::Compact));
        assert_eq!(wall_vol_tier(85.0, 110.0, 90.0, 80.0), Some(WallVolTier::Tight));
        assert_eq!(wall_vol_tier(79.9, 110.0, 90.0, 80.0), None);
        assert_eq!(wall_vol_tier(0.0, 110.0, 90.0, 80.0), None);
    }

    #[test]
    fn display_sort_never_renumbers_24h_rank() {
        // 2.10.39: the printed #N is the combined 24h-volume
        // rank assigned once by all_markets; re-sorting the
        // display (change / name / volume-asc) or filtering
        // a scope out of the combined list must leave every
        // coin's rank untouched -- rows jump, numbers do not.
        let mk = |coin: &str, vol: f64, px: f64, prev: f64| Market {
            coin: coin.into(), price: px, prev_day_px: prev,
            day_volume: vol, funding: 0.0, open_interest: 0.0,
            day_high: px, day_low: px,
        };
        let all = all_markets(
            vec![mk("BTC", 300.0, 100.0, 100.0), mk("ETH", 200.0, 50.0, 40.0)],
            vec![mk("xyz:SP500", 250.0, 10.0, 10.0), mk("xyz:NVDA", 10.0, 20.0, 10.0)],
        );
        // Combined ranking interleaves the dexes by volume.
        let ranks: Vec<(&str, usize)> = all.iter()
            .map(|t| (t.market.coin.as_str(), t.rank)).collect();
        assert_eq!(ranks, vec![("BTC", 1), ("xyz:SP500", 2), ("ETH", 3), ("xyz:NVDA", 4)]);
        for mode in [SortMode::ChangeDesc, SortMode::Name,
                     SortMode::VolumeAsc, SortMode::Price] {
            let mut rows = all.clone();
            sort_items(&mut rows, mode);
            for row in &rows {
                let want = all.iter()
                    .find(|t| t.market.coin == row.market.coin).unwrap().rank;
                assert_eq!(row.rank, want, "{mode:?} renumbered {}", row.market.coin);
            }
        }
        // Scope filter (xyz only): combined ranks keep their
        // gaps (#2, #4) instead of renumbering to #1, #2.
        let xyz: Vec<usize> = all.iter()
            .filter(|t| t.source == Scope::Xyz).map(|t| t.rank).collect();
        assert_eq!(xyz, vec![2, 4]);
        // Search hits keep the combined rank too.
        let (hits, _) = search_markets(&all, "nvda", usize::MAX);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rank, 4);
    }

    #[test]
    fn scope_hotkey_digits() {
        // 1 = HL, 2 = Crypto, 3 = xyz (buttons show the same digits).
        assert_eq!(Scope::from_hotkey_digit(1), Some(Scope::Hl));
        assert_eq!(Scope::from_hotkey_digit(2), Some(Scope::Crypto));
        assert_eq!(Scope::from_hotkey_digit(3), Some(Scope::Xyz));
        assert_eq!(Scope::from_hotkey_digit(0), None);
        assert_eq!(Scope::from_hotkey_digit(4), None);
        for scope in Scope::ALL {
            assert_eq!(Scope::from_hotkey_digit(scope.hotkey_digit()), Some(scope));
        }
    }

    #[test]
    fn market_selector_counts_and_index() {
        let all = vec![
            TickerItem { market: Market { coin: "BTC".into(), price: 1.0, prev_day_px: 1.0, day_volume: 3.0, funding: 0.0, open_interest: 0.0, day_high: 0.0, day_low: 0.0 }, source: Scope::Crypto, rank: 1 },
            TickerItem { market: Market { coin: "xyz:SP500".into(), price: 1.0, prev_day_px: 1.0, day_volume: 2.0, funding: 0.0, open_interest: 0.0, day_high: 0.0, day_low: 0.0 }, source: Scope::Xyz, rank: 2 },
            TickerItem { market: Market { coin: "ETH".into(), price: 1.0, prev_day_px: 1.0, day_volume: 1.0, funding: 0.0, open_interest: 0.0, day_high: 0.0, day_low: 0.0 }, source: Scope::Crypto, rank: 3 },
        ];
        assert_eq!(market_selector_counts(&all, 5), [3, 2, 1, 5]);
        assert_eq!(market_selector_counts(&[], 0), [0, 0, 0, 0]);
        // Open picker wins over the page behind it.
        assert_eq!(market_selector_index(Some((Scope::Crypto, false)), 0), 1);
        assert_eq!(market_selector_index(Some((Scope::Xyz, false)), 1), 2);
        assert_eq!(market_selector_index(Some((Scope::Hl, true)), 1), 3);
        assert_eq!(market_selector_index(None, 2), 2);
        assert_eq!(market_selector_index(None, 9), 3);
    }

}
