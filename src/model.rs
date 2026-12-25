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
/// wrapping at both ends. Wall cells stay Top 24; a focus coin
/// beyond 24 is pinned after the wall pool. Rank label is the
/// position in the full filtered ranking + 1.
pub fn full_rank_loop_idx(current: usize, steps: i32, market_len: usize) -> usize {
    let n = market_len as i32;
    if n <= 0 { return 0; }
    (current as i32 + steps).rem_euclid(n) as usize
}

/// Wall grid modes, cycled with G / the grid button (2.9.2):
/// 24 cells (6x4 full wall) -> 1 -> 2x2 (4) -> 2 rows x 4 cols (8) -> 24.
/// Modes smaller than 24 page through the Top-24 pool every 10 seconds.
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
        None if dir >= 0 => 0,
        None => len - 1,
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

/// Main-window minimum size (2.8.1): below this the sidebar +
/// header + wall/list columns overlap, so the window simply
/// refuses to shrink further. Dock mode is exempt (660x462).
pub const MIN_WINDOW_W: f32 = 980.0;
pub const MIN_WINDOW_H: f32 = 640.0;

/// Clamp a restored window rect into a sane visible range:
/// size MIN_WINDOW_W..=7680 x MIN_WINDOW_H..=4320, position not
/// off-screen left/top beyond a grabbable margin.
/// DB prefetch progress fraction (2.9.4): real done/total, and
/// while anything is still queued it can never read 100% —
/// the old bar showed 100% with 143 items queued because it
/// only measured the visible wall.
pub fn prefetch_frac(done: usize, total: usize, pending: usize) -> f32 {
    if total == 0 {
        return 0.0;
    }
    let frac = (done as f32 / total as f32).clamp(0.0, 1.0);
    if pending > 0 { frac.min(0.99) } else { frac }
}

/// Mini window placement (2.9.23): bottom-left of the CURRENT
/// monitor work area (taskbar excluded), 12pt margin — the same
/// corner as the sidebar Mini/Max toggle, so the toggle reads as
/// one component. `work` is (left, top, right, bottom) in egui
/// points. Supersedes the 2.9.14 primary-monitor top-right rule:
/// mini/max now stay on whichever monitor they were pressed on.
pub fn mini_bottom_left_pos(work: (f32, f32, f32, f32), _w: f32, h: f32) -> (f32, f32) {
    let (left, top, _right, bottom) = work;
    (left + 12.0, (bottom - h - 12.0).max(top))
}

/// Mini placement aligned to the sidebar toggle (2.9.23): the
/// mini window is positioned so its own bottom-left toggle row
/// lands exactly where the sidebar toggle row was on screen
/// (`toggle` = that row's global top-left, `offset` = the mini
/// toggle row's top-left inside the mini window), clamped inside
/// the current monitor work area.
pub fn mini_aligned_pos(
    work: (f32, f32, f32, f32),
    w: f32,
    h: f32,
    toggle: (f32, f32),
    offset: (f32, f32),
) -> (f32, f32) {
    let (left, top, right, bottom) = work;
    (
        (toggle.0 - offset.0).clamp(left, (right - w).max(left)),
        (toggle.1 - offset.1).clamp(top, (bottom - h).max(top)),
    )
}

/// Rightmost monitor work area (2.9.30): Dock always lives at
/// the top-right of the rightmost screen and Dashboard
/// maximizes there, replacing the current-monitor rule.
/// `areas` are (left, top, right, bottom); rightmost = largest
/// right edge, ties broken by the higher top edge.
pub fn rightmost_work_area(areas: &[(f32, f32, f32, f32)]) -> Option<(f32, f32, f32, f32)> {
    areas.iter().copied().max_by(|a, b| {
        a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal)
            .then(b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal))
    })
}

/// Dock corner margin (2.10.3): 30 PHYSICAL pixels from
/// the right edge and the same 30 from the top (or bottom)
/// edge — the corner sits on a 45-degree diagonal, equal
/// distance both ways, independent of DPI scale. Top and
/// bottom reserve is that same 30px.
pub const DOCK_CORNER_MARGIN_PX: i32 = 30;

/// Dock placement: top-right corner of the work area,
/// 30px equal margins (45-degree corner).
pub fn dock_top_right_pos(work: (f32, f32, f32, f32), w: f32, _h: f32) -> (f32, f32) {
    let (left, top, right, _bottom) = work;
    let m = DOCK_CORNER_MARGIN_PX as f32;
    ((right - w - m).max(left), top + m)
}

/// Exact Dock placement (2.9.34): mixed-DPI monitors made the
/// old points-only maths land off-corner (the work area was
/// divided by the CURRENT window's scale, but the Dock's
/// physical width follows the TARGET monitor's scale, so the
/// right margin shrank/grew by the scale ratio and an edge
/// could be clipped). Compute the landing spot in physical
/// pixels of the target monitor — right edge minus
/// (outer width + 12pt margin) at the target scale, rounded to
/// a whole physical pixel — then convert to the egui points
/// OuterPosition expects by dividing by the current window
/// scale (winit multiplies back by that same scale, so the
/// physical landing is exact whichever monitor the window is
/// coming from; once it lands, current == target and the
/// result is the plain logical corner).
/// `work_phys` is (left, top, right, bottom) physical px,
/// `outer_w` the measured outer width in points (inner DOCK_W
/// plus any invisible frame border).
pub fn dock_top_right_pos_exact(
    work_phys: (f32, f32, f32, f32),
    outer_w: f32,
    target_ppp: f32,
    current_ppp: f32,
) -> (f32, f32) {
    let (left, top, right, _bottom) = work_phys;
    let tp = target_ppp.max(0.5);
    let cp = current_ppp.max(0.5);
    let m = DOCK_CORNER_MARGIN_PX as f32;
    let x_phys = (right - outer_w * tp - m).max(left).round();
    let y_phys = (top + m).round();
    (x_phys / cp, y_phys / cp)
}

/// Dock anchor (2.10.2): right side only on the chosen
/// monitor -- 2 top-right, 5 bottom-right. Pixel
/// reverse-derived from the work area's right edge:
/// x = right - 30px - outer width, y = top + 30px or
/// bottom - 30px - outer height (45-degree equal corner
/// distance, 2.10.3), all in target-monitor physical
/// pixels, rounded whole, clamped inside.
/// Physical-pixel Dock anchor (2.10.2): reverse-derived
/// from the work area right edge, clamped fully inside
/// the work area so the Dock can never land off-screen.
/// Returns whole physical pixels for SetWindowPos.
pub fn dock_anchor_phys(
    work_phys: (f32, f32, f32, f32),
    w_phys: i32,
    h_phys: i32,
    anchor: i64,
    _target_ppp: f32,
) -> (i32, i32) {
    let (left, top, right, bottom) = work_phys;
    // 30 physical px both ways, scale-independent (2.10.3).
    let m = DOCK_CORNER_MARGIN_PX;
    let x = (right as i32 - m - w_phys).clamp(left as i32, (right as i32 - w_phys).max(left as i32));
    let y_raw = if anchor >= 3 { bottom as i32 - m - h_phys } else { top as i32 + m };
    let y = y_raw.clamp(top as i32, (bottom as i32 - h_phys).max(top as i32));
    (x, y)
}

pub fn dock_anchor_pos_exact(
    work_phys: (f32, f32, f32, f32),
    outer_w: f32,
    outer_h: f32,
    anchor: i64,
    target_ppp: f32,
    current_ppp: f32,
) -> (f32, f32) {
    let (left, top, right, bottom) = work_phys;
    let tp = target_ppp.max(0.5);
    let _ = current_ppp;
    let (x_phys, y_phys) = dock_anchor_phys(
        (left, top, right, bottom),
        (outer_w * tp).round() as i32,
        (outer_h * tp).round() as i32,
        anchor,
        tp,
    );
    // Points at the TARGET monitor's scale (2.10.2): the
    // old physical/current-scale conversion overshot off
    // the screen when the scale changed mid-animation --
    // the final OuterPosition got multiplied by the new
    // scale. Target-scale points land exact once the
    // window is on the target monitor, and pin_dock's
    // native SetWindowPos fixes the physical rect anyway.
    (x_phys as f32 / tp, y_phys as f32 / tp)
}

/// Pick the user's Dock monitor (2.9.44) by its stored work
/// rect key "l,t,r,b" (physical px); no key / monitor gone
/// falls back to the rightmost screen (the old default).
pub fn pick_dock_monitor(
    areas: &[(f32, f32, f32, f32)],
    key: &str,
) -> Option<(f32, f32, f32, f32)> {
    if !key.is_empty() {
        let want: Vec<f32> = key.split(',').filter_map(|v| v.parse().ok()).collect();
        if want.len() == 4 {
            if let Some(a) = areas.iter().find(|a| {
                (a.0 - want[0]).abs() < 1.0
                    && (a.1 - want[1]).abs() < 1.0
                    && (a.2 - want[2]).abs() < 1.0
                    && (a.3 - want[3]).abs() < 1.0
            }) {
                return Some(*a);
            }
        }
    }
    rightmost_work_area(areas)
}

/// Point at arc-length `d` along a rounded rect's border
/// (2.9.38), clockwise from the top edge's left end of the
/// straight run. The Checking light dot used to travel the
/// sharp square perimeter, so it cut across outside the
/// rounded corner and snapped direction at each corner --
/// visibly not smooth. This walks the real border: straight
/// runs joined by quarter-circle arcs of radius `r`, constant
/// speed in arc length, so the dot glides around corners.
/// Returns (x, y) relative to the rect's top-left; `d` wraps.
pub fn rounded_rect_border_point(w: f32, h: f32, r: f32, d: f32) -> (f32, f32) {
    let r = r.clamp(0.0, (w.min(h) / 2.0).max(0.0));
    let straight_x = (w - 2.0 * r).max(0.0);
    let straight_y = (h - 2.0 * r).max(0.0);
    let arc = std::f32::consts::FRAC_PI_2 * r;
    let per = 2.0 * (straight_x + straight_y) + 4.0 * arc;
    if per <= 0.0 {
        return (0.0, 0.0);
    }
    let mut d = d.rem_euclid(per);
    // Top straight, left -> right.
    if d < straight_x {
        return (r + d, 0.0);
    }
    d -= straight_x;
    // Top-right arc, centre (w-r, r), angle -90..0 deg.
    if d < arc {
        let a = -std::f32::consts::FRAC_PI_2 + d / r.max(0.001);
        return (w - r + r * a.cos(), r + r * a.sin());
    }
    d -= arc;
    // Right straight, top -> bottom.
    if d < straight_y {
        return (w, r + d);
    }
    d -= straight_y;
    // Bottom-right arc, centre (w-r, h-r), angle 0..90 deg.
    if d < arc {
        let a = d / r.max(0.001);
        return (w - r + r * a.cos(), h - r + r * a.sin());
    }
    d -= arc;
    // Bottom straight, right -> left.
    if d < straight_x {
        return (w - r - d, h);
    }
    d -= straight_x;
    // Bottom-left arc, centre (r, h-r), angle 90..180 deg.
    if d < arc {
        let a = std::f32::consts::FRAC_PI_2 + d / r.max(0.001);
        return (r + r * a.cos(), h - r + r * a.sin());
    }
    d -= arc;
    // Left straight, bottom -> top.
    if d < straight_y {
        return (0.0, h - r - d);
    }
    d -= straight_y;
    // Top-left arc, centre (r, r), angle 180..270 deg.
    let a = std::f32::consts::PI + d / r.max(0.001);
    (r + r * a.cos(), r + r * a.sin())
}

/// Perimeter of a rounded rect border (2.9.38), companion to
/// `rounded_rect_border_point`.
pub fn rounded_rect_perimeter(w: f32, h: f32, r: f32) -> f32 {
    let r = r.clamp(0.0, (w.min(h) / 2.0).max(0.0));
    2.0 * ((w - 2.0 * r).max(0.0) + (h - 2.0 * r).max(0.0))
        + 2.0 * std::f32::consts::PI * r
}

/// Ease-out cubic for the mini/max window shrink-grow animation
/// (2.9.23): fast start, soft landing on the toggle.
/// Smoothstep 0..1 (2.9.48): soft alpha falloff for glow/wave.
/// Hold durations (2.9.48 fork audit): one definition for
/// every hold-to-change surface.
pub const HOLD_TOGGLE_SECS: f32 = 0.4;
pub const HOLD_CONFIRM_SECS_F: f32 = 0.8;

/// Linear hold progress 0..1 (old animation, all surfaces).
pub fn hold_frac(elapsed_secs: f32, total_secs: f32) -> f32 {
    if total_secs <= 0.0 { return 1.0; }
    (elapsed_secs / total_secs).clamp(0.0, 1.0)
}

pub fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Interpolate a window rect (x, y, w, h) for the shrink-grow
/// animation (2.9.23).
pub fn lerp_rect(
    from: (f32, f32, f32, f32),
    to: (f32, f32, f32, f32),
    t: f32,
) -> (f32, f32, f32, f32) {
    let t = ease_out_cubic(t);
    (
        from.0 + (to.0 - from.0) * t,
        from.1 + (to.1 - from.1) * t,
        from.2 + (to.2 - from.2) * t,
        from.3 + (to.3 - from.3) * t,
    )
}

pub fn clamp_window(x: f32, y: f32, w: f32, h: f32) -> (f32, f32, f32, f32) {
    (
        x.clamp(-200.0, 10000.0),
        y.clamp(0.0, 6000.0),
        w.clamp(MIN_WINDOW_W, 7680.0),
        h.clamp(MIN_WINDOW_H, 4320.0),
    )
}

/// Which secondary List/picker columns fit at a given row width
/// (2.8.1): price and window % always get their own fixed-width
/// right-aligned columns; source/funding/volume/sparkline drop
/// out in that order as the row narrows, so text never overlaps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListColumns {
    pub sparkline: bool,
    pub volume: bool,
    pub funding: bool,
    pub source: bool,
}

pub fn list_columns(width: f32) -> ListColumns {
    ListColumns {
        sparkline: width >= 600.0,
        volume: width >= 660.0,
        funding: width >= 800.0,
        source: width >= 900.0,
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

#[cfg(test)]
mod tests {
    use super::*;

#[test]
    fn mini_pool_top48() {
        assert_eq!(MINI_POOL, 48);
        // Dock overall 1.28:1 (2.9.43), full-width 16:9 chart.
        assert!((DOCK_W / DOCK_H - 1.28).abs() < 0.002);
        // Checking dot rides the rounded border smoothly
        // (2.9.38): consecutive arc-length steps never jump,
        // and corner points sit on the radius-8 arc (inside
        // the sharp corner, not cutting across outside it).
        let (bw, bh, br) = (172.0f32, 30.0f32, 8.0f32);
        let per = rounded_rect_perimeter(bw, bh, br);
        assert!((per - (2.0 * (156.0 + 14.0) + 2.0 * std::f32::consts::PI * 8.0)).abs() < 0.01);
        let mut prev = rounded_rect_border_point(bw, bh, br, 0.0);
        assert_eq!(prev, (8.0, 0.0));
        for i in 1..=400 {
            let d = per * i as f32 / 400.0;
            let pt = rounded_rect_border_point(bw, bh, br, d);
            let step = ((pt.0 - prev.0).powi(2) + (pt.1 - prev.1).powi(2)).sqrt();
            assert!(step <= per / 400.0 + 0.01, "jump at {d}: {step}");
            assert!(pt.0 >= -0.01 && pt.0 <= bw + 0.01);
            assert!(pt.1 >= -0.01 && pt.1 <= bh + 0.01);
            prev = pt;
        }
        // Mid top-right arc: on the circle, inside the corner.
        let mid_arc = rounded_rect_border_point(bw, bh, br, 156.0 + std::f32::consts::FRAC_PI_4 * 8.0);
        let dist_c = ((mid_arc.0 - 164.0).powi(2) + (mid_arc.1 - 8.0).powi(2)).sqrt();
        assert!((dist_c - 8.0).abs() < 0.01, "{mid_arc:?}");
        assert!(mid_arc.0 < bw && mid_arc.1 > 0.0);
        // Auto carousel wraps inside Top 48.
        assert_eq!(mini_next_idx(Some(47), 48, 1, true), Some(0));
        assert_eq!(mini_next_idx(Some(0), 48, -1, true), Some(47));
        // Wheel stops at both ends.
        assert_eq!(mini_next_idx(Some(47), 48, 1, false), Some(47));
        assert_eq!(mini_next_idx(Some(0), 48, -1, false), Some(0));
        // Coin outside pool snaps to #1 forward, #48 backward.
        assert_eq!(mini_next_idx(None, 48, 1, true), Some(0));
        assert_eq!(mini_next_idx(None, 48, -1, false), Some(47));
        assert_eq!(mini_next_idx(Some(3), 0, 1, true), None);
    }

    #[test]
    fn dock_window_second_slot() {
        // Showing coin always in slot two: -1, showing, +1..+3.
        assert_eq!(dock_window_indices(2, 48), vec![1, 2, 3, 4, 5]);
        assert_eq!(dock_window_indices(10, 48), vec![9, 10, 11, 12, 13]);
        // Wraps inside Top 48 at both ends.
        assert_eq!(dock_window_indices(0, 48), vec![47, 0, 1, 2, 3]);
        assert_eq!(dock_window_indices(47, 48), vec![46, 47, 0, 1, 2]);
        assert_eq!(dock_window_indices(1, 48), vec![0, 1, 2, 3, 4]);
        // Short / empty pools.
        assert_eq!(dock_window_indices(0, 3), vec![0, 1, 2]);
        assert!(dock_window_indices(0, 0).is_empty());
    }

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
    fn rightmost_monitor_and_dock_corner() {
        let areas = [
            (0.0, 0.0, 1920.0, 1040.0),
            (1920.0, 0.0, 3840.0, 1040.0),
            (-1280.0, 0.0, 0.0, 984.0),
        ];
        assert_eq!(rightmost_work_area(&areas), Some((1920.0, 0.0, 3840.0, 1040.0)));
        assert_eq!(rightmost_work_area(&[]), None);
        // Dock top-right, 30px equal margins (45-degree corner).
        assert_eq!(dock_top_right_pos((1920.0, 0.0, 3840.0, 1040.0), 380.0, 268.0), (3430.0, 30.0));
        // Exact placement (2.9.34), same scale: plain corner.
        assert_eq!(
            dock_top_right_pos_exact((1920.0, 0.0, 3840.0, 1040.0), 380.0, 1.0, 1.0),
            (3430.0, 30.0)
        );
        // Mixed DPI: target 150%, window coming from 100%.
        // Physical x = 3840 - 380*1.5 - 30 = 3240, sent as points
        // at the current 100% scale; margins stay 30 physical
        // px both ways at any scale, nothing clipped.
        assert_eq!(
            dock_top_right_pos_exact((1920.0, 0.0, 3840.0, 1560.0), 380.0, 1.5, 1.0),
            (3240.0, 30.0)
        );
        // Once landed (current == target) it is the logical
        // corner of the 1280pt-wide work area.
        assert_eq!(
            dock_top_right_pos_exact((1920.0, 0.0, 3840.0, 1560.0), 380.0, 1.5, 1.5),
            (2160.0, 20.0)
        );
        // Invisible frame border counts in the outer width.
        assert_eq!(
            dock_top_right_pos_exact((0.0, 0.0, 1920.0, 1040.0), 396.0, 1.0, 1.0),
            (1494.0, 30.0)
        );
    }

    #[test]
    fn mini_bottom_left_aligned_and_anim() {
        // Current monitor 1920x1080, taskbar 40px: work bottom 1040.
        let work = (0.0, 0.0, 1920.0, 1040.0);
        assert_eq!(mini_bottom_left_pos(work, 380.0, 240.0), (12.0, 788.0));
        // Secondary monitor to the right: its own work area origin.
        let work2 = (1920.0, 0.0, 4480.0, 1400.0);
        assert_eq!(mini_bottom_left_pos(work2, 380.0, 240.0), (1932.0, 1148.0));
        // Toggle-aligned: sidebar toggle row global (10, 852),
        // mini toggle offset (10, 196) -> mini top-left (0, 656),
        // so the mini toggle row lands on the sidebar row.
        assert_eq!(
            mini_aligned_pos(work, 380.0, 240.0, (10.0, 852.0), (10.0, 196.0)),
            (0.0, 656.0)
        );
        // Clamped inside the work area, never off-screen.
        assert_eq!(
            mini_aligned_pos(work, 380.0, 240.0, (-50.0, 2000.0), (10.0, 196.0)),
            (0.0, 800.0)
        );
        // Animation easing + rect lerp endpoints and midpoint.
        assert_eq!(ease_out_cubic(0.0), 0.0);
        assert_eq!(ease_out_cubic(1.0), 1.0);
        assert!(ease_out_cubic(0.5) > 0.5);
        assert_eq!(smoothstep(0.0), 0.0);
        assert_eq!(smoothstep(1.0), 1.0);
        assert!((smoothstep(0.5) - 0.5).abs() < 1e-6);
        let from = (0.0, 0.0, 1920.0, 1040.0);
        let to = (0.0, 656.0, 380.0, 240.0);
        assert_eq!(lerp_rect(from, to, 0.0), from);
        assert_eq!(lerp_rect(from, to, 1.0), to);
        let mid = lerp_rect(from, to, 0.5);
        assert!(mid.2 < 1000.0 && mid.1 > 400.0);
    }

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
        // 1m/3m preload freshness floors at 10 min (2.10.1
        // anti-churn); larger TFs keep 2 bars.
        assert_eq!(history_fresh_window_ms("1m"), 600_000);
        assert_eq!(history_fresh_window_ms("3m"), 600_000);
        assert_eq!(history_fresh_window_ms("15m"), 1_800_000);
        assert_eq!(history_fresh_window_ms("1d"), 172_800_000);
        // Cold backfill ~102,180 weight at 17.8/s = ~96 min.
        assert_eq!(prefetch_eta_secs(102_180.0, 20), 5741);
        assert_eq!(prefetch_eta_secs(0.0, 20), 0);
        assert_eq!(CANDLE_BUDGET_DEFICIT_FLOOR, -240.0);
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
    fn window_clamp_visible() {
        assert_eq!(
            clamp_window(-5000.0, -100.0, 100.0, 50.0),
            (-200.0, 0.0, MIN_WINDOW_W, MIN_WINDOW_H)
        );
        assert_eq!(clamp_window(100.0, 80.0, 1440.0, 900.0), (100.0, 80.0, 1440.0, 900.0));
    }

    #[test]
    fn list_columns_drop_secondary_when_narrow() {
        // Full width: everything shows.
        assert_eq!(
            list_columns(1100.0),
            ListColumns { sparkline: true, volume: true, funding: true, source: true }
        );
        // Min-window list width (~744px): source+funding drop.
        assert_eq!(
            list_columns(744.0),
            ListColumns { sparkline: true, volume: true, funding: false, source: false }
        );
        // Picker dropdown width (~620px): only the sparkline stays.
        assert_eq!(
            list_columns(620.0),
            ListColumns { sparkline: true, volume: false, funding: false, source: false }
        );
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
}

/// RPG-style focus zones (2.9): Tab cycles Sidebar -> Market ->
/// Timeframe -> Points/Grid -> Main -> back to Sidebar, a closed
/// loop with no dead end. Shift+Tab walks it backwards. The loop
/// is an added layer: until Tab first activates it, every legacy
/// key keeps its exact old meaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusZone {
    Sidebar,
    Market,
    Timeframe,
    PointsGrid,
    Main,
}

impl FocusZone {
    pub const ALL: [FocusZone; 5] = [
        FocusZone::Sidebar,
        FocusZone::Market,
        FocusZone::Timeframe,
        FocusZone::PointsGrid,
        FocusZone::Main,
    ];
    pub fn next(self) -> FocusZone {
        let i = Self::ALL.iter().position(|z| *z == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
    pub fn prev(self) -> FocusZone {
        let i = Self::ALL.iter().position(|z| *z == self).unwrap_or(0);
        Self::ALL[(i + Self::ALL.len() - 1) % Self::ALL.len()]
    }
    pub fn label_zh(self) -> &'static str {
        match self {
            FocusZone::Sidebar => "側欄",
            FocusZone::Market => "市場",
            FocusZone::Timeframe => "TF",
            FocusZone::PointsGrid => "折點/格數",
            FocusZone::Main => "主內容",
        }
    }
    pub fn label_en(self) -> &'static str {
        match self {
            FocusZone::Sidebar => "Sidebar",
            FocusZone::Market => "Market",
            FocusZone::Timeframe => "TF",
            FocusZone::PointsGrid => "Points/Grid",
            FocusZone::Main => "Main",
        }
    }
}

/// Floating panels are mutually exclusive (2.9): opening one
/// closes the others, so they can never stack and trap the UI
/// (the old bug: alerts floating over shortcuts, both "active").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    None,
    Picker,
}

/// Esc precedence: close the picker first, then drop the focus
/// cursor, then leave the page. Esc always has somewhere to go.
/// (The ? shortcuts panel was removed in 2.9.2; the hold-Tab
/// cheatsheet is the only shortcut overlay.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EscAction {
    ClosePicker,
    BlurFocus,
    BackToWall,
    None,
}

pub fn esc_action(
    panel: Panel,
    focus_active: bool,
    on_wall: bool,
) -> EscAction {
    if panel == Panel::Picker {
        EscAction::ClosePicker
    } else if focus_active {
        EscAction::BlurFocus
    } else if !on_wall {
        EscAction::BackToWall
    } else {
        EscAction::None
    }
}


/// Sidebar entries that can be drag-reordered (2.9.1). Settings is
/// deliberately NOT in this list: it is pinned to the bottom of
/// the sidebar (above language/theme) and never moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarItem { Wall, List, Single, Mini }
impl SidebarItem {
    pub const DEFAULT_ORDER: [SidebarItem; 4] = [
        SidebarItem::Wall, SidebarItem::List, SidebarItem::Single,
        SidebarItem::Mini,
    ];
    pub fn key(self) -> &'static str {
        match self { SidebarItem::Wall=>"wall", SidebarItem::List=>"list",
            SidebarItem::Single=>"single", SidebarItem::Mini=>"mini" }
    }
    pub fn from_key(v:&str)->Option<SidebarItem>{
        SidebarItem::DEFAULT_ORDER.iter().copied().find(|i|i.key()==v)
    }
}
/// Parse a stored sidebar order, tolerating junk/duplicates/missing
/// items and legacy "settings"/"shortcuts" entries (both dropped:
/// settings is pinned to the bottom, the shortcuts entry was
/// removed in 2.9.2). Missing items append in default order.
pub fn parse_sidebar_order(stored:&str)->Vec<SidebarItem>{
    let mut out:Vec<SidebarItem>=Vec::new();
    for part in stored.split(|c| c==',' || c=='\n') {
        if let Some(item)=SidebarItem::from_key(part.trim()) {
            if !out.contains(&item) { out.push(item); }
        }
    }
    for item in SidebarItem::DEFAULT_ORDER {
        if !out.contains(&item) { out.push(item); }
    }
    out
}
pub fn sidebar_order_key(order:&[SidebarItem])->String{
    order.iter().map(|i|i.key()).collect::<Vec<_>>().join(",")
}
/// Move the item at `from` to index `to` (drag reorder), clamped.
pub fn move_sidebar_item(order:&mut Vec<SidebarItem>, from:usize, to:usize){
    if order.is_empty() || from>=order.len() { return; }
    let to=to.min(order.len()-1);
    if from==to { return; }
    let item=order.remove(from);
    order.insert(to,item);
}

/// Tab directly cycles sidebar pages (2.9.6; 2.10.23
/// Settings back in the loop -- Yip: settings now apply
/// immediately, so Tab can enter Settings again):
/// Wall -> List -> Single -> Settings -> Wall, following
/// the user's sidebar drag order for the three mode pages
/// (Mini is a window state, not a page, skipped; Settings
/// is pinned last). Shift+Tab walks backwards. Hold Tab
/// shows the cheatsheet on every page, Settings included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabPage { Wall, List, Single, Settings }
pub fn tab_cycle_page(order: &[SidebarItem], cur: TabPage, dir: i32) -> TabPage {
    let mut pages: Vec<TabPage> = order.iter().filter_map(|i| match i {
        SidebarItem::Wall => Some(TabPage::Wall),
        SidebarItem::List => Some(TabPage::List),
        SidebarItem::Single => Some(TabPage::Single),
        SidebarItem::Mini => None,
    }).collect();
    for p in [TabPage::Wall, TabPage::List, TabPage::Single] {
        if !pages.contains(&p) { pages.push(p); }
    }
    pages.push(TabPage::Settings);
    let i = pages.iter().position(|p| *p == cur).unwrap_or(0) as i32;
    pages[(i + dir).rem_euclid(pages.len() as i32) as usize]
}

/// Smooth wheel stepping (2.10.23, Yip: wheel behaviour
/// smooth): callers feed egui's smooth_scroll_delta --
/// which spreads one notch over several frames -- into a
/// fractional accumulator; whole steps are emitted as the
/// accumulated travel crosses each threshold, the remainder
/// is kept. A fast flick therefore steps gradually over
/// consecutive frames instead of jumping several steps in
/// one frame, and a slow trackpad drag still adds up to a
/// step. End stops stay with the callers (clamp), exactly
/// as before. Returns (steps, remainder).
pub fn wheel_steps(accum: f32, delta: f32, threshold: f32) -> (i32, f32) {
    let total = accum + delta;
    let steps = (total / threshold).trunc() as i32;
    (steps, total - steps as f32 * threshold)
}

/// Sidebar wheel page step (2.9.17): same page order as Tab
/// but stops at both ends — wheel never wraps. Tab keeps
/// cycling via tab_cycle_page.
pub fn tab_step_page(order: &[SidebarItem], cur: TabPage, dir: i32) -> TabPage {
    let mut pages: Vec<TabPage> = order.iter().filter_map(|i| match i {
        SidebarItem::Wall => Some(TabPage::Wall),
        SidebarItem::List => Some(TabPage::List),
        SidebarItem::Single => Some(TabPage::Single),
        SidebarItem::Mini => None,
    }).collect();
    for p in [TabPage::Wall, TabPage::List, TabPage::Single] {
        if !pages.contains(&p) { pages.push(p); }
    }
    pages.push(TabPage::Settings);
    let i = pages.iter().position(|p| *p == cur).unwrap_or(0) as i32;
    pages[(i + dir).clamp(0, pages.len() as i32 - 1) as usize]
}

/// Sidebar focus isolation (2.9.3): while sidebar focus is
/// active only these keys act; every global shortcut (arrows
/// left/right, 1-4, letters/search, function letters, Space,
/// F1-F4) is swallowed so it cannot hit the page underneath.
pub fn sidebar_focus_allows(key: &str) -> bool {
    matches!(key, "up" | "down" | "enter" | "tab" | "esc")
}

/// Long-press Esc (2.9.3): hold >= 400ms opens Settings; a short
/// tap keeps the old unwind-one-layer meaning and Esc Esc still
/// lands on Wall. Once the long press fires, releasing must not
/// also unwind a layer.
pub const ESC_LONG_PRESS_MS: u64 = 400;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EscGesture { Pending, ShortTap, LongPress }
pub fn classify_esc(held_ms: u64, released: bool) -> EscGesture {
    if held_ms >= ESC_LONG_PRESS_MS { EscGesture::LongPress }
    else if released { EscGesture::ShortTap }
    else { EscGesture::Pending }
}

/// Long-press Tab (2.9.1): hold >= 400ms shows the cheatsheet
/// overlay while held; a short tap cycles the focus loop on
/// release, so short taps stay instant-feeling (no wait to
/// decide: the cycle fires the moment the key comes up).
pub const TAB_LONG_PRESS_MS: u64 = 400;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabGesture { Pending, ShortTap, LongPress }
pub fn classify_tab(held_ms:u64, released:bool)->TabGesture{
    if held_ms>=TAB_LONG_PRESS_MS { TabGesture::LongPress }
    else if released { TabGesture::ShortTap }
    else { TabGesture::Pending }
}

/// Wall cell cursor movement (2.9.2): arrows always select cells.
/// Left/right walk the ranked pool and wrap at the ends; up/down
/// move one visual row and wrap within the same column. The caller
/// follows `cursor / cells_per_page` so crossing a page boundary
/// flips the visible page instead of leaving the cursor off-screen.
pub fn move_wall_cursor(cursor: usize, pool: usize, cols: usize, dx: i32, dy: i32) -> usize {
    if pool == 0 {
        return 0;
    }
    let cursor = cursor.min(pool - 1);
    let cols = cols.max(1);
    if dx != 0 {
        return (cursor as i32 + dx).rem_euclid(pool as i32) as usize;
    }
    if dy > 0 {
        let next = cursor + cols;
        if next < pool {
            next
        } else {
            cursor % cols
        }
    } else if dy < 0 {
        if cursor >= cols {
            cursor - cols
        } else {
            // Bottom cell in the same column (pool may be ragged).
            let mut next = cursor;
            while next + cols < pool {
                next += cols;
            }
            next
        }
    } else {
        cursor
    }
}

/// Wall hover hit-test (2.9.16): pointer position -> ranked pool
/// index of the cell under it, so hovering a cell can refresh
/// the top header to that coin. Gaps between cells and slots
/// past the pool end return None (header keeps the last coin).
#[allow(clippy::too_many_arguments)]
pub fn wall_cell_at(
    px: f32, py: f32, origin_x: f32, origin_y: f32,
    cell_w: f32, cell_h: f32, gap: f32,
    cols: usize, rows: usize, range_start: usize, pool: usize,
) -> Option<usize> {
    if cell_w <= 0.0 || cell_h <= 0.0 || cols == 0 || rows == 0 {
        return None;
    }
    let rel_x = px - origin_x;
    let rel_y = py - origin_y;
    if rel_x < 0.0 || rel_y < 0.0 {
        return None;
    }
    let col = (rel_x / (cell_w + gap)) as usize;
    let row = (rel_y / (cell_h + gap)) as usize;
    if col >= cols || row >= rows {
        return None;
    }
    // Inside the gap after a cell is not on the cell.
    if rel_x - col as f32 * (cell_w + gap) > cell_w
        || rel_y - row as f32 * (cell_h + gap) > cell_h
    {
        return None;
    }
    let idx = range_start + row * cols + col;
    if idx < pool { Some(idx) } else { None }
}

/// Function-first letter keys (2.9.2). A lone function letter runs
/// its command; a second letter inside the short window turns the
/// pair into a full-market search instead. Non-function letters
/// open search immediately, so BT is just B opening search and T
/// typing into its box; LT/LB etc. need the pending window because
/// L alone is a command. 280ms is long enough for a deliberate
/// two-letter burst and short enough that L/M/P/T/G do not feel
/// stuck when pressed alone.
pub const LETTER_SEARCH_WINDOW_MS: u64 = 280;
pub fn is_function_letter(c: char) -> bool {
    matches!(c.to_ascii_lowercase(), 'l' | 'm' | 'p' | 't' | 'g')
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LetterKeyOutcome {
    Pending(char),
    Search(String),
}
pub fn classify_first_letter(c: char) -> LetterKeyOutcome {
    if is_function_letter(c) {
        LetterKeyOutcome::Pending(c)
    } else {
        LetterKeyOutcome::Search(c.to_string())
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PendingLetterOutcome {
    Wait,
    Function(char),
    Search(String),
}
pub fn resolve_pending_letter(
    first: char,
    second: Option<char>,
    elapsed_ms: u64,
) -> PendingLetterOutcome {
    match second {
        Some(second) if elapsed_ms <= LETTER_SEARCH_WINDOW_MS => {
            PendingLetterOutcome::Search(format!("{first}{second}"))
        }
        Some(_) => PendingLetterOutcome::Function(first),
        None if elapsed_ms > LETTER_SEARCH_WINDOW_MS => {
            PendingLetterOutcome::Function(first)
        }
        None => PendingLetterOutcome::Wait,
    }
}

#[cfg(test)]
mod focus_loop_tests {
    use super::*;

    #[test]
    fn tab_cycles_sidebar_pages_directly() {
        let o = SidebarItem::DEFAULT_ORDER;
        // Forward: Wall -> List -> Single -> Wall (2.10.22:
        // Settings is NOT in the Tab loop; Ctrl+Esc opens it).
        assert_eq!(tab_cycle_page(&o, TabPage::Wall, 1), TabPage::List);
        assert_eq!(tab_cycle_page(&o, TabPage::List, 1), TabPage::Single);
        assert_eq!(tab_cycle_page(&o, TabPage::Single, 1), TabPage::Settings);
        assert_eq!(tab_cycle_page(&o, TabPage::Settings, 1), TabPage::Wall);
        // Shift+Tab backwards, closed loop both ways.
        assert_eq!(tab_cycle_page(&o, TabPage::Wall, -1), TabPage::Settings);
        assert_eq!(tab_cycle_page(&o, TabPage::Settings, -1), TabPage::Single);
        assert_eq!(tab_cycle_page(&o, TabPage::Single, -1), TabPage::List);
        let mut p = TabPage::Wall;
        for _ in 0..4 { p = tab_cycle_page(&o, p, 1); }
        assert_eq!(p, TabPage::Wall);
        // User drag order is followed; Mini never enters the cycle.
        let custom = [SidebarItem::Single, SidebarItem::Mini,
                      SidebarItem::Wall, SidebarItem::List];
        assert_eq!(tab_cycle_page(&custom, TabPage::Single, 1), TabPage::Wall);
        assert_eq!(tab_cycle_page(&custom, TabPage::List, 1), TabPage::Settings);
        assert_eq!(tab_cycle_page(&custom, TabPage::Wall, -1), TabPage::Single);
    }

    #[test]
    fn wheel_steps_stop_at_ends() {
        // Sidebar wheel (2.9.17): ends stop, Tab still cycles.
        let o = SidebarItem::DEFAULT_ORDER;
        assert_eq!(tab_step_page(&o, TabPage::Wall, -1), TabPage::Wall);
        assert_eq!(tab_step_page(&o, TabPage::Settings, 1), TabPage::Settings);
        assert_eq!(tab_step_page(&o, TabPage::Wall, 1), TabPage::List);
        assert_eq!(tab_step_page(&o, TabPage::Settings, -1), TabPage::Single);
        // Grid stepped: 24 -> 1 -> 4 -> 8, both ends stop.
        assert_eq!(GridMode::Wall24.stepped(-1), GridMode::Wall24);
        assert_eq!(GridMode::Wall24.stepped(1), GridMode::Single1);
        assert_eq!(GridMode::Grid2x4.stepped(1), GridMode::Grid2x4);
        assert_eq!(GridMode::Grid2x4.stepped(-1), GridMode::Grid2x2);
        assert_eq!(GridMode::Wall24.stepped(99), GridMode::Grid2x4);
        // Smooth wheel (2.10.23): small per-frame deltas add
        // up to a step; a big flick emits whole steps and
        // keeps the remainder; reverse travel unwinds it.
        let (s, r) = wheel_steps(0.0, 13.0, 40.0);
        assert_eq!((s, r), (0, 13.0));
        let (s, r) = wheel_steps(r, 13.0, 40.0);
        assert_eq!((s, r), (0, 26.0));
        let (s, r) = wheel_steps(r, 14.0, 40.0);
        assert_eq!((s, r), (1, 0.0));
        assert_eq!(wheel_steps(0.0, 95.0, 40.0), (2, 15.0));
        assert_eq!(wheel_steps(15.0, -55.0, 40.0), (-1, 0.0));
        assert_eq!(wheel_steps(0.0, -39.0, 40.0), (0, -39.0));
    }

    #[test]
    fn sidebar_focus_isolates_global_keys() {
        for k in ["up", "down", "enter", "tab", "esc"] {
            assert!(sidebar_focus_allows(k), "{k} must work in sidebar");
        }
        for k in ["left", "right", "1", "2", "3", "4", "space",
                  "f1", "f2", "f3", "f4", "l", "m", "p", "t", "g",
                  "letter", "search"] {
            assert!(!sidebar_focus_allows(k),
                "{k} must not leak through sidebar focus");
        }
    }

    #[test]
    fn esc_short_vs_long_press() {
        assert_eq!(classify_esc(0, false), EscGesture::Pending);
        assert_eq!(classify_esc(120, true), EscGesture::ShortTap);
        assert_eq!(classify_esc(399, true), EscGesture::ShortTap);
        assert_eq!(classify_esc(400, false), EscGesture::LongPress);
        assert_eq!(classify_esc(900, true), EscGesture::LongPress);
    }


    #[test]
    fn tab_short_vs_long_press() {
        assert_eq!(classify_tab(0,false), TabGesture::Pending);
        assert_eq!(classify_tab(120,true), TabGesture::ShortTap);
        assert_eq!(classify_tab(399,true), TabGesture::ShortTap);
        assert_eq!(classify_tab(400,false), TabGesture::LongPress);
        assert_eq!(classify_tab(900,true), TabGesture::LongPress);
    }
    #[test]
    fn sidebar_order_parse_move_and_settings_pinned_out() {
        assert_eq!(parse_sidebar_order(""), SidebarItem::DEFAULT_ORDER.to_vec());
        // legacy order with settings in the middle: settings drops
        // out (pinned bottom), the rest keeps the user's order
        assert_eq!(parse_sidebar_order("list,wall,settings,shortcuts,mini"),
            vec![SidebarItem::List,SidebarItem::Wall,SidebarItem::Mini,
                 SidebarItem::Single]);
        // junk + duplicates tolerated, nothing lost
        let o=parse_sidebar_order("junk,mini,mini,wall");
        assert_eq!(o.len(),4);
        assert_eq!(o[0],SidebarItem::Mini);
        assert_eq!(parse_sidebar_order(&sidebar_order_key(&o)),o);
        let mut o=SidebarItem::DEFAULT_ORDER.to_vec();
        move_sidebar_item(&mut o,0,2);
        assert_eq!(o[2],SidebarItem::Wall);
        move_sidebar_item(&mut o,3,0);
        assert_eq!(o[0],SidebarItem::Mini);
        move_sidebar_item(&mut o,99,0); // no panic
        assert_eq!(o.len(),4);
    }
    #[test]
    fn wall_cursor_arrows_wrap_and_cross_pages() {
        // 24 pool, 6 cols: right/left wrap the ranked pool.
        assert_eq!(move_wall_cursor(0, 24, 6, 1, 0), 1);
        assert_eq!(move_wall_cursor(0, 24, 6, -1, 0), 23);
        assert_eq!(move_wall_cursor(23, 24, 6, 1, 0), 0);
        // Down/up move a visual row and wrap in-column.
        assert_eq!(move_wall_cursor(0, 24, 6, 0, 1), 6);
        assert_eq!(move_wall_cursor(18, 24, 6, 0, 1), 0);
        assert_eq!(move_wall_cursor(5, 24, 6, 0, -1), 23);
        assert_eq!(move_wall_cursor(23, 24, 6, 0, -1), 17);
        // Paged grids: 2x2 cursor crosses page 0 -> page 1 at 3->4,
        // 1-cell grid right/down both advance one coin.
        assert_eq!(move_wall_cursor(3, 24, 2, 1, 0), 4);
        assert_eq!(move_wall_cursor(3, 24, 2, 0, 1), 5);
        assert_eq!(move_wall_cursor(0, 24, 1, 0, 1), 1);
        assert_eq!(move_wall_cursor(9, 0, 6, 1, 0), 0);
    }
    #[test]
    fn wall_hover_cell_hit_test() {
        // 6x4 wall, cells 200x150, gap 8, origin (10, 20).
        let at = |x: f32, y: f32| wall_cell_at(x, y, 10.0, 20.0, 200.0, 150.0, 8.0, 6, 4, 0, 24);
        assert_eq!(at(10.0, 20.0), Some(0));
        assert_eq!(at(209.0, 169.0), Some(0));
        assert_eq!(at(218.0, 20.0), Some(1)); // second column
        assert_eq!(at(10.0, 178.0), Some(6)); // second row
        assert_eq!(at(214.0, 20.0), None); // column gap
        assert_eq!(at(10.0, 174.0), None); // row gap
        assert_eq!(at(9.0, 20.0), None); // left of wall
        assert_eq!(at(10.0, 700.0), None); // below wall
        // Paged grid: range offset applies, pool end excluded.
        assert_eq!(
            wall_cell_at(10.0, 20.0, 10.0, 20.0, 200.0, 150.0, 8.0, 2, 2, 8, 24),
            Some(8)
        );
        assert_eq!(
            wall_cell_at(218.0, 178.0, 10.0, 20.0, 200.0, 150.0, 8.0, 2, 2, 22, 24),
            None
        );
    }

    #[test]
    fn t_and_g_cycles_are_closed() {
        // T steps through every TF and clamps at 1d (2.9.13,
        // no wrap); Shift+T is the inverse step.
        let mut tf = TIMEFRAMES[0];
        for _ in 0..TIMEFRAMES.len() {
            tf = cycle_tf(tf, 1);
        }
        assert_eq!(tf, TIMEFRAMES[TIMEFRAMES.len() - 1]);
        assert_eq!(cycle_tf(cycle_tf("15m", 1), -1), "15m");
        // G cycles 24 -> 1 -> 2x2 -> 2x4 -> 24.
        assert_eq!(GridMode::Wall24.next(), GridMode::Single1);
        assert_eq!(GridMode::Single1.next(), GridMode::Grid2x2);
        assert_eq!(GridMode::Grid2x2.next(), GridMode::Grid2x4);
        assert_eq!(GridMode::Grid2x4.next(), GridMode::Wall24);
        assert_eq!(GridMode::Wall24.next().prev(), GridMode::Wall24);
    }

    #[test]
    fn function_first_then_second_letter_searches() {
        for c in ['l', 'm', 'p', 't', 'g', 'L', 'T', 'G'] {
            assert_eq!(classify_first_letter(c), LetterKeyOutcome::Pending(c));
        }
        assert_eq!(
            classify_first_letter('b'),
            LetterKeyOutcome::Search("b".into())
        );
        // Fast second letter cancels the function: LT searches LT.
        assert_eq!(
            resolve_pending_letter('l', Some('t'), 80),
            PendingLetterOutcome::Search("lt".into())
        );
        assert_eq!(
            resolve_pending_letter('t', Some('x'), LETTER_SEARCH_WINDOW_MS),
            PendingLetterOutcome::Search("tx".into())
        );
        // Lone function letter fires after the window; a late
        // second letter is a fresh key, not search.
        assert_eq!(
            resolve_pending_letter('g', None, LETTER_SEARCH_WINDOW_MS),
            PendingLetterOutcome::Wait
        );
        assert_eq!(
            resolve_pending_letter('g', None, LETTER_SEARCH_WINDOW_MS + 1),
            PendingLetterOutcome::Function('g')
        );
        assert_eq!(
            resolve_pending_letter('g', Some('b'), LETTER_SEARCH_WINDOW_MS + 1),
            PendingLetterOutcome::Function('g')
        );
    }

    #[test]
    fn esc_always_unwinds_one_layer() {
        // Picker beats focus beats page.
        assert_eq!(esc_action(Panel::Picker, true, false), EscAction::ClosePicker);
        assert_eq!(esc_action(Panel::None, true, false), EscAction::BlurFocus);
        assert_eq!(esc_action(Panel::None, false, false), EscAction::BackToWall);
        assert_eq!(esc_action(Panel::None, false, true), EscAction::None);
    }

    #[test]
    fn dock_anchor_right_side_and_monitor_pick() {
        let work = (1920.0, 0.0, 3840.0, 1040.0);
        // 660x515 dock, 30px margins, ppp 1: right edge
        // 3840-30-660=3150; bottom 1040-30-515=495.
        assert_eq!(dock_anchor_pos_exact(work, 660.0, 515.0, 2, 1.0, 1.0), (3150.0, 30.0));
        assert_eq!(dock_anchor_pos_exact(work, 660.0, 515.0, 5, 1.0, 1.0), (3150.0, 495.0));
        // Legacy left/centre values land right too.
        assert_eq!(dock_anchor_pos_exact(work, 660.0, 515.0, 0, 1.0, 1.0), (3150.0, 30.0));
        assert_eq!(dock_anchor_pos_exact(work, 660.0, 515.0, 3, 1.0, 1.0), (3150.0, 495.0));
        // Mixed DPI: target 1.5x. Physical x=3840-990-30
        // =2820, y=30; target-scale points 1880/20.
        assert_eq!(dock_anchor_pos_exact(work, 660.0, 515.0, 2, 1.5, 1.0), (1880.0, 20.0));
        // Bottom-right physical y=1040-773-30=237 (515*1.5
        // rounds 773); points 237/1.5=158.
        assert_eq!(dock_anchor_pos_exact(work, 660.0, 515.0, 5, 1.5, 1.0), (1880.0, 158.0));
        // Physical clamp: oversized dock pins to work left/top.
        assert_eq!(dock_anchor_phys((0.0, 0.0, 800.0, 600.0), 990, 773, 5, 1.5), (0, 0));
        let areas = vec![(0.0, 0.0, 1920.0, 1040.0), work];
        assert_eq!(pick_dock_monitor(&areas, "0,0,1920,1040"), Some(areas[0]));
        assert_eq!(pick_dock_monitor(&areas, ""), Some(work));
        assert_eq!(pick_dock_monitor(&areas, "9,9,9,9"), Some(work));
    }
}
