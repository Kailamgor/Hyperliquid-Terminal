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

/// Orderflow (2.10.27, cryexc-style Single): one executed
/// trade print. `buy` = taker bought (HL side "B"); false =
/// taker sold (side "A"). Notional = px*sz (USD).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TradePrint {
    pub ts: i64,
    pub px: f64,
    pub sz: f64,
    pub buy: bool,
    /// Source index (2.10.28): 0 BN, 1 OKX, 2 LIT, 3 HYPE.
    /// Heatmap bubbles edge-colour by source; footprint
    /// mixing sums notionals regardless of source.
    pub src: u8,
}

/// One aggregated order-book level (HL l2Book, ~20/side).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BookLevel {
    pub px: f64,
    pub sz: f64,
    pub n: u32,
}

/// Nice 1/2.5/5/10 bucket width near `raw` (footprint rows,
/// heatmap rows). BTC 1m range ~$400/18 rows -> $25.
pub fn nice_bucket(raw: f64) -> f64 {
    if !(raw > 0.0) || !raw.is_finite() {
        return 1.0;
    }
    let mag = 10f64.powf(raw.log10().floor());
    let r = raw / mag;
    let step = if r < 1.5 {
        1.0
    } else if r < 3.5 {
        2.5
    } else if r < 7.5 {
        5.0
    } else {
        10.0
    };
    step * mag
}

pub fn bucket_idx(px: f64, bucket: f64) -> i64 {
    if bucket <= 0.0 {
        return 0;
    }
    (px / bucket).floor() as i64
}

/// Footprint aggregation: (candle_open_ts, bucket) ->
/// (buy_notional, sell_notional). Candle open is floored
/// from trade time by tf; trades outside [from,to) dropped.
pub fn aggregate_footprint(
    trades: &[TradePrint],
    tf_ms: i64,
    bucket: f64,
    from_ts: i64,
    to_ts: i64,
) -> std::collections::BTreeMap<(i64, i64), (f64, f64)> {
    let mut out: std::collections::BTreeMap<(i64, i64), (f64, f64)> =
        std::collections::BTreeMap::new();
    if tf_ms <= 0 || bucket <= 0.0 {
        return out;
    }
    for t in trades {
        if t.ts < from_ts || t.ts >= to_ts || t.px <= 0.0 || t.sz <= 0.0 {
            continue;
        }
        let candle = t.ts - t.ts.rem_euclid(tf_ms);
        let e = out.entry((candle, bucket_idx(t.px, bucket))).or_insert((0.0, 0.0));
        if t.buy {
            e.0 += t.px * t.sz;
        } else {
            e.1 += t.px * t.sz;
        }
    }
    out
}

/// Signed notional label, cryexc style: +1.2M / -478K / +900.
pub fn fmt_delta(v: f64) -> String {
    let sign = if v < 0.0 { "-" } else { "+" };
    let a = v.abs();
    if a >= 1_000_000.0 {
        format!("{sign}{:.1}M", a / 1_000_000.0)
    } else if a >= 1_000.0 {
        format!("{sign}{:.0}K", a / 1_000.0)
    } else {
        format!("{sign}{:.0}", a)
    }
}

/// Log intensity 0..=1 for a cell/book quantity vs window max.
pub fn log_intensity(v: f64, max: f64) -> f32 {
    if v <= 0.0 || max <= 0.0 {
        return 0.0;
    }
    ((1.0 + v).ln() / (1.0 + max).ln()).clamp(0.0, 1.0) as f32
}

/// Footprint grid geometry (2.10.29): the single source
/// of truth for cell placement. Every cell rect is
/// derived from (column, absolute bucket index) only --
/// never from the data -- so cells cannot overlap, empty
/// buckets keep their row, and a price-range change
/// cannot shift a bucket to a different row identity:
/// bucket `idx` always means prices
/// `[idx*bucket, (idx+1)*bucket)`. Fixed gaps: 2px
/// horizontally (1px inset each side), 1px vertically.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FpGrid {
    pub left: f32,
    pub top: f32,
    pub col_w: f32,
    pub row_h: f32,
    pub top_idx: i64,
    pub bot_idx: i64,
    pub bucket: f64,
}
impl FpGrid {
    pub fn rows(&self) -> i64 {
        (self.top_idx - self.bot_idx + 1).max(1)
    }
    /// Cell rect (x, y, w, h) for column `col` and
    /// absolute bucket `idx`; None when outside the grid.
    pub fn cell_rect(&self, col: usize, idx: i64) -> Option<(f32, f32, f32, f32)> {
        if idx > self.top_idx || idx < self.bot_idx || self.col_w <= 2.0 || self.row_h <= 1.0 {
            return None;
        }
        let x = self.left + col as f32 * self.col_w + 1.0;
        let y = self.top + (self.top_idx - idx) as f32 * self.row_h + 0.5;
        Some((x, y, self.col_w - 2.0, self.row_h - 1.0))
    }
    /// Column centre x: stats rows and the wick spine
    /// share this, so they always align with the cells.
    pub fn col_center(&self, col: usize) -> f32 {
        self.left + col as f32 * self.col_w + self.col_w / 2.0
    }
    /// Column under pointer x (clamped to `cols`).
    pub fn col_at_x(&self, x: f32, cols: usize) -> Option<usize> {
        if cols == 0 || self.col_w <= 0.0 || x < self.left {
            return None;
        }
        let i = ((x - self.left) / self.col_w).floor() as usize;
        (i < cols).then_some(i)
    }
    /// Absolute bucket index under pointer y.
    pub fn bucket_at_y(&self, y: f32) -> Option<i64> {
        if self.row_h <= 0.0 || y < self.top {
            return None;
        }
        let r = ((y - self.top) / self.row_h).floor() as i64;
        let idx = self.top_idx - r;
        (idx >= self.bot_idx).then_some(idx)
    }
    /// Price range [lo, hi) a bucket index stands for;
    /// the axis label and hover readout both use this.
    pub fn bucket_range(&self, idx: i64) -> (f64, f64) {
        (idx as f64 * self.bucket, (idx + 1) as f64 * self.bucket)
    }
    /// Y of a price inside its bucket row, proportional
    /// within the row (wick endpoints); clamped to grid.
    pub fn y_of_price(&self, px: f64) -> f32 {
        let idx = bucket_idx(px, self.bucket).clamp(self.bot_idx, self.top_idx);
        let (lo, _hi) = self.bucket_range(idx);
        let frac = if self.bucket > 0.0 {
            ((px - lo) / self.bucket).clamp(0.0, 1.0) as f32
        } else {
            0.5
        };
        self.top + (self.top_idx - idx) as f32 * self.row_h + (1.0 - frac) * self.row_h
    }
}

/// Purple big-block threshold (2.10.29): a footprint
/// cell whose total traded notional (buy+sell) reaches
/// 8x the median non-empty cell total in the visible
/// window is drawn as a purple block labelled with its
/// notional. Adaptive (no absolute dollar floor, so it
/// scales across coins); UNCALIBRATED heuristic -- it
/// marks large traded clusters only, never spoofing or
/// iceberg intent. Returns f64::INFINITY when there are
/// too few cells to judge (<8), so nothing is marked.
pub fn big_block_threshold(cell_totals: &[f64]) -> f64 {
    let mut v: Vec<f64> = cell_totals.iter().copied().filter(|t| *t > 0.0).collect();
    if v.len() < 8 {
        return f64::INFINITY;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = v[v.len() / 2];
    if median <= 0.0 {
        return f64::INFINITY;
    }
    median * 8.0
}

pub fn is_big_block(cell_total: f64, threshold: f64) -> bool {
    cell_total > 0.0 && cell_total >= threshold
}

/// Unsigned notional label for purple blocks: 11M / 478K.
pub fn fmt_notional(v: f64) -> String {
    let a = v.abs();
    if a >= 1_000_000.0 {
        let m = a / 1_000_000.0;
        if m >= 100.0 {
            format!("{m:.0}M")
        } else {
            format!("{m:.1}M")
        }
    } else if a >= 1_000.0 {
        format!("{:.0}K", a / 1_000.0)
    } else {
        format!("{a:.0}")
    }
}

/// Heatmap cell alpha (2.10.29): log intensity with a
/// hard cap so dense book columns stay a translucent
/// narrow band on the dark ground instead of fusing
/// into a solid red/green wall (2.10.28 screenshot).
/// User opacity still scales it via of_alpha.
/// Heatmap intensity (2.10.29): sqrt of the value/max
/// ratio. Log intensity saturates near 0.9 for ordinary
/// book buckets (ln(50k)/ln(130k)), which fused the
/// whole band into a solid wall; sqrt keeps mid-book
/// buckets visibly fainter than the largest wall.
pub fn heat_intensity(v: f64, max: f64) -> f32 {
    if v <= 0.0 || max <= 0.0 {
        return 0.0;
    }
    ((v / max).sqrt()).clamp(0.0, 1.0) as f32
}

pub fn heat_alpha(inten: f32, pct: u8) -> u8 {
    let i = inten.clamp(0.0, 1.0);
    // Cubic falloff: only near-max buckets approach
    // the cap; the dense mid-book stays faint so the
    // band reads narrow on black, not a solid wall.
    of_alpha((10.0 + 118.0 * i * i * i).min(128.0) as u8, pct)
}

/// Footprint cell alpha (2.10.29): strong but never
/// fully opaque, so the grid ground/gaps stay visible
/// between cells at any user opacity.
pub fn fp_cell_alpha(inten: f32, pct: u8) -> u8 {
    let i = inten.clamp(0.0, 1.0);
    of_alpha((52.0 + 183.0 * i).min(235.0) as u8, pct)
}

/// Bid share of top-N book notional, 0..=1 (DOM imbalance).
pub fn book_imbalance(bids: &[BookLevel], asks: &[BookLevel]) -> f64 {
    let b: f64 = bids.iter().map(|l| l.px * l.sz).sum();
    let a: f64 = asks.iter().map(|l| l.px * l.sz).sum();
    if b + a <= 0.0 {
        0.5
    } else {
        b / (b + a)
    }
}

/// Multi-source orderflow (2.10.28, Data page): the user
/// picks any mix of BN (Binance Futures) / OKX / LIT
/// (Lighter) / HYPE (Hyperliquid), default HYPE only, at
/// least one always on. Mixing rule (Sigma): footprint
/// delta sums trade notionals across enabled sources into
/// the same candle/bucket cells; DOM merges books by
/// price bucket (quantities add, each venue's own prices,
/// no basis correction); heatmap samples the merged book
/// and shows every enabled source's bubbles. A single
/// enabled source behaves exactly like 2.10.27.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfSource {
    Bn,
    Okx,
    Lit,
    Hype,
}
impl OfSource {
    pub const ALL: [OfSource; 4] = [OfSource::Bn, OfSource::Okx, OfSource::Lit, OfSource::Hype];
    pub fn index(self) -> usize {
        match self {
            OfSource::Bn => 0,
            OfSource::Okx => 1,
            OfSource::Lit => 2,
            OfSource::Hype => 3,
        }
    }
    pub fn from_index(i: usize) -> OfSource {
        OfSource::ALL[i.min(3)]
    }
    pub fn label(self) -> &'static str {
        match self {
            OfSource::Bn => "BN",
            OfSource::Okx => "OKX",
            OfSource::Lit => "LIT",
            OfSource::Hype => "HYPE",
        }
    }
    /// Honest depth coverage per venue, shown on panels.
    /// Short depth form for multi-source panel titles.
    pub fn depth_label_compact(self, zh: bool) -> &'static str {
        match (self, zh) {
            (OfSource::Bn, _) => "BN20",
            (OfSource::Okx, _) => "OKX5",
            (OfSource::Lit, true) => "LIT全",
            (OfSource::Lit, false) => "LIT-full",
            (OfSource::Hype, _) => "HL~20",
        }
    }

    pub fn depth_label(self, zh: bool) -> &'static str {
        match (self, zh) {
            (OfSource::Bn, true) => "BN20檔",
            (OfSource::Bn, false) => "BN20",
            (OfSource::Okx, true) => "OKX5檔",
            (OfSource::Okx, false) => "OKX5",
            (OfSource::Lit, true) => "LIT全簿",
            (OfSource::Lit, false) => "LIT-full",
            (OfSource::Hype, true) => "HL~20檔",
            (OfSource::Hype, false) => "HL~20",
        }
    }
}

/// Toggle one source in the enabled mask. Returns None
/// when the toggle would switch the last enabled source
/// off (at-least-one rule; the UI shows a notice instead).
pub fn toggle_of_source(mask: [bool; 4], idx: usize) -> Option<[bool; 4]> {
    if idx >= 4 {
        return None;
    }
    let mut next = mask;
    next[idx] = !next[idx];
    if next.iter().all(|on| !*on) {
        None
    } else {
        Some(next)
    }
}

/// Panel title source combination: "HYPE" alone, or
/// "Σ BN+HYPE" for a mix (chip order BN/OKX/LIT/HYPE).
pub fn of_source_combo_label(mask: [bool; 4]) -> String {
    let on: Vec<&str> = OfSource::ALL
        .iter()
        .filter(|s| mask[s.index()])
        .map(|s| s.label())
        .collect();
    match on.len() {
        0 => "—".to_string(),
        1 => on[0].to_string(),
        _ => format!("Σ {}", on.join("+")),
    }
}

/// Red/green opacity (2.10.28): user slider 20..=100%,
/// default 85 (denser than 2.10.27's baked alphas).
pub fn clamp_of_alpha_pct(pct: i64) -> u8 {
    pct.clamp(20, 100) as u8
}

/// Scale a baked panel alpha by the user opacity percent.
/// Text never goes through here (stays readable).
pub fn of_alpha(base: u8, pct: u8) -> u8 {
    let pct = clamp_of_alpha_pct(pct as i64) as u32;
    ((base as u32 * pct + 50) / 100).min(255) as u8
}

/// Base symbol for external venues: strip the dex prefix
/// ("xyz:NVDA" -> "NVDA"), uppercase, alphanumerics only.
pub fn of_base_symbol(coin: &str) -> String {
    let tail = coin.rsplit(':').next().unwrap_or(coin);
    tail.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_uppercase()
}

/// Binance Futures stream symbol: lowercase + "usdt".
pub fn bn_symbol(coin: &str) -> String {
    format!("{}usdt", of_base_symbol(coin).to_ascii_lowercase())
}

/// Binance USD-M routed stream paths (2026 routing
/// upgrade, 2.10.30 fix): aggTrade lives on /market,
/// depth20 on /public. The legacy combined /stream
/// path only delivers /public data since 2026-04-23 --
/// connected, depth flowing, trades silently never
/// arriving (chip live, trade count stuck at 0).
/// Mixed streams need two connections; ws.rs runs one
/// thread per route and aggregates the chip status.
/// Returns (market_path, public_path).
pub fn bn_stream_paths(coin: &str) -> (String, String) {
    let sym = bn_symbol(coin);
    (
        format!("/market/stream?streams={sym}@aggTrade"),
        format!("/public/stream?streams={sym}@depth20@100ms"),
    )
}

/// Parse an HTTPS_PROXY value for the WS CONNECT tunnel
/// (2.10.30: REST already honoured the proxy, WS did
/// not, so on proxied networks every source chip was
/// down while the wall loaded). Returns
/// (proxy_host_port, Option<user:pass>); credentials are
/// only ever sent to the proxy, never logged.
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

/// Short down-reason category for a source chip face
/// the full note stays in the tooltip, the chip shows
/// the category so "down" is never unexplained.
pub fn of_down_reason(note: &str, zh: bool) -> String {
    let n = note.to_ascii_lowercase();
    let pick = |z: &str, e: &str| if zh { z.to_string() } else { e.to_string() };
    if n.contains("451") || n.contains("restricted") {
        pick("地區封鎖", "geo-block")
    } else if n.contains("no such market") {
        pick("無此市場", "no market")
    } else if n.contains("nonce") {
        pick("重同步", "resync")
    } else if n.contains("403") {
        pick("被拒403", "403")
    } else if n.contains("timed out") || n.contains("timeout") || n.contains("idle") {
        pick("逾時", "timeout")
    } else if n.contains("handshake") {
        pick("握手失敗", "handshake")
    } else if n.is_empty() {
        pick("斷線", "down")
    } else {
        pick("斷線重連", "retrying")
    }
}

/// OKX swap instrument id: "<SYM>-USDT-SWAP".
pub fn okx_inst_id(coin: &str) -> String {
    format!("{}-USDT-SWAP", of_base_symbol(coin))
}

/// OKX contract value (coin per contract) for the common
/// symbols. OKX trade/book `sz` counts contracts, so
/// notional = px * sz * ctVal. Unknown symbols use 1 --
/// an approximation, labelled as such in the plan/README,
/// never presented as exact.
pub fn okx_ct_val(coin: &str) -> f64 {
    match of_base_symbol(coin).as_str() {
        "BTC" => 0.01,
        "ETH" => 0.1,
        "SOL" => 1.0,
        _ => 1.0,
    }
}

/// Merge several venues' books into price buckets:
/// quantities (and order counts) add inside a bucket,
/// bucket price = bucket floor. Bids sorted descending,
/// asks ascending. Single-source DOM skips this so it
/// stays byte-identical to 2.10.27.
pub fn merge_books_bucket(
    books: &[(&[BookLevel], &[BookLevel])],
    bucket: f64,
) -> (Vec<BookLevel>, Vec<BookLevel>) {
    let mut bids: std::collections::BTreeMap<i64, (f64, u32)> = std::collections::BTreeMap::new();
    let mut asks: std::collections::BTreeMap<i64, (f64, u32)> = std::collections::BTreeMap::new();
    if bucket <= 0.0 {
        return (Vec::new(), Vec::new());
    }
    for (b, a) in books {
        for l in *b {
            if l.px > 0.0 && l.sz > 0.0 {
                let e = bids.entry(bucket_idx(l.px, bucket)).or_default();
                e.0 += l.sz;
                e.1 += l.n;
            }
        }
        for l in *a {
            if l.px > 0.0 && l.sz > 0.0 {
                let e = asks.entry(bucket_idx(l.px, bucket)).or_default();
                e.0 += l.sz;
                e.1 += l.n;
            }
        }
    }
    let to_levels = |m: std::collections::BTreeMap<i64, (f64, u32)>, desc: bool| {
        let mut v: Vec<BookLevel> = m
            .into_iter()
            .map(|(idx, (sz, n))| BookLevel { px: idx as f64 * bucket, sz, n })
            .collect();
        v.sort_by(|x, y| {
            if desc {
                y.px.partial_cmp(&x.px).unwrap_or(std::cmp::Ordering::Equal)
            } else {
                x.px.partial_cmp(&y.px).unwrap_or(std::cmp::Ordering::Equal)
            }
        });
        v
    };
    (to_levels(bids, true), to_levels(asks, false))
}

/// One parsed external-venue event.
#[derive(Clone, Debug, PartialEq)]
pub enum OfEvent {
    Book { bids: Vec<BookLevel>, asks: Vec<BookLevel>, ts: i64 },
    Trades(Vec<TradePrint>),
}

fn json_f64(v: &serde_json::Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))
}
fn json_i64(v: &serde_json::Value) -> Option<i64> {
    v.as_i64()
        .or_else(|| v.as_f64().map(|f| f as i64))
        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
}

/// Binance Futures combined-stream message:
/// aggTrade (m=true means the buyer was maker, so the
/// taker sold) and depth20 partial book. `now_ms` stamps
/// depth (the payload carries no event time we trust).
pub fn parse_bn_message(text: &str, now_ms: i64) -> Option<OfEvent> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let d = v.get("data").unwrap_or(&v);
    match d.get("e").and_then(|e| e.as_str()) {
        Some("aggTrade") => {
            let px = json_f64(d.get("p")?)?;
            let sz = json_f64(d.get("q")?)?;
            let ts = d.get("T").and_then(json_i64).unwrap_or(now_ms);
            let maker_buy = d.get("m").and_then(|m| m.as_bool()).unwrap_or(false);
            if px <= 0.0 || sz <= 0.0 {
                return None;
            }
            Some(OfEvent::Trades(vec![TradePrint {
                ts,
                px,
                sz,
                buy: !maker_buy,
                src: OfSource::Bn.index() as u8,
            }]))
        }
        _ => {
            // depth20: {"lastUpdateId":..,"bids":[[px,qty]..],"asks":[..]}
            let side = |k: &str| -> Vec<BookLevel> {
                d.get(k)
                    .and_then(|a| a.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|l| {
                                let pair = l.as_array()?;
                                Some(BookLevel {
                                    px: json_f64(pair.first()?)?,
                                    sz: json_f64(pair.get(1)?)?,
                                    n: 0,
                                })
                            })
                            .filter(|l| l.px > 0.0 && l.sz > 0.0)
                            .collect()
                    })
                    .unwrap_or_default()
            };
            let (bids, asks) = (side("bids"), side("asks"));
            if bids.is_empty() || asks.is_empty() {
                None
            } else {
                Some(OfEvent::Book { bids, asks, ts: now_ms })
            }
        }
    }
}

/// OKX public WS message: books5 (5 levels/side, rows
/// [px, szContracts, _, orderCount]) and trades
/// (side buy/sell, sz in contracts -> coin via ctVal).
pub fn parse_okx_message(text: &str, coin: &str) -> Option<OfEvent> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let channel = v.get("arg")?.get("channel")?.as_str()?;
    let data = v.get("data")?.as_array()?;
    let ct = okx_ct_val(coin);
    match channel {
        "books5" | "books" => {
            let d = data.first()?;
            let ts = d.get("ts").and_then(json_i64).unwrap_or(0);
            let side = |k: &str| -> Vec<BookLevel> {
                d.get(k)
                    .and_then(|a| a.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|l| {
                                let row = l.as_array()?;
                                Some(BookLevel {
                                    px: json_f64(row.first()?)?,
                                    sz: json_f64(row.get(1)?)? * ct,
                                    n: row
                                        .get(3)
                                        .and_then(json_i64)
                                        .unwrap_or(0)
                                        .max(0) as u32,
                                })
                            })
                            .filter(|l| l.px > 0.0 && l.sz > 0.0)
                            .collect()
                    })
                    .unwrap_or_default()
            };
            let (bids, asks) = (side("bids"), side("asks"));
            if bids.is_empty() || asks.is_empty() {
                None
            } else {
                Some(OfEvent::Book { bids, asks, ts })
            }
        }
        "trades" => {
            let trades: Vec<TradePrint> = data
                .iter()
                .filter_map(|t| {
                    let px = json_f64(t.get("px")?)?;
                    let sz = json_f64(t.get("sz")?)? * ct;
                    if px <= 0.0 || sz <= 0.0 {
                        return None;
                    }
                    Some(TradePrint {
                        ts: t.get("ts").and_then(json_i64).unwrap_or(0),
                        px,
                        sz,
                        buy: t.get("side").and_then(|s| s.as_str()) == Some("buy"),
                        src: OfSource::Okx.index() as u8,
                    })
                })
                .collect();
            if trades.is_empty() {
                None
            } else {
                Some(OfEvent::Trades(trades))
            }
        }
        _ => None,
    }
}

/// Lighter market lookup from GET /api/v1/orderBooks:
/// tolerant to wrapper shape (bare array, or an object
/// holding the array under order_books/data/markets) and
/// to field names (symbol/name, market_id/marketId/id).
/// Unknown shapes return None -- the UI then says the
/// market was not found instead of guessing an id.
pub fn lit_market_id(body: &str, coin: &str) -> Option<i64> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let want = of_base_symbol(coin);
    // {"BTC": 1, ...} map shape.
    if let Some(obj) = v.as_object() {
        for (k, val) in obj {
            if of_base_symbol(k) == want {
                if let Some(id) = json_i64(val) {
                    return Some(id);
                }
            }
        }
    }
    let arr: &Vec<serde_json::Value> = match v.as_array() {
        Some(a) => a,
        None => ["order_books", "orderBooks", "data", "markets", "result"]
            .iter()
            .find_map(|k| v.get(k).and_then(|x| x.as_array()))?,
    };
    for entry in arr {
        let sym = ["symbol", "name", "market", "ticker"]
            .iter()
            .find_map(|k| entry.get(k).and_then(|x| x.as_str()));
        if let Some(sym) = sym {
            if of_base_symbol(sym) == want {
                return ["market_id", "marketId", "id"]
                    .iter()
                    .find_map(|k| entry.get(k).and_then(json_i64));
            }
        }
    }
    None
}

/// Lighter book message, tolerant parse: snapshot on
/// subscribe, deltas after (size 0 removes a level).
/// Returns (is_snapshot, bids, asks, nonce, begin_nonce);
/// levels keep zero-size rows so delta removal works.
pub fn parse_lit_book(
    text: &str,
) -> Option<(bool, Vec<BookLevel>, Vec<BookLevel>, Option<i64>, Option<i64>)> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let channel = v.get("channel").and_then(|c| c.as_str()).unwrap_or("");
    let typ = v.get("type").and_then(|t| t.as_str()).unwrap_or("");
    if !channel.starts_with("order_book") && !typ.contains("order_book") {
        return None;
    }
    // Book object: top level, or nested order_book/data.
    let book = [Some(&v), v.get("order_book"), v.get("data")]
        .into_iter()
        .flatten()
        .find(|o| o.get("bids").is_some() && o.get("asks").is_some())?;
    let side = |k: &str| -> Vec<BookLevel> {
        book.get(k)
            .and_then(|a| a.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|l| {
                        if let Some(row) = l.as_array() {
                            Some(BookLevel {
                                px: json_f64(row.first()?)?,
                                sz: json_f64(row.get(1)?)?,
                                n: 0,
                            })
                        } else {
                            Some(BookLevel {
                                px: json_f64(l.get("price").or_else(|| l.get("px"))?)?,
                                sz: json_f64(l.get("size").or_else(|| l.get("sz"))?)?,
                                n: 0,
                            })
                        }
                    })
                    .filter(|l| l.px > 0.0 && l.sz >= 0.0)
                    .collect()
            })
            .unwrap_or_default()
    };
    let nonce = book
        .get("nonce")
        .and_then(json_i64)
        .or_else(|| v.get("nonce").and_then(json_i64));
    let begin = book
        .get("begin_nonce")
        .and_then(json_i64)
        .or_else(|| v.get("begin_nonce").and_then(json_i64));
    let snapshot = typ.contains("subscribed") || begin.is_none();
    Some((snapshot, side("bids"), side("asks"), nonce, begin))
}

/// Lighter trade message, tolerant parse. Taker side:
/// is_maker_ask=true means the maker was the ask, so the
/// taker bought. A plain side field wins when present.
/// Timestamps may be seconds or milliseconds.
pub fn parse_lit_trades(text: &str, now_ms: i64) -> Option<Vec<TradePrint>> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let channel = v.get("channel").and_then(|c| c.as_str()).unwrap_or("");
    let typ = v.get("type").and_then(|t| t.as_str()).unwrap_or("");
    if !channel.starts_with("trade") && !typ.contains("trade") {
        return None;
    }
    let arr = ["trades", "trade", "data"]
        .iter()
        .find_map(|k| v.get(k).and_then(|x| x.as_array()))?;
    let trades: Vec<TradePrint> = arr
        .iter()
        .filter_map(|t| {
            let px = json_f64(t.get("price").or_else(|| t.get("px"))?)?;
            let sz = json_f64(
                t.get("size")
                    .or_else(|| t.get("sz"))
                    .or_else(|| t.get("amount"))?,
            )?;
            if px <= 0.0 || sz <= 0.0 {
                return None;
            }
            let raw_ts = ["timestamp", "time", "ts", "created_at"]
                .iter()
                .find_map(|k| t.get(k).and_then(json_i64))
                .unwrap_or(now_ms);
            let ts = if raw_ts > 0 && raw_ts < 10_000_000_000 {
                raw_ts * 1000
            } else {
                raw_ts
            };
            let buy = if let Some(side) = t.get("side").and_then(|s| s.as_str()) {
                side.eq_ignore_ascii_case("buy") || side == "B"
            } else if let Some(maker_ask) = ["is_maker_ask", "maker_is_ask", "is_ask_maker"]
                .iter()
                .find_map(|k| t.get(k).and_then(|x| x.as_bool()))
            {
                maker_ask
            } else {
                return None; // no side info: skip, never guess
            };
            Some(TradePrint { ts, px, sz, buy, src: OfSource::Lit.index() as u8 })
        })
        .collect();
    if trades.is_empty() {
        None
    } else {
        Some(trades)
    }
}

/// Stateful Lighter book: snapshot replaces, deltas apply
/// (size 0 removes). A begin_nonce gap means we missed a
/// delta -- caller reconnects for a fresh snapshot rather
/// than showing a silently wrong book.
#[derive(Clone, Debug, Default)]
pub struct LitBook {
    pub bids: std::collections::BTreeMap<u64, (f64, f64)>,
    pub asks: std::collections::BTreeMap<u64, (f64, f64)>,
    pub nonce: Option<i64>,
}
impl LitBook {
    pub fn apply_snapshot(&mut self, bids: &[BookLevel], asks: &[BookLevel], nonce: Option<i64>) {
        self.bids.clear();
        self.asks.clear();
        for l in bids {
            if l.sz > 0.0 {
                self.bids.insert(l.px.to_bits(), (l.px, l.sz));
            }
        }
        for l in asks {
            if l.sz > 0.0 {
                self.asks.insert(l.px.to_bits(), (l.px, l.sz));
            }
        }
        self.nonce = nonce;
    }
    /// False = nonce gap, resync needed.
    pub fn apply_delta(
        &mut self,
        bids: &[BookLevel],
        asks: &[BookLevel],
        nonce: Option<i64>,
        begin_nonce: Option<i64>,
    ) -> bool {
        if let (Some(have), Some(begin)) = (self.nonce, begin_nonce) {
            if begin != have {
                return false;
            }
        }
        for l in bids {
            if l.sz > 0.0 {
                self.bids.insert(l.px.to_bits(), (l.px, l.sz));
            } else {
                self.bids.remove(&l.px.to_bits());
            }
        }
        for l in asks {
            if l.sz > 0.0 {
                self.asks.insert(l.px.to_bits(), (l.px, l.sz));
            } else {
                self.asks.remove(&l.px.to_bits());
            }
        }
        if nonce.is_some() {
            self.nonce = nonce;
        }
        true
    }
    /// Top `n` levels per side, best first.
    pub fn levels(&self, n: usize) -> (Vec<BookLevel>, Vec<BookLevel>) {
        let mut bids: Vec<BookLevel> = self
            .bids
            .values()
            .map(|(px, sz)| BookLevel { px: *px, sz: *sz, n: 0 })
            .collect();
        bids.sort_by(|a, b| b.px.partial_cmp(&a.px).unwrap_or(std::cmp::Ordering::Equal));
        bids.truncate(n);
        let mut asks: Vec<BookLevel> = self
            .asks
            .values()
            .map(|(px, sz)| BookLevel { px: *px, sz: *sz, n: 0 })
            .collect();
        asks.sort_by(|a, b| a.px.partial_cmp(&b.px).unwrap_or(std::cmp::Ordering::Equal));
        asks.truncate(n);
        (bids, asks)
    }
}

/// Data-page card modules (2.10.31 six cards; 2.10.32
/// hover strip). The trio (Footprint / Heatmap / DOM)
/// always owns the full Data-page height: the six cards
/// no longer sit in the layout or shrink the trio. They
/// live in a bottom strip split into six equal cells
/// (Yip: "卡片類 懸浮 把空間讓出來 給 三件套" +
/// "下面6個 分6格 鼠標懸浮show"); hovering a cell
/// floats that card above the strip as an overlay.
/// All six cards are always present -- there is no
/// on/off mask, no trio preset and no density any more
/// (2.10.31 controls removed, not kept as dead code).
/// The only customisation left is the cell order
/// (card-header chevrons swap neighbours, ends stop),
/// persisted as data_card_order. The old 2.10.31 DB
/// keys data_cards / data_card_density are simply not
/// read any more: stale values can neither hide a cell
/// nor break the strip. A bad order value falls back
/// to the default order, never to a broken strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataCard {
    Liq,
    Cvd,
    Oi,
    Trades,
    Screener,
    Funding,
}
impl DataCard {
    pub const ALL: [DataCard; 6] = [
        DataCard::Liq,
        DataCard::Cvd,
        DataCard::Oi,
        DataCard::Trades,
        DataCard::Screener,
        DataCard::Funding,
    ];
    pub fn index(self) -> usize {
        match self {
            DataCard::Liq => 0,
            DataCard::Cvd => 1,
            DataCard::Oi => 2,
            DataCard::Trades => 3,
            DataCard::Screener => 4,
            DataCard::Funding => 5,
        }
    }
    pub fn from_index(i: usize) -> DataCard {
        DataCard::ALL[i.min(5)]
    }
    pub fn key(self) -> &'static str {
        match self {
            DataCard::Liq => "liq",
            DataCard::Cvd => "cvd",
            DataCard::Oi => "oi",
            DataCard::Trades => "trades",
            DataCard::Screener => "screener",
            DataCard::Funding => "funding",
        }
    }
    pub fn from_key(s: &str) -> Option<DataCard> {
        match s.trim().to_ascii_lowercase().as_str() {
            "liq" | "liquidations" | "liquidation" => Some(DataCard::Liq),
            "cvd" => Some(DataCard::Cvd),
            "oi" => Some(DataCard::Oi),
            "trades" | "trade" => Some(DataCard::Trades),
            "screener" | "screen" => Some(DataCard::Screener),
            "funding" | "funding_arb" => Some(DataCard::Funding),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DataCardLayout {
    /// Strip order as card indices, always a
    /// permutation of 0..6 (parse enforces it).
    pub order: [usize; 6],
}
impl Default for DataCardLayout {
    fn default() -> Self {
        DataCardLayout { order: [0, 1, 2, 3, 4, 5] }
    }
}
impl DataCardLayout {
    /// Parse the persisted order. Strict: anything that
    /// is not a full permutation of the six cards
    /// (missing / duplicate / short / unknown -- e.g. a
    /// stale or hand-edited DB value) falls back to the
    /// default order.
    pub fn parse_order(s: Option<&str>) -> [usize; 6] {
        let default = [0, 1, 2, 3, 4, 5];
        let Some(s) = s else { return default };
        let mut order = [0usize; 6];
        let mut seen = [false; 6];
        let parts: Vec<&str> = s.split(',').collect();
        if parts.len() != 6 {
            return default;
        }
        for (i, part) in parts.iter().enumerate() {
            let idx = match DataCard::from_key(part) {
                Some(c) => c.index(),
                None => match part.trim().parse::<usize>() {
                    Ok(n) if n < 6 => n,
                    _ => return default,
                },
            };
            if seen[idx] {
                return default;
            }
            seen[idx] = true;
            order[i] = idx;
        }
        order
    }
    pub fn order_key(order: [usize; 6]) -> String {
        order
            .iter()
            .map(|i| DataCard::from_index(*i).key())
            .collect::<Vec<_>>()
            .join(",")
    }
    pub fn from_db(order: Option<&str>) -> Self {
        DataCardLayout { order: Self::parse_order(order) }
    }
    /// The six strip cards left to right, in the user's
    /// order. Always all six (2.10.32: no on/off mask).
    pub fn strip_cards(&self) -> [DataCard; 6] {
        self.order.map(DataCard::from_index)
    }
    /// Move a card one strip cell left/right (floating
    /// card-header chevrons): swap with the neighbouring
    /// cell, ends stop (no wrap). Returns true when the
    /// order changed (caller persists it).
    pub fn move_card(&mut self, card: DataCard, dir: i32) -> bool {
        let Some(pos) = self.order.iter().position(|i| *i == card.index()) else {
            return false;
        };
        let next = pos as i32 + dir.signum();
        if next < 0 || next as usize >= 6 {
            return false;
        }
        self.order.swap(pos, next as usize);
        true
    }
}

/// Bottom card strip geometry (2.10.32): six equal
/// cells across `strip` (x, y, w, h) with `gap` between
/// them. Pixel-derived: cell width is whatever remains
/// after the gaps, split six ways; the last cell's
/// right edge lands exactly on the strip's right edge.
pub fn card_strip_cells(strip: (f32, f32, f32, f32), gap: f32) -> [(f32, f32, f32, f32); 6] {
    let (x, y, w, h) = strip;
    let cell_w = ((w - gap * 5.0) / 6.0).max(0.0);
    let mut cells = [(0.0, 0.0, 0.0, 0.0); 6];
    for (i, cell) in cells.iter_mut().enumerate() {
        *cell = (x + i as f32 * (cell_w + gap), y, cell_w, h);
    }
    cells
}

/// Floating hover-card rect (2.10.32): sized to stay
/// readable (about the old in-layout card, never
/// full-screen), centred on the hovered strip `cell`,
/// clamped inside `bounds` (the Data-page area) so the
/// leftmost/rightmost cells never push it off-screen,
/// and sitting ABOVE the strip with `gap` clearance so
/// the strip itself stays hoverable underneath. It
/// overlays the trio's lower half by design (hover
/// means float); it never moves the layout.
pub fn card_float_rect(
    cell: (f32, f32, f32, f32),
    strip_top: f32,
    bounds: (f32, f32, f32, f32),
    gap: f32,
) -> (f32, f32, f32, f32) {
    let (bx, by, bw, bh) = bounds;
    let w = (bw * 0.38).clamp(400.0, 580.0).min((bw - 16.0).max(120.0));
    // Height: readable list/sparkline room, capped so
    // the card top never leaves the bounds.
    let max_h = (strip_top - gap - by).max(120.0);
    let h = (bh * 0.55).clamp(280.0, 400.0).min(max_h);
    let cell_cx = cell.0 + cell.2 / 2.0;
    let x = (cell_cx - w / 2.0).clamp(bx, (bx + bw - w).max(bx));
    let y = (strip_top - gap - h).max(by);
    (x, y, w, h)
}

/// Hover open/switch/close state for the card strip
/// (2.10.32). Pure state machine so the feel is unit
/// tested, not eyeballed:
/// - entering a cell opens its card after a short
///   dwell (90ms) so sweeping across the strip does
///   not flash cards, but never feels laggy;
/// - once open, moving to another cell switches
///   instantly (no second dwell);
/// - moving from the cell up into the floating card
///   itself (or the bridge gap between them) keeps it
///   open -- the caller reports that as `in_float`;
/// - leaving strip + float closes after a 150ms grace
///   so a slightly-off pointer path does not flicker;
/// - `blocked` (picker / header menu / cheatsheet /
///   dropdown / context menu open) closes immediately
///   and never opens: floating layers are mutually
///   exclusive, the strip must not pop cards under a
///   menu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardHover {
    pub open: Option<DataCard>,
    candidate: Option<DataCard>,
    candidate_since: f64,
    last_inside: f64,
}
impl Default for CardHover {
    fn default() -> Self {
        CardHover { open: None, candidate: None, candidate_since: 0.0, last_inside: 0.0 }
    }
}
pub const CARD_HOVER_DWELL_SECS: f64 = 0.09;
pub const CARD_HOVER_CLOSE_GRACE_SECS: f64 = 0.15;
impl CardHover {
    /// Advance the state machine. `cell` = card whose
    /// strip cell the pointer is in (None = not on the
    /// strip); `in_float` = pointer inside the open
    /// card or the bridge between card and strip;
    /// `now` = egui input time (seconds). Returns the
    /// card to show this frame.
    pub fn update(
        &mut self,
        cell: Option<DataCard>,
        in_float: bool,
        blocked: bool,
        now: f64,
    ) -> Option<DataCard> {
        if blocked {
            self.open = None;
            self.candidate = None;
            return None;
        }
        if let Some(card) = cell {
            self.last_inside = now;
            if self.open.is_some() {
                // Already open: switch instantly.
                self.open = Some(card);
                self.candidate = None;
            } else if self.candidate == Some(card) {
                if now - self.candidate_since >= CARD_HOVER_DWELL_SECS {
                    self.open = Some(card);
                    self.candidate = None;
                }
            } else {
                self.candidate = Some(card);
                self.candidate_since = now;
            }
            return self.open;
        }
        // Pointer off the strip.
        self.candidate = None;
        if self.open.is_some() {
            if in_float {
                self.last_inside = now;
            } else if now - self.last_inside > CARD_HOVER_CLOSE_GRACE_SECS {
                self.open = None;
            }
        }
        self.open
    }
    /// Seconds until the next state change needs a
    /// repaint (dwell completing / grace expiring), so
    /// the UI can schedule exactly one wake-up instead
    /// of spinning. None = no pending transition.
    pub fn pending_in(&self, now: f64) -> Option<f64> {
        if self.open.is_none() && self.candidate.is_some() {
            return Some((self.candidate_since + CARD_HOVER_DWELL_SECS - now).max(0.0));
        }
        if self.open.is_some() {
            // Grace may be running; wake once to close
            // if the pointer really left. Harmless if
            // the pointer is still inside (update keeps
            // last_inside fresh and this just re-arms).
            return Some((self.last_inside + CARD_HOVER_CLOSE_GRACE_SECS - now).max(0.0));
        }
        None
    }
    pub fn close(&mut self) {
        self.open = None;
        self.candidate = None;
    }
}

/// CVD (cumulative volume delta) over merged trades:
/// signed notional summed in time order, bucketed for
/// the sparkline. Positive = taker buys dominate.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CvdSummary {
    pub cum: f64,
    pub buy_notional: f64,
    pub sell_notional: f64,
    pub n: usize,
}
pub fn cvd_summary(trades: &[TradePrint]) -> CvdSummary {
    let mut s = CvdSummary::default();
    for t in trades {
        if t.px <= 0.0 || t.sz <= 0.0 {
            continue;
        }
        let notional = t.px * t.sz;
        if t.buy {
            s.buy_notional += notional;
            s.cum += notional;
        } else {
            s.sell_notional += notional;
            s.cum -= notional;
        }
        s.n += 1;
    }
    s
}
/// Bucketed cumulative-delta line: (bucket start ms,
/// cum at bucket end), starting from a 0 point at the
/// first bucket so the line's origin is honest.
pub fn cvd_series(trades: &[TradePrint], bucket_ms: i64) -> Vec<(i64, f64)> {
    let mut sorted: Vec<&TradePrint> = trades
        .iter()
        .filter(|t| t.px > 0.0 && t.sz > 0.0)
        .collect();
    if sorted.is_empty() || bucket_ms <= 0 {
        return Vec::new();
    }
    sorted.sort_by_key(|t| t.ts);
    let first_bucket = sorted[0].ts.div_euclid(bucket_ms) * bucket_ms;
    let mut out = vec![(first_bucket, 0.0)];
    let mut cum = 0.0;
    let mut cur_bucket = first_bucket;
    for t in sorted {
        let b = t.ts.div_euclid(bucket_ms) * bucket_ms;
        if b != cur_bucket {
            out.push((cur_bucket, cum));
            cur_bucket = b;
        }
        let notional = t.px * t.sz;
        cum += if t.buy { notional } else { -notional };
    }
    out.push((cur_bucket, cum));
    out
}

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

/// Largest prints by notional + the median print and
/// the big-print threshold (8x median, same rule as
/// the footprint purple blocks; uncalibrated).
pub fn big_trades(trades: &[TradePrint], n: usize) -> (Vec<TradePrint>, f64, f64) {
    let mut notionals: Vec<f64> = trades
        .iter()
        .filter(|t| t.px > 0.0 && t.sz > 0.0)
        .map(|t| t.px * t.sz)
        .collect();
    if notionals.is_empty() {
        return (Vec::new(), 0.0, f64::INFINITY);
    }
    notionals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = notionals[notionals.len() / 2];
    let threshold = if notionals.len() >= 8 && median > 0.0 {
        median * 8.0
    } else {
        f64::INFINITY
    };
    let mut top: Vec<TradePrint> = trades
        .iter()
        .copied()
        .filter(|t| t.px > 0.0 && t.sz > 0.0)
        .collect();
    top.sort_by(|a, b| {
        (b.px * b.sz)
            .partial_cmp(&(a.px * a.sz))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(b.ts.cmp(&a.ts))
    });
    top.truncate(n);
    (top, median, threshold)
}

/// Screener row: composite anomaly score from
/// percentile ranks of |24h%| (50%), 24h volume (30%)
/// and |funding| (20%) across the supplied universe.
/// Percentiles keep the three unlike units honest;
/// the weights are a stated, uncalibrated choice.
#[derive(Clone, Debug, PartialEq)]
pub struct ScreenerRow {
    pub coin: String,
    pub chg24_pct: f64,
    pub day_volume: f64,
    pub funding: f64,
    pub score: f64,
}
pub fn screener_rank(markets: &[Market], n: usize) -> Vec<ScreenerRow> {
    let valid: Vec<&Market> = markets
        .iter()
        .filter(|m| m.price > 0.0 && m.prev_day_px > 0.0 && m.day_volume > 0.0)
        .collect();
    if valid.is_empty() {
        return Vec::new();
    }
    let pct_rank = |vals: &[f64], v: f64| -> f64 {
        if vals.len() <= 1 {
            return 1.0;
        }
        let below = vals.iter().filter(|x| **x < v).count() as f64;
        below / (vals.len() - 1) as f64
    };
    let chgs: Vec<f64> = valid.iter().map(|m| m.change_24h_pct().abs()).collect();
    let vols: Vec<f64> = valid.iter().map(|m| m.day_volume.ln()).collect();
    let funds: Vec<f64> = valid.iter().map(|m| m.funding.abs()).collect();
    let mut rows: Vec<ScreenerRow> = valid
        .iter()
        .map(|m| {
            let score = 0.5 * pct_rank(&chgs, m.change_24h_pct().abs())
                + 0.3 * pct_rank(&vols, m.day_volume.ln())
                + 0.2 * pct_rank(&funds, m.funding.abs());
            ScreenerRow {
                coin: m.coin.clone(),
                chg24_pct: m.change_24h_pct(),
                day_volume: m.day_volume,
                funding: m.funding,
                score,
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(
                b.day_volume
                    .partial_cmp(&a.day_volume)
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
            .then(a.coin.cmp(&b.coin))
    });
    rows.truncate(n);
    rows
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

/// One real liquidation print (Binance forceOrder).
/// `long_liquidated`: the forced order was a SELL
/// closing a long; BUY = a short was liquidated.
/// Ordinary trades are never dressed up as these.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiqPrint {
    pub ts: i64,
    pub px: f64,
    pub sz: f64,
    pub long_liquidated: bool,
}
impl LiqPrint {
    pub fn notional(&self) -> f64 {
        self.px * self.sz
    }
}
pub fn bn_force_order_path(coin: &str) -> String {
    format!("/market/stream?streams={}@forceOrder", bn_symbol(coin))
}
/// Parse a Binance forceOrder message (combined-stream
/// wrapper or bare). Fields: e="forceOrder", o={s,S,
/// q,p,ap,T,...}; average price `ap` wins over `p`.
pub fn parse_bn_force_order(text: &str) -> Option<LiqPrint> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let d = v.get("data").unwrap_or(&v);
    if d.get("e").and_then(|e| e.as_str()) != Some("forceOrder") {
        return None;
    }
    let o = d.get("o")?;
    let side = o.get("S").and_then(|s| s.as_str())?;
    let sz = o.get("q").and_then(json_f64)?;
    let ap = o.get("ap").and_then(json_f64).unwrap_or(0.0);
    let px = if ap > 0.0 {
        ap
    } else {
        o.get("p").and_then(json_f64)?
    };
    if px <= 0.0 || sz <= 0.0 {
        return None;
    }
    let ts = o
        .get("T")
        .and_then(json_i64)
        .or_else(|| d.get("E").and_then(json_i64))
        .unwrap_or(0);
    Some(LiqPrint {
        ts,
        px,
        sz,
        long_liquidated: side.eq_ignore_ascii_case("SELL"),
    })
}
/// (long-liquidated $, short-liquidated $, count)
/// inside the trailing window.
pub fn liq_summary(prints: &[LiqPrint], now_ms: i64, window_ms: i64) -> (f64, f64, usize) {
    let mut long_usd = 0.0;
    let mut short_usd = 0.0;
    let mut n = 0usize;
    for p in prints {
        if p.ts > 0 && now_ms - p.ts > window_ms {
            continue;
        }
        if p.long_liquidated {
            long_usd += p.notional();
        } else {
            short_usd += p.notional();
        }
        n += 1;
    }
    (long_usd, short_usd, n)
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

/// Wall corner badges (2.10.33, Yip: "wall 24h 排名變動
/// 右上角 小圓角顯示 1m 異動 90m次數 累計 小圓角顯示";
/// display narrowed in 2.10.34, Yip: "懸浮 選定 才出現
/// 0 不出現 排名 不轉動 -- 表示"; restyled 2.10.35, Yip:
/// "泡泡懸浮在框線右上角 1m 異動跟隨出現 懸浮出現
/// 🔥x2 排行 懸浮出現 右上角排序 左到右 排名
/// 🔼xx 🔽xx 圖標做好 跟風格"). Two floating bubbles
/// in ONE row straddling the cell's top frame at the
/// top-right corner -- rank bubble left, flame bubble
/// right -- shown
/// ONLY while that cell is hovered or selected (keyboard
/// cursor / single-click focus, while its selection frame
/// is still visible -- see wall_badge_selected); every
/// other cell stays clean and reclaims the header space.
///   A. 24h-volume rank move vs ~1m ago (the existing
///      ticker signal, zero extra fetch): drawn triangle
///      + n (theme::draw_rank_triangle, never an emoji or
///      font glyph), "--"
///      when the rank did not move (delta 0), "—" when
///      there is no ~1m baseline yet (unknown is never
///      dressed up as no-move); green/red emphasis only
///      at |delta| >= 3, muted below that (noise filter,
///      same threshold the ticker tape has used since
///      2.10.12).
///   B. Drawn flame (theme::draw_flame) + count of 1m
///      price anomalies (|move| >= 0.30%,
///      the existing threshold) in the trailing 90
///      minutes: at most one count per minute bucket no
///      matter how often meta refreshes, events older
///      than 90m expire, persisted in the settings kv so
///      a restart keeps the in-window count. A true zero
///      hides the whole bubble (no "×0"); counts above zero
///      show, carrying a "*" while the observed history
///      is shorter than 90m (still accumulating -- never
///      pretend a full 90m history exists). No detection
///      coverage yet shows "—", distinct from the hidden
///      true zero.
pub const ANOMALY_MOVE_PCT: f32 = 0.30;
pub const ANOMALY_WINDOW_MS: i64 = 90 * 60_000;

/// Colour grade for a corner badge value; the wall maps
/// these onto palette colours (up/down semantic, accent
/// signal, plain text, muted).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PillTier {
    Up,
    Down,
    Accent,
    Text,
    Muted,
}

/// Badge visibility (2.10.34 hover/selected gate, widened
/// 2.10.35, Yip: "排名泡泡 變動時持續顯示15分鐘+懸浮
/// 顯示 異動出現跟隨一齊出現 或 懸浮出現"): the bubble
/// row appears while the cell is hovered, selected, OR
/// inside its 15-minute rank-change trigger window. The
/// flame bubble has no trigger of its own -- it follows
/// the row (rank trigger or hover/selected) and still
/// hides at a true zero count. Hover is the
/// pointer resting on the cell itself (like the hover
/// surface lift and crosshair pill, it lasts as long as
/// the pointer stays); selection is gated separately by
/// wall_badge_selected so a faded selection frame never
/// leaves a lone badged cell on a clean Wall.
pub fn wall_badge_visible(hovered: bool, selected: bool, triggered: bool) -> bool {
    hovered || selected || triggered
}

/// Rank-change trigger window (2.10.35): from the moment
/// a coin's 24h-volume rank position changes, its bubble
/// row stays up for 15 minutes without hover; another
/// change inside the window restarts the 15 minutes; with
/// no new change it folds away and only hover/selected
/// brings it back. Persisted in the settings kv
/// ("wall_rank_trigger_15m") so an unexpired trigger
/// survives a restart and an expired one does not.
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
/// window. Future stamps (clock skew beyond a small
/// allowance handled at parse) do not count as active.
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
/// clamped to now so the window never runs long).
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
        if let Ok(ts) = stamp.trim().parse::<i64>() {
            let ts = ts.min(now_ms);
            if rank_trigger_active(Some(ts), now_ms)
                && stamp.trim().parse::<i64>().map(|raw| raw - now_ms <= 120_000).unwrap_or(false)
            {
                map.insert(coin.to_string(), ts);
            }
        }
    }
    map
}

/// Whether the keyboard-cursor / single-click-selected
/// cell counts as "selected" for badge display: only
/// while its selection frame is visible (2.10.24 input
/// recency: hold, then 0.3s fade, then gone). Once the
/// frame has faded the badges go with it -- the Wall
/// returns to clean, exactly as the frame does.
pub fn wall_badge_selected(is_cursor: bool, selection_alpha: f32) -> bool {
    is_cursor && selection_alpha > 0.01
}

/// Rank bubble content (2.10.35): (triangle direction --
/// Some(true) up / Some(false) down / None for flat or
/// unknown, which draw no triangle --, number text, tier).
/// No move (delta 0) reads "--" (2.10.34); no baseline yet
/// (None) reads "—" so unknown never poses as no-move.
/// The triangle is drawn vector (theme::draw_rank_triangle),
/// never the ▲/▼ glyph or an emoji.
pub fn rank_bubble(delta: Option<i32>) -> (Option<bool>, String, PillTier) {
    match delta {
        Some(d) if d > 0 => (
            Some(true),
            format!("{d}"),
            if d >= 3 { PillTier::Up } else { PillTier::Muted },
        ),
        Some(d) if d < 0 => (
            Some(false),
            format!("{}", -d),
            if d <= -3 { PillTier::Down } else { PillTier::Muted },
        ),
        Some(_) => (None, "--".to_string(), PillTier::Muted),
        None => (None, "\u{2014}".to_string(), PillTier::Muted),
    }
}

/// Flame bubble content (2.10.35): (count text, tier), or
/// None when the bubble must not be drawn at all. A true
/// zero count hides the whole bubble (2.10.34: no "×0",
/// warming or not) and the rank bubble then sits alone,
/// right-aligned with no reserved gap. No detection
/// coverage yet (count None) shows "—" beside the flame,
/// distinct from the hidden true zero; warming appends
/// "*" while observed history is under 90 minutes. The
/// flame is drawn vector (theme::draw_flame), never the
/// fire emoji.
pub fn flame_bubble(
    count: Option<usize>,
    warming: bool,
) -> Option<(String, PillTier)> {
    let (value, tier) = match count {
        Some(0) => return None,
        None => ("\u{2014}".to_string(), PillTier::Muted),
        Some(n) => (
            format!("\u{00d7}{n}{}", if warming { "*" } else { "" }),
            match n {
                1..=4 => PillTier::Text,
                _ => PillTier::Accent,
            },
        ),
    };
    Some((value, tier))
}

/// Corner-bubble geometry (2.10.35): one row straddling
/// the cell's top frame at the top-right corner, rank
/// bubble left of the flame bubble. Height 16 with the
/// centre ON the top border line, so exactly half (8)
/// floats above the cell -- the Wall grid gap is 8, so
/// the bubble fills the gap and touches but never covers
/// the cell above or its data; radius 8 is both the app
/// frame radius and half the bubble height (full pill).
/// The group's right edge overhangs the cell's right
/// frame by 4 (half the 8 gap), so it never reaches the
/// neighbouring cell; the bottom half ends 8 below the
/// top frame, clear of the header-row glyphs (~11 down).
/// `widths` are the measured bubble widths left-to-right;
/// returns (x, y, w, h) per bubble in the same order. A
/// single width (flame hidden at zero count) right-aligns
/// alone -- no empty slot is reserved for the flame.
pub const CORNER_BUBBLE_H: f32 = 16.0;
pub const CORNER_BUBBLE_GAP: f32 = 6.0;
pub const CORNER_BUBBLE_RIGHT_OVERHANG: f32 = 4.0;
pub fn corner_bubble_rects(
    cell_x: f32,
    cell_y: f32,
    cell_w: f32,
    widths: &[f32],
) -> Vec<(f32, f32, f32, f32)> {
    let total: f32 = widths.iter().sum::<f32>()
        + CORNER_BUBBLE_GAP * widths.len().saturating_sub(1) as f32;
    let mut x = cell_x + cell_w + CORNER_BUBBLE_RIGHT_OVERHANG - total;
    widths
        .iter()
        .map(|&w| {
            let r = (x, cell_y - CORNER_BUBBLE_H / 2.0, w, CORNER_BUBBLE_H);
            x += w + CORNER_BUBBLE_GAP;
            r
        })
        .collect()
}

/// Drop events at or beyond the 90m horizon. Returns
/// true when anything was removed.
pub fn anomaly_prune(events: &mut std::collections::VecDeque<i64>, now_ms: i64) -> bool {
    let before = events.len();
    events.retain(|ts| now_ms - ts < ANOMALY_WINDOW_MS);
    events.len() != before
}

/// Record one anomaly observation at `now_ms`: prunes
/// expired events, then counts at most once per minute
/// bucket (meta may refresh several times inside one
/// minute; the same minute never double-counts).
/// Returns true when a new event was added.
pub fn anomaly_record(events: &mut std::collections::VecDeque<i64>, now_ms: i64) -> bool {
    anomaly_prune(events, now_ms);
    let bucket = now_ms.div_euclid(60_000);
    if events.iter().any(|ts| ts.div_euclid(60_000) == bucket) {
        return false;
    }
    events.push_back(now_ms);
    true
}

/// Events inside the trailing 90m window (non-mutating).
pub fn anomaly_count(events: &std::collections::VecDeque<i64>, now_ms: i64) -> usize {
    events
        .iter()
        .filter(|ts| now_ms - **ts < ANOMALY_WINDOW_MS)
        .count()
}

/// True while observed coverage is shorter than the
/// 90m window (fresh start, or a restart after a gap):
/// the count is still accumulating and wears "*".
pub fn anomaly_warming(since_ms: Option<i64>, now_ms: i64) -> bool {
    match since_ms {
        Some(s) => now_ms - s < ANOMALY_WINDOW_MS,
        None => true,
    }
}

/// Coverage start after a restart: a quick restart
/// (last heartbeat within 2 minutes) keeps the original
/// coverage start; a longer gap means detection was off
/// while closed, so coverage restarts now (events in
/// the window are still kept and counted, but the "*"
/// warming mark returns until 90m is observed again).
pub fn anomaly_restore_coverage(
    since_ms: Option<i64>,
    last_seen_ms: Option<i64>,
    now_ms: i64,
) -> Option<i64> {
    let since = since_ms?;
    match last_seen_ms {
        Some(last) if now_ms - last <= 120_000 => Some(since),
        _ => Some(now_ms),
    }
}

/// Serialise the anomaly log for the settings kv:
/// a "v1 since=<ms> last=<ms>" header line, then one
/// "coin<TAB>ts,ts,..." line per coin (coin names may
/// contain ':' but never tab/comma). Expired events and
/// empty coins are omitted; coins sorted for stable
/// output.
pub fn anomaly_serialize(
    map: &std::collections::HashMap<String, std::collections::VecDeque<i64>>,
    since_ms: Option<i64>,
    last_seen_ms: i64,
    now_ms: i64,
) -> String {
    let mut out = format!(
        "v1 since={} last={}\n",
        since_ms.unwrap_or(0),
        last_seen_ms
    );
    let mut coins: Vec<&String> = map.keys().collect();
    coins.sort();
    for coin in coins {
        let live: Vec<String> = map[coin]
            .iter()
            .filter(|ts| now_ms - **ts < ANOMALY_WINDOW_MS)
            .map(|ts| ts.to_string())
            .collect();
        if !live.is_empty() {
            out.push_str(&format!("{coin}\t{}\n", live.join(",")));
        }
    }
    out
}

/// Parse the settings-kv anomaly log, tolerating any
/// corruption: bad lines/numbers are skipped, duplicate
/// minute buckets collapse, expired and far-future
/// events drop, events sort ascending. Returns
/// (events by coin, coverage since, last heartbeat).
pub fn anomaly_parse(
    text: &str,
    now_ms: i64,
) -> (
    std::collections::HashMap<String, std::collections::VecDeque<i64>>,
    Option<i64>,
    Option<i64>,
) {
    let mut map: std::collections::HashMap<String, std::collections::VecDeque<i64>> =
        std::collections::HashMap::new();
    let mut since = None;
    let mut last = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("v1 ") {
            for part in rest.split_whitespace() {
                if let Some(v) = part.strip_prefix("since=") {
                    since = v.parse::<i64>().ok().filter(|s| *s > 0);
                } else if let Some(v) = part.strip_prefix("last=") {
                    last = v.parse::<i64>().ok().filter(|s| *s > 0);
                }
            }
            continue;
        }
        let Some((coin, stamps)) = line.split_once('\t') else {
            continue;
        };
        let coin = coin.trim();
        if coin.is_empty() {
            continue;
        }
        let mut buckets: Vec<i64> = Vec::new();
        for part in stamps.split(',') {
            if let Ok(ts) = part.trim().parse::<i64>() {
                // In-window only; allow 2m of clock skew.
                if now_ms - ts < ANOMALY_WINDOW_MS && ts - now_ms <= 120_000 {
                    let bucket = ts.div_euclid(60_000);
                    if !buckets.iter().any(|b| b.div_euclid(60_000) == bucket) {
                        buckets.push(ts);
                    }
                }
            }
        }
        if !buckets.is_empty() {
            buckets.sort_unstable();
            map.insert(coin.to_string(), buckets.into());
        }
    }
    (map, since, last)
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wall_badges_rank_bubble() {
        // 2.10.35: drawn triangle direction + bare number,
        // green/red emphasis at |d| >= 3, small moves muted.
        assert_eq!(rank_bubble(Some(3)), (Some(true), "3".into(), PillTier::Up));
        assert_eq!(rank_bubble(Some(-5)), (Some(false), "5".into(), PillTier::Down));
        assert_eq!(rank_bubble(Some(2)).2, PillTier::Muted);
        assert_eq!(rank_bubble(Some(-1)), (Some(false), "1".into(), PillTier::Muted));
        // No move reads -- with NO triangle (2.10.34, two
        // hyphens, never a 0 with an arrow); no baseline
        // yet still reads \u{2014} so unknown never poses
        // as no-move.
        assert_eq!(rank_bubble(Some(0)), (None, "--".into(), PillTier::Muted));
        assert_eq!(rank_bubble(None), (None, "\u{2014}".into(), PillTier::Muted));
    }

    #[test]
    fn wall_badges_flame_bubble() {
        // No coverage yet is \u{2014} beside the flame,
        // distinct from a true zero.
        assert_eq!(flame_bubble(None, true).unwrap().0, "\u{2014}");
        // A true zero hides the whole bubble (2.10.34: no
        // \u{00d7}0), warming or not.
        assert_eq!(flame_bubble(Some(0), false), None);
        assert_eq!(flame_bubble(Some(0), true), None);
        // Warming history wears *; tiers rise with count.
        assert_eq!(flame_bubble(Some(2), true).unwrap().0, "\u{00d7}2*");
        assert_eq!(flame_bubble(Some(2), false).unwrap().0, "\u{00d7}2");
        assert_eq!(flame_bubble(Some(1), false).unwrap().1, PillTier::Text);
        assert_eq!(flame_bubble(Some(9), false).unwrap().1, PillTier::Accent);
    }

    #[test]
    fn wall_badges_bubble_row_geometry() {
        // 2.10.35: one row straddling the top frame at the
        // top-right corner, rank left of flame. Cell at
        // (100, 200) w=215 (wide) and w=185 (narrow 980px
        // window, 4 cols); measured bubble widths ~34/38.
        for cell_w in [215.0f32, 185.0] {
            let rects = corner_bubble_rects(100.0, 200.0, cell_w, &[34.0, 38.0]);
            assert_eq!(rects.len(), 2);
            let (rank, flame) = (rects[0], rects[1]);
            // Left-to-right order: rank first, flame second,
            // fixed gap between, no overlap.
            assert!(rank.0 + rank.2 < flame.0);
            assert_eq!(flame.0 - (rank.0 + rank.2), CORNER_BUBBLE_GAP);
            // Group right edge overhangs the right frame by
            // 4 -- inside the 8px grid gap, never reaching
            // the neighbouring cell (which starts 8 right).
            assert_eq!(flame.0 + flame.2, 100.0 + cell_w + 4.0);
            assert!(flame.0 + flame.2 < 100.0 + cell_w + 8.0);
            // Centre ON the top frame: half above (8 = the
            // grid gap, touching but never covering the cell
            // above), half below (ends 8 under the frame,
            // clear of header glyphs ~11 down).
            for r in rects {
                assert_eq!(r.1, 200.0 - CORNER_BUBBLE_H / 2.0);
                assert_eq!(r.3, CORNER_BUBBLE_H);
                assert_eq!(200.0 - r.1, 8.0);
                assert_eq!(r.1 + r.3 - 200.0, 8.0);
                // Fully inside the cell horizontally apart
                // from the 4px right overhang.
                assert!(r.0 >= 100.0);
            }
        }
        // Zero count: flame hidden, rank bubble alone
        // right-aligns at the same corner -- no empty slot.
        let solo = corner_bubble_rects(100.0, 200.0, 215.0, &[34.0]);
        assert_eq!(solo.len(), 1);
        assert_eq!(solo[0].0 + solo[0].2, 100.0 + 215.0 + 4.0);
        // No bubbles at all is an empty row, not a panic.
        assert!(corner_bubble_rects(0.0, 0.0, 100.0, &[]).is_empty());
    }

    #[test]
    fn wall_badges_hover_selected_or_triggered() {
        // 2.10.35 gate: hovered OR selected OR inside the
        // 15-minute rank-change trigger; none -> clean Wall.
        assert!(wall_badge_visible(true, false, false));
        assert!(wall_badge_visible(false, true, false));
        assert!(wall_badge_visible(false, false, true));
        assert!(!wall_badge_visible(false, false, false));
        // Selected counts only while the selection frame
        // is visible (2.10.24 fade): cursor cell with a
        // faded frame shows no bubbles unless hovered or
        // triggered; a non-cursor cell never counts.
        assert!(wall_badge_selected(true, 1.0));
        assert!(wall_badge_selected(true, 0.5));
        assert!(!wall_badge_selected(true, 0.0));
        assert!(!wall_badge_selected(true, 0.01));
        assert!(!wall_badge_selected(false, 1.0));
        assert!(!wall_badge_visible(false, wall_badge_selected(true, 0.0), false));
        // Hover still shows after trigger expiry; trigger
        // still shows after the selection frame fades.
        assert!(wall_badge_visible(true, wall_badge_selected(true, 0.0), false));
        assert!(wall_badge_visible(false, wall_badge_selected(true, 0.0), true));
    }

    #[test]
    fn wall_badges_rank_trigger_15m() {
        let t0 = 1_700_000_000_000i64;
        let mut map = std::collections::HashMap::new();
        // No baseline (first sighting, the \u{2014} state)
        // never triggers; unchanged rank (the -- state)
        // never triggers.
        assert!(!rank_trigger_record(&mut map, "BTC", None, 1, t0));
        assert!(!rank_trigger_record(&mut map, "BTC", Some(1), 1, t0));
        assert!(map.is_empty());
        // A rank change triggers: active for 15 minutes
        // without hover, folds at exactly 15:00.
        assert!(rank_trigger_record(&mut map, "ETH", Some(3), 2, t0));
        assert!(rank_trigger_active(map.get("ETH").copied(), t0));
        assert!(rank_trigger_active(
            map.get("ETH").copied(), t0 + RANK_TRIGGER_MS - 1));
        assert!(!rank_trigger_active(
            map.get("ETH").copied(), t0 + RANK_TRIGGER_MS));
        // Unchanged rank inside the window does NOT extend
        // it; a fresh change restarts the 15 minutes.
        assert!(!rank_trigger_record(
            &mut map, "ETH", Some(2), 2, t0 + 10 * 60_000));
        assert_eq!(map["ETH"], t0);
        assert!(rank_trigger_record(
            &mut map, "ETH", Some(2), 4, t0 + 10 * 60_000));
        assert!(rank_trigger_active(
            map.get("ETH").copied(), t0 + 10 * 60_000 + RANK_TRIGGER_MS - 1));
        assert!(!rank_trigger_active(
            map.get("ETH").copied(), t0 + 10 * 60_000 + RANK_TRIGGER_MS));
        // Flame follows the row but a true zero still
        // hides it; >0 shows beside the rank bubble.
        assert_eq!(flame_bubble(Some(0), false), None);
        assert!(flame_bubble(Some(2), false).is_some());
        // Persistence: unexpired trigger survives a restart
        // roundtrip, expired and garbage do not.
        let text = rank_trigger_serialize(&map, t0 + 11 * 60_000);
        let back = rank_trigger_parse(&text, t0 + 11 * 60_000);
        assert_eq!(back["ETH"], t0 + 10 * 60_000);
        let expired = rank_trigger_parse(&text, t0 + 26 * 60_000);
        assert!(expired.is_empty());
        let junk = format!(
            "v1\nETH\t{}\nSOL\toops\n\t123\nDOGE no-tab\nXRP\t{}\n",
            t0,
            t0 + 3_600_000,
        );
        let back = rank_trigger_parse(&junk, t0 + 60_000);
        assert_eq!(back.len(), 1);
        assert_eq!(back["ETH"], t0);
        assert!(rank_trigger_parse("", t0).is_empty());
    }

    #[test]
    fn ws_trunk_parse_coalesce_and_apply() {
        // allMids: spot @keys and bad prices dropped.
        let mids = parse_all_mids(
            r#"{"channel":"allMids","data":{"mids":{"BTC":"100.5","ETH":"10","@107":"1","SOL":"0"}}}"#,
        )
        .unwrap();
        assert_eq!(mids, vec![("BTC".to_string(), 100.5), ("ETH".to_string(), 10.0)]);
        assert_eq!(parse_all_mids(r#"{"channel":"candle","data":{}}"#), None);
        // activeAssetCtx: full ctx fields.
        let tick = parse_active_ctx(
            r#"{"channel":"activeAssetCtx","data":{"coin":"xyz:TSLA","ctx":{"markPx":"250.5","prevDayPx":"240","dayNtlVlm":"1234567","funding":"0.0001","openInterest":"999"}}}"#,
        )
        .unwrap();
        assert_eq!(tick.coin, "xyz:TSLA");
        assert_eq!(tick.mark, 250.5);
        assert_eq!(tick.day_vol, 1234567.0);
        assert_eq!(parse_active_ctx(r#"{"channel":"allMids","data":{}}"#), None);
        // Coalesce: latest per coin wins, sorted.
        let mk = |coin: &str, mark: f64| CtxTick {
            coin: coin.into(), mark, prev_day: 0.0, day_vol: 0.0,
            funding: 0.0, open_interest: 0.0,
        };
        let out = coalesce_ctx(vec![mk("ETH", 1.0), mk("BTC", 2.0), mk("ETH", 3.0)]);
        assert_eq!(out.len(), 2);
        assert_eq!((out[0].coin.as_str(), out[0].mark), ("BTC", 2.0));
        assert_eq!((out[1].coin.as_str(), out[1].mark), ("ETH", 3.0));
        // Apply: zero fields never overwrite known values.
        let mut m = Market {
            coin: "BTC".into(), price: 100.0, prev_day_px: 90.0,
            day_volume: 5.0, funding: 0.0, open_interest: 7.0,
            day_high: 0.0, day_low: 0.0,
        };
        apply_ctx_tick(&mut m, &mk("BTC", 101.0));
        assert_eq!(m.price, 101.0);
        assert_eq!(m.prev_day_px, 90.0);
        assert_eq!(m.day_volume, 5.0);
        assert_eq!(m.open_interest, 7.0);
        // Live rank order by volume, ties stable.
        let mk_m = |coin: &str, vol: f64| Market {
            coin: coin.into(), price: 1.0, prev_day_px: 1.0,
            day_volume: vol, funding: 0.0, open_interest: 0.0,
            day_high: 0.0, day_low: 0.0,
        };
        let markets = vec![mk_m("A", 10.0), mk_m("B", 30.0), mk_m("C", 30.0)];
        assert_eq!(live_rank_order(&markets), vec![1, 2, 0]);
    }

    #[test]
    fn ws_trunk_move_backoff_stale_and_db_batch() {
        // 1m move needs ~55s of ring coverage.
        let mut hist = std::collections::VecDeque::new();
        hist.push_back((0i64, 100.0f64));
        assert_eq!(move_1m_pct(&hist, 30_000, 101.0), None);
        let mv = move_1m_pct(&hist, 60_000, 100.42).unwrap();
        assert!((mv - 0.42).abs() < 0.001);
        // Backoff doubles to the 30s cap.
        assert_eq!(
            (0..8).map(ws_backoff_secs).collect::<Vec<_>>(),
            vec![1, 2, 4, 8, 16, 30, 30, 30]
        );
        // Stale after 15s of silence; never-live is stale.
        assert!(ws_data_stale(None, 100_000));
        assert!(!ws_data_stale(Some(90_000), 100_000));
        assert!(ws_data_stale(Some(80_000), 100_000));
        // DB batch: dirty + interval elapsed, render first.
        assert!(!ws_db_flush_due(0, 4_999, true, 5_000));
        assert!(ws_db_flush_due(0, 5_000, true, 5_000));
        assert!(!ws_db_flush_due(0, 60_000, false, 5_000));
    }

    #[test]
    fn wall_badges_minute_bucket_dedup_and_expiry() {
        use std::collections::VecDeque;
        let t0 = 1_700_000_040_000i64; // on a minute boundary
        let mut ev: VecDeque<i64> = VecDeque::new();
        assert!(anomaly_record(&mut ev, t0 + 5_000));
        // Same minute, later refresh: never double-counts.
        assert!(!anomaly_record(&mut ev, t0 + 45_000));
        assert_eq!(anomaly_count(&ev, t0 + 45_000), 1);
        // Next minute counts again.
        assert!(anomaly_record(&mut ev, t0 + 65_000));
        assert_eq!(anomaly_count(&ev, t0 + 65_000), 2);
        // Exactly 90m after the first event it has expired.
        let t1 = t0 + 5_000 + ANOMALY_WINDOW_MS;
        assert_eq!(anomaly_count(&ev, t1), 1);
        assert!(anomaly_prune(&mut ev, t1));
        assert_eq!(ev.len(), 1);
        // Recording after expiry prunes as it goes.
        assert!(anomaly_record(&mut ev, t1 + 120_000));
        assert_eq!(anomaly_count(&ev, t1 + 120_000), 1);
    }

    #[test]
    fn wall_badges_warming_and_restore_coverage() {
        let now = 1_700_000_000_000i64;
        assert!(anomaly_warming(None, now));
        assert!(anomaly_warming(Some(now - 10 * 60_000), now));
        assert!(!anomaly_warming(Some(now - ANOMALY_WINDOW_MS), now));
        // Quick restart keeps coverage; a gap restarts it.
        let since = Some(now - 3_600_000);
        assert_eq!(
            anomaly_restore_coverage(since, Some(now - 30_000), now),
            since
        );
        assert_eq!(
            anomaly_restore_coverage(since, Some(now - 1_800_000), now),
            Some(now)
        );
        assert_eq!(anomaly_restore_coverage(None, Some(now), now), None);
        assert_eq!(anomaly_restore_coverage(since, None, now), Some(now));
    }

    #[test]
    fn wall_badges_serialize_parse_roundtrip_and_garbage() {
        use std::collections::{HashMap, VecDeque};
        let now = 1_700_000_040_000i64;
        let mut map: HashMap<String, VecDeque<i64>> = HashMap::new();
        map.insert("BTC".into(), VecDeque::from([now - 120_000, now - 60_000]));
        map.insert("xyz:TSLA".into(), VecDeque::from([now - 180_000]));
        // Expired-only coin is omitted from the stored form.
        map.insert("OLD".into(), VecDeque::from([now - ANOMALY_WINDOW_MS - 1]));
        let text = anomaly_serialize(&map, Some(now - 3_600_000), now, now);
        let (back, since, last) = anomaly_parse(&text, now);
        assert_eq!(since, Some(now - 3_600_000));
        assert_eq!(last, Some(now));
        assert_eq!(back["BTC"].len(), 2);
        assert_eq!(back["xyz:TSLA"].len(), 1);
        assert!(!back.contains_key("OLD"));
        // Garbage tolerance: bad lines, bad numbers, duplicate
        // minute buckets, expired and far-future stamps.
        let junk = format!(
            "nonsense\nv1 since=abc last={now}\nETH\t{},{},oops,{},{}\n\t123\nSOL no-tab\n",
            now - 30_000,
            now - 10_000, // same minute bucket as previous
            now - ANOMALY_WINDOW_MS - 60_000,
            now + 3_600_000,
        );
        let (back, since, last) = anomaly_parse(&junk, now);
        assert_eq!(since, None);
        assert_eq!(last, Some(now));
        assert_eq!(back["ETH"].len(), 1);
        assert_eq!(back.len(), 1);
        // Empty stored value parses to empty state.
        let (back, since, last) = anomaly_parse("", now);
        assert!(back.is_empty() && since.is_none() && last.is_none());
    }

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
        // Coin outside pool enters at #1 (2.10.28 fix).
        assert_eq!(mini_next_idx(None, 48, 1, true), Some(0));
        // 2.10.28: outside-pool coin enters at head,
        // never teleports to last on one notch.
        assert_eq!(mini_next_idx(None, 48, -1, false), Some(0));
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
pub enum SidebarItem { Wall, List, Single, Data, Mini }
impl SidebarItem {
    pub const DEFAULT_ORDER: [SidebarItem; 5] = [
        SidebarItem::Wall, SidebarItem::List, SidebarItem::Single,
        SidebarItem::Data, SidebarItem::Mini,
    ];
    pub fn key(self) -> &'static str {
        match self { SidebarItem::Wall=>"wall", SidebarItem::List=>"list",
            SidebarItem::Single=>"single", SidebarItem::Data=>"data",
            SidebarItem::Mini=>"mini" }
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
pub enum TabPage { Wall, List, Single, Data, Settings }
fn tab_pages(order: &[SidebarItem]) -> Vec<TabPage> {
    // Visual sidebar order (2.10.28): drag-ordered Wall/List/
    // Single, then Data pinned between Single group and
    // Settings, Settings last. Mini is not a page.
    let mut pages: Vec<TabPage> = order.iter().filter_map(|i| match i {
        SidebarItem::Wall => Some(TabPage::Wall),
        SidebarItem::List => Some(TabPage::List),
        SidebarItem::Single => Some(TabPage::Single),
        SidebarItem::Data | SidebarItem::Mini => None,
    }).collect();
    for p in [TabPage::Wall, TabPage::List, TabPage::Single] {
        if !pages.contains(&p) { pages.push(p); }
    }
    pages.push(TabPage::Data);
    pages.push(TabPage::Settings);
    pages
}
pub fn tab_cycle_page(order: &[SidebarItem], cur: TabPage, dir: i32) -> TabPage {
    let pages = tab_pages(order);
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

/// Dock hover wheel -> coin steps (2.10.28, Yip: one
/// scroll jumped to the last Top-48 coin). Root causes
/// fixed together: (1) one Windows notch is LineDelta
/// 3 lines x egui line_scroll_speed 40 = 120 points,
/// so the old 40-point threshold turned one notch into
/// 3 coins -- the Dock threshold is now 120, one notch
/// = one coin, trackpad pixels accumulate to the same
/// 120; (2) emitted steps are capped at 3 per frame
/// and any excess travel is dropped (remainder clamped
/// below one step), so a free-spin flick or a huge
/// smooth-delta burst can never run to the pool end in
/// one gesture; (3) ends stop, never wrap (the auto
/// carousel is the only wrapping path). Sign: egui
/// wheel down is negative delta = next coin (+1).
/// Returns (coin_steps, remainder).
pub fn dock_wheel_coin_steps(accum: f32, delta: f32) -> (i32, f32) {
    let (raw, rem) = wheel_steps(accum, delta, 120.0);
    let steps = (-raw).clamp(-3, 3);
    (steps, rem.clamp(-119.0, 119.0))
}

/// Party-popper fade (2.10.28): 1.0 until frac 0.62,
/// linear to exactly 0 at 0.88, 0 after -- the last
/// visible frame is already clean, nothing lingers.
pub fn firework_fade(frac: f32) -> f32 {
    let f = frac.clamp(0.0, 1.0);
    if f >= 0.88 {
        0.0
    } else if f < 0.62 {
        1.0
    } else {
        1.0 - (f - 0.62) / 0.26
    }
}

/// Version-button FX clearing (2.10.28, Yip: residual
/// glow after checking completes / hold released).
/// A clean repaint is owed whenever an effect turns
/// OFF (checking -> done, hold -> released, firework
/// -> cleared): the frame that last drew the effect
/// must never be the last presented frame.
pub fn fx_clear_repaint_needed(
    prev_checking: bool,
    now_checking: bool,
    prev_hold: bool,
    now_hold: bool,
    prev_firework: bool,
    now_firework: bool,
) -> bool {
    (prev_checking && !now_checking)
        || (prev_hold && !now_hold)
        || (prev_firework && !now_firework)
}

/// Sidebar wheel page step (2.9.17): same page order as Tab
/// but stops at both ends — wheel never wraps. Tab keeps
/// cycling via tab_cycle_page.
pub fn tab_step_page(order: &[SidebarItem], cur: TabPage, dir: i32) -> TabPage {
    let pages = tab_pages(order);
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

/// Wall selection-frame visibility (2.10.24, Yip: no mouse
/// or keyboard input, no selection frame): the frame is an
/// input signal, not a permanent decoration. It shows at
/// full strength right after mouse movement over the Wall
/// or a key press, holds, then fades out over the last
/// 0.3s and is gone 2.5s after the last input. No input
/// yet (elapsed None, e.g. fresh start with a still mouse)
/// means no frame at all. Returns alpha factor 0..=1.
pub const WALL_SELECTION_HOLD_SECS: f32 = 2.2;
pub const WALL_SELECTION_FADE_SECS: f32 = 0.3;
pub fn wall_selection_alpha(elapsed_secs: Option<f32>) -> f32 {
    match elapsed_secs {
        None => 0.0,
        Some(e) if e <= WALL_SELECTION_HOLD_SECS => 1.0,
        Some(e) if e >= WALL_SELECTION_HOLD_SECS + WALL_SELECTION_FADE_SECS => 0.0,
        Some(e) => (1.0 - (e - WALL_SELECTION_HOLD_SECS)
            / WALL_SELECTION_FADE_SECS).clamp(0.0, 1.0),
    }
}

/// Checking orb motion (2.10.30, Yip: back to the earlier
/// slow-to-fast -- "version checking from slow to fast",
/// replacing the 2.10.25 random agitation). One trunk: a
/// single agitation value in 0..=1 ramps monotonically
/// calm -> agitated over the check's minimum duration
/// (smoothstep of elapsed/duration, so it starts gentle,
/// gathers pace, and settles at full speed; a check that
/// runs long simply stays at full speed, never frantic).
/// The same value drives the orb rotation speed, the
/// checking-wave amplitude / frequency / travel speed,
/// the orb brightness and the flowing border beam
/// (2.10.30: the beam laps the version button several
/// times, slow -> fast, tail stretching and brightening
/// as it accelerates -- variation without random speed
/// reversals), so the whole pill reads as one state.
/// Speed bands are the approved slow ones: rotation
/// 0.18..=0.72 rad/s (0.4x..1.6x of the 0.45 constant),
/// wave 0.9..=2.3 rad/s, beam 0.30..=1.25 laps/s
/// (integrated over a 3-5s check that is roughly
/// 2.3-3.9 laps). All phases are INTEGRATED from the
/// instantaneous speed (phase += speed(agitation) * dt),
/// so accelerating never makes anything jump position.
pub const ORB_BASE_ROT_SPEED: f32 = 0.45; // rad/s, 2.10.23 constant
pub const ORB_SPEED_FACTOR_MIN: f32 = 0.4; // calm
pub const ORB_SPEED_FACTOR_MAX: f32 = 1.6; // agitated
pub const BEAM_LAPS_PER_SEC_MIN: f32 = 0.30; // calm: one lap ~3.3s
pub const BEAM_LAPS_PER_SEC_MAX: f32 = 1.25; // agitated: one lap 0.8s

/// Slow-to-fast agitation 0..=1 at `elapsed_secs` into a
/// check whose minimum duration is `duration_secs`:
/// smoothstep progress -- monotonic, 0 at the start,
/// 1 at (and after) the duration. No randomness: every
/// check accelerates the same way (2.10.30).
pub fn orb_agitation(elapsed_secs: f32, duration_secs: f32) -> f32 {
    if duration_secs <= 0.0 {
        return 1.0;
    }
    smoothstep(elapsed_secs.max(0.0) / duration_secs)
}

/// Orb rotation speed (rad/s) for an agitation level:
/// monotonic in agitation, slow band 0.18..=0.72 rad/s.
pub fn orb_rot_speed(agitation: f32) -> f32 {
    let a = agitation.clamp(0.0, 1.0);
    ORB_BASE_ROT_SPEED
        * (ORB_SPEED_FACTOR_MIN + (ORB_SPEED_FACTOR_MAX - ORB_SPEED_FACTOR_MIN) * a)
}

/// Checking-wave travel speed (rad/s) for the same
/// agitation value: 0.9 calm .. 2.3 agitated.
pub fn orb_wave_speed(agitation: f32) -> f32 {
    0.9 + 1.4 * agitation.clamp(0.0, 1.0)
}

/// Flowing border-beam speed (laps/s) for the same
/// agitation value: 0.30 calm .. 1.25 agitated, so the
/// beam visibly gathers pace over the check and laps
/// the button several times (2.10.30).
pub fn beam_laps_per_sec(agitation: f32) -> f32 {
    BEAM_LAPS_PER_SEC_MIN
        + (BEAM_LAPS_PER_SEC_MAX - BEAM_LAPS_PER_SEC_MIN) * agitation.clamp(0.0, 1.0)
}

/// Beam tail length as a fraction of the frame perimeter:
/// short and faint while calm, stretching as it speeds
/// up (the "variation" is in the tail/brightness, the
/// speed itself only ever rises).
pub fn beam_tail_len(agitation: f32) -> f32 {
    0.18 + 0.22 * agitation.clamp(0.0, 1.0)
}

/// Stateful checking-orb motion for one check. Advance
/// once per frame with the frame dt; phases integrate
/// the instantaneous speeds, agitation follows the
/// slow-to-fast ramp over `duration` seconds.
#[derive(Clone, Copy, Debug)]
pub struct OrbMotion {
    pub duration: f32,
    pub elapsed: f32,
    pub agitation: f32,
    /// Integrated rotation phase (rad).
    pub phase: f32,
    /// Integrated wave phase (rad).
    pub wave_phase: f32,
    /// Integrated beam position (laps, fractional part
    /// is the head position around the frame).
    pub beam_laps: f32,
}

impl OrbMotion {
    pub fn new(duration_secs: f32) -> Self {
        Self {
            duration: duration_secs.max(0.1),
            elapsed: 0.0,
            agitation: 0.0,
            phase: 0.0,
            wave_phase: 0.0,
            beam_laps: 0.0,
        }
    }

    /// Advance by `dt` seconds (clamped to one slow frame
    /// so a stall never teleports the orb). Midpoint
    /// agitation keeps the integral accurate at any fps.
    pub fn advance(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.1);
        if dt <= 0.0 {
            return;
        }
        let mid = orb_agitation(self.elapsed + dt * 0.5, self.duration);
        self.phase += orb_rot_speed(mid) * dt;
        self.wave_phase += orb_wave_speed(mid) * dt;
        self.beam_laps += beam_laps_per_sec(mid) * dt;
        self.elapsed += dt;
        self.agitation = orb_agitation(self.elapsed, self.duration);
    }
}

/// Tooltip layering (2.10.30, Yip photo: the coin
/// button tooltip drew over the open coin picker's
/// title). egui tooltips live on Order::Tooltip, above
/// every Foreground floating layer, so an underlying
/// control's tooltip always pierces a picker / dropdown
/// / popup. Correct UX: while any floating layer is
/// open, underlying tooltips are suppressed entirely
/// (the layer is the focus; the tooltip would only
/// cover its title/data). The top layer's OWN tooltips
/// (e.g. the picker star) still show. One gate for the
/// whole app -- see util::hover_text.
pub fn tooltip_suppressed(
    picker_open: bool,
    header_menu_open: bool,
    cheatsheet_open: bool,
    settings_dropdown_open: bool,
    context_menu_open: bool,
) -> bool {
    picker_open
        || header_menu_open
        || cheatsheet_open
        || settings_dropdown_open
        || context_menu_open
}

/// Picker hover-release (2.10.30, Yip: moving to the
/// main screen area releases the picker so Market / TF
/// and the other header buttons are operable). The
/// picker opens in the main area below the header, so
/// the header is never covered; on top of that, once
/// the pointer has been INSIDE the picker (armed), moving
/// it out to the header/main area closes the picker.
/// Arming matters: a keyboard-opened picker (1/2/3)
/// with the mouse parked elsewhere must not instantly
/// close, and a click-opened picker must survive the
/// pointer still sitting on the coin button. A context
/// menu opened from a picker row extends outside the
/// picker rect, so it holds the release while open.
pub fn picker_hover_release(
    armed: bool,
    pointer_inside_picker: bool,
    context_menu_open: bool,
) -> bool {
    armed && !pointer_inside_picker && !context_menu_open
}

/// Picker top edge (2.10.30): in the main screen area,
/// below the universal header (coin / Market / TF /
/// points row), never covering it. `header_bottom` is
/// last frame's measured header-panel bottom; before
/// the first header frame (0) fall back below title +
/// ticker + header. Clamped so at least a usable list
/// height remains above the bottom bar.
pub fn picker_top_y(header_bottom: f32, screen_h: f32) -> f32 {
    let want = if header_bottom > 0.0 {
        header_bottom + 8.0
    } else {
        158.0
    };
    want.min((screen_h - 360.0).max(96.0))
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
        assert_eq!(tab_cycle_page(&o, TabPage::Single, 1), TabPage::Data);
        assert_eq!(tab_cycle_page(&o, TabPage::Data, 1), TabPage::Settings);
        assert_eq!(tab_cycle_page(&o, TabPage::Settings, 1), TabPage::Wall);
        // Shift+Tab backwards, closed loop both ways.
        assert_eq!(tab_cycle_page(&o, TabPage::Wall, -1), TabPage::Settings);
        assert_eq!(tab_cycle_page(&o, TabPage::Settings, -1), TabPage::Data);
        assert_eq!(tab_cycle_page(&o, TabPage::Data, -1), TabPage::Single);
        assert_eq!(tab_cycle_page(&o, TabPage::Single, -1), TabPage::List);
        let mut p = TabPage::Wall;
        for _ in 0..5 { p = tab_cycle_page(&o, p, 1); }
        assert_eq!(p, TabPage::Wall);
        // User drag order is followed; Mini never enters the cycle.
        let custom = [SidebarItem::Single, SidebarItem::Mini,
                      SidebarItem::Wall, SidebarItem::List];
        assert_eq!(tab_cycle_page(&custom, TabPage::Single, 1), TabPage::Wall);
        assert_eq!(tab_cycle_page(&custom, TabPage::List, 1), TabPage::Data);
        assert_eq!(tab_cycle_page(&custom, TabPage::Wall, -1), TabPage::Single);
    }

    #[test]
    fn wheel_steps_stop_at_ends() {
        // Sidebar wheel (2.9.17): ends stop, Tab still cycles.
        let o = SidebarItem::DEFAULT_ORDER;
        assert_eq!(tab_step_page(&o, TabPage::Wall, -1), TabPage::Wall);
        assert_eq!(tab_step_page(&o, TabPage::Settings, 1), TabPage::Settings);
        assert_eq!(tab_step_page(&o, TabPage::Wall, 1), TabPage::List);
        assert_eq!(tab_step_page(&o, TabPage::Settings, -1), TabPage::Data);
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
    fn dock_wheel_one_notch_one_coin() {
        // One Windows notch = 120 points: exactly 1 coin.
        assert_eq!(dock_wheel_coin_steps(0.0, -120.0), (1, 0.0));
        assert_eq!(dock_wheel_coin_steps(0.0, 120.0), (-1, 0.0));
        // Smooth-delta spread over frames accumulates.
        let (s1, r1) = dock_wheel_coin_steps(0.0, -40.0);
        let (s2, r2) = dock_wheel_coin_steps(r1, -40.0);
        let (s3, r3) = dock_wheel_coin_steps(r2, -40.0);
        assert_eq!((s1, s2, s3, r3), (0, 0, 1, 0.0));
        // A huge burst caps at 3 and drops the excess:
        // never runs to the pool end in one gesture.
        assert_eq!(dock_wheel_coin_steps(0.0, -10000.0), (3, -40.0));
        assert_eq!(dock_wheel_coin_steps(0.0, 10000.0).0, -3);
        // Direction reversal cancels the remainder first.
        assert_eq!(dock_wheel_coin_steps(-100.0, 100.0), (0, 0.0));
    }

    #[test]
    fn dock_wheel_ends_stop_and_no_teleport() {
        // Wheel path never wraps at either end.
        assert_eq!(mini_next_idx(Some(0), 48, -1, false), Some(0));
        assert_eq!(mini_next_idx(Some(47), 48, 1, false), Some(47));
        assert_eq!(mini_next_idx(Some(10), 48, 1, false), Some(11));
        // Current coin outside pool: enter at head, never
        // teleport to the last coin (the reported bug).
        assert_eq!(mini_next_idx(None, 48, -1, false), Some(0));
        assert_eq!(mini_next_idx(None, 48, 1, false), Some(0));
        // Carousel still wraps.
        assert_eq!(mini_next_idx(Some(47), 48, 1, true), Some(0));
    }

    #[test]
    fn version_fx_clears_on_completion_and_release() {
        assert_eq!(firework_fade(0.0), 1.0);
        assert_eq!(firework_fade(0.62), 1.0);
        assert!(firework_fade(0.75) > 0.0 && firework_fade(0.75) < 1.0);
        assert_eq!(firework_fade(0.88), 0.0);
        assert_eq!(firework_fade(1.0), 0.0);
        // Checking completes -> clean repaint owed.
        assert!(fx_clear_repaint_needed(true, false, false, false, false, false));
        // Hold released -> clean repaint owed.
        assert!(fx_clear_repaint_needed(false, false, true, false, false, false));
        // Firework cleared -> clean repaint owed.
        assert!(fx_clear_repaint_needed(false, false, false, false, true, false));
        // Effects turning on / staying on owe nothing.
        assert!(!fx_clear_repaint_needed(false, true, false, true, false, true));
        assert!(!fx_clear_repaint_needed(true, true, true, true, true, true));
        assert!(!fx_clear_repaint_needed(false, false, false, false, false, false));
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
                 SidebarItem::Single,SidebarItem::Data]);
        // junk + duplicates tolerated, nothing lost
        let o=parse_sidebar_order("junk,mini,mini,wall");
        assert_eq!(o.len(),5);
        assert_eq!(o[0],SidebarItem::Mini);
        assert_eq!(parse_sidebar_order(&sidebar_order_key(&o)),o);
        let mut o=SidebarItem::DEFAULT_ORDER.to_vec();
        move_sidebar_item(&mut o,0,2);
        assert_eq!(o[2],SidebarItem::Wall);
        move_sidebar_item(&mut o,4,0);
        assert_eq!(o[0],SidebarItem::Mini);
        move_sidebar_item(&mut o,99,0); // no panic
        assert_eq!(o.len(),5);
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
    fn wall_selection_frame_needs_input() {
        // No input yet: no frame (2.10.24).
        assert_eq!(wall_selection_alpha(None), 0.0);
        // Fresh input and through the hold: full frame.
        assert_eq!(wall_selection_alpha(Some(0.0)), 1.0);
        assert_eq!(wall_selection_alpha(Some(2.2)), 1.0);
        // Fading, then gone 2.5s after last input.
        let mid = wall_selection_alpha(Some(2.35));
        assert!(mid > 0.4 && mid < 0.6, "mid fade {mid}");
        assert_eq!(wall_selection_alpha(Some(2.5)), 0.0);
        assert_eq!(wall_selection_alpha(Some(60.0)), 0.0);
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
    #[test]
    fn orb_agitation_slow_to_fast_ramp() {
        // 2.10.30: agitation is a monotonic slow-to-fast
        // ramp over the check duration (calm 0 at the
        // start, full 1 at/after the duration), identical
        // every check -- no random wandering (2.10.25
        // behaviour replaced at Yip's request).
        for dur in [3.0f32, 4.0, 5.0] {
            assert_eq!(orb_agitation(0.0, dur), 0.0);
            assert_eq!(orb_agitation(dur, dur), 1.0);
            assert_eq!(orb_agitation(dur + 2.0, dur), 1.0, "long check stays full");
            let mut prev = 0.0f32;
            for i in 0..=240 {
                let a = orb_agitation(i as f32 / 60.0, dur);
                assert!((0.0..=1.0).contains(&a), "dur {dur} a {a}");
                assert!(a >= prev, "dur {dur} went backwards {prev} -> {a}");
                assert!((a - prev).abs() < 0.03, "dur {dur} jump {prev} -> {a}");
                prev = a;
            }
            // Slow start: first quarter of the check is
            // still calm; last quarter is near full speed.
            assert!(orb_agitation(dur * 0.25, dur) < 0.2);
            assert!(orb_agitation(dur * 0.75, dur) > 0.8);
        }
        assert_eq!(orb_agitation(1.0, 0.0), 1.0, "zero duration = full");
    }
    #[test]
    fn orb_speed_synced_to_agitation() {
        // Rotation speed monotonic in agitation, slow band
        // 0.4x..1.6x of the 2.10.23 constant 0.45 rad/s.
        assert!((orb_rot_speed(0.0) - 0.18).abs() < 1e-6);
        assert!((orb_rot_speed(1.0) - 0.72).abs() < 1e-6);
        assert!(orb_rot_speed(0.0) < orb_rot_speed(0.5));
        assert!(orb_rot_speed(0.5) < orb_rot_speed(1.0));
        // Out-of-range agitation clamps, never frantic.
        assert_eq!(orb_rot_speed(-1.0), orb_rot_speed(0.0));
        assert_eq!(orb_rot_speed(2.0), orb_rot_speed(1.0));
        // Wave + beam follow the same agitation value.
        assert!(orb_wave_speed(0.0) < orb_wave_speed(1.0));
        assert!((beam_laps_per_sec(0.0) - 0.30).abs() < 1e-6);
        assert!((beam_laps_per_sec(1.0) - 1.25).abs() < 1e-6);
        assert!(beam_laps_per_sec(0.0) < beam_laps_per_sec(0.5));
        assert!(beam_laps_per_sec(0.5) < beam_laps_per_sec(1.0));
        assert_eq!(beam_laps_per_sec(-1.0), beam_laps_per_sec(0.0));
        assert_eq!(beam_laps_per_sec(2.0), beam_laps_per_sec(1.0));
        // Tail stretches as it accelerates (variation).
        assert!(beam_tail_len(0.0) < beam_tail_len(1.0));
        assert!((beam_tail_len(1.0) - 0.40).abs() < 1e-6);
    }
    #[test]
    fn orb_phase_integrates_without_jumps() {
        // Phases integrate instantaneous speed: every frame
        // step is bounded by max speed * dt, phases only
        // move forward, instantaneous speed rises over the
        // check (slow -> fast), and 30fps vs 60fps
        // partitions land on (nearly) the same phases.
        let run = |dt: f32| {
            let mut m = OrbMotion::new(4.0);
            let (mut pp, mut pw, mut pb) = (m.phase, m.wave_phase, m.beam_laps);
            let mut first_step = None;
            let mut last_step = 0.0f32;
            let steps = (4.0 / dt).round() as usize;
            for _ in 0..steps {
                m.advance(dt);
                let step = m.phase - pp;
                assert!(step >= 0.0 && step <= orb_rot_speed(1.0) * dt + 1e-6,
                    "phase step {step} dt {dt}");
                let wstep = m.wave_phase - pw;
                assert!(wstep >= 0.0 && wstep <= orb_wave_speed(1.0) * dt + 1e-6);
                let bstep = m.beam_laps - pb;
                assert!(bstep >= 0.0 && bstep <= beam_laps_per_sec(1.0) * dt + 1e-6,
                    "beam step {bstep} dt {dt}");
                if first_step.is_none() { first_step = Some(bstep); }
                last_step = bstep;
                pp = m.phase; pw = m.wave_phase; pb = m.beam_laps;
            }
            // Beam really accelerates: last frame covers
            // several times the first frame's laps.
            assert!(last_step > first_step.unwrap() * 2.5,
                "beam did not gather pace: {} -> {last_step}", first_step.unwrap());
            m
        };
        let m60 = run(1.0 / 60.0);
        let m30 = run(1.0 / 30.0);
        assert!((m60.phase - m30.phase).abs() < 0.01);
        assert!((m60.wave_phase - m30.wave_phase).abs() < 0.02);
        assert!((m60.beam_laps - m30.beam_laps).abs() < 0.01);
        // Several laps over a 4s check, agitation full.
        assert!(m60.beam_laps > 2.5 && m60.beam_laps < 4.0,
            "laps {}", m60.beam_laps);
        assert_eq!(m60.agitation, 1.0);
        // Shortest (3s) and longest (5s) checks also lap
        // several times.
        for dur in [3.0f32, 5.0] {
            let mut m = OrbMotion::new(dur);
            for _ in 0..(dur * 60.0) as usize { m.advance(1.0 / 60.0); }
            assert!(m.beam_laps > 2.0 && m.beam_laps < 4.5,
                "dur {dur} laps {}", m.beam_laps);
        }
        // A stall dt is clamped: no teleport after a hang.
        let mut m = OrbMotion::new(4.0);
        m.advance(5.0);
        assert!(m.phase <= orb_rot_speed(1.0) * 0.1 + 1e-6);
        assert!(m.elapsed <= 0.1 + 1e-6);
    }
    #[test]
    fn tooltip_suppressed_while_layer_open() {
        // 2.10.30: any floating layer suppresses the
        // underlying tooltip; none open = tooltip shows.
        assert!(!tooltip_suppressed(false, false, false, false, false));
        assert!(tooltip_suppressed(true, false, false, false, false), "picker");
        assert!(tooltip_suppressed(false, true, false, false, false), "header menu");
        assert!(tooltip_suppressed(false, false, true, false, false), "cheatsheet");
        assert!(tooltip_suppressed(false, false, false, true, false), "settings dropdown");
        assert!(tooltip_suppressed(false, false, false, false, true), "context menu");
    }
    #[test]
    fn picker_hover_release_needs_arming() {
        // Not armed (keyboard/click open, pointer never
        // inside): moving in the main area never closes.
        assert!(!picker_hover_release(false, false, false));
        assert!(!picker_hover_release(false, true, false));
        // Armed + still inside: stays.
        assert!(!picker_hover_release(true, true, false));
        // Armed + moved out to header/main: releases.
        assert!(picker_hover_release(true, false, false));
        // Context menu from a picker row holds it open.
        assert!(!picker_hover_release(true, false, true));
    }
    #[test]
    fn picker_opens_below_header() {
        // Below the measured header bottom (+8 gap), so
        // Market/TF row is never covered.
        assert_eq!(picker_top_y(150.0, 900.0), 158.0);
        assert_eq!(picker_top_y(118.0, 900.0), 126.0);
        // Before the first header frame: fallback.
        assert_eq!(picker_top_y(0.0, 900.0), 158.0);
        // Short window: clamped so a usable list remains.
        assert_eq!(picker_top_y(150.0, 640.0), 158.0);
        assert!(picker_top_y(400.0, 640.0) <= 280.0);
    }
    #[test]
    fn orderflow_bucket_and_delta_labels() {
        assert_eq!(nice_bucket(22.0), 25.0);
        assert_eq!(nice_bucket(8.0), 10.0);
        assert_eq!(nice_bucket(0.04), 0.05);
        assert_eq!(nice_bucket(0.0), 1.0);
        assert_eq!(bucket_idx(49_371.0, 25.0), 1974);
        assert_eq!(fmt_delta(1_240_000.0), "+1.2M");
        assert_eq!(fmt_delta(-478_000.0), "-478K");
        assert_eq!(fmt_delta(900.0), "+900");
        assert_eq!(log_intensity(0.0, 100.0), 0.0);
        assert!((log_intensity(100.0, 100.0) - 1.0).abs() < 1e-6);
        assert!(log_intensity(10.0, 100.0) > 0.3);
    }
    #[test]
    fn orderflow_footprint_aggregates_by_candle_and_bucket() {
        let trades = vec![
            TradePrint { ts: 60_500, px: 100.0, sz: 2.0, buy: true, src: 3 },
            TradePrint { ts: 61_000, px: 101.0, sz: 1.0, buy: false, src: 0 },
            TradePrint { ts: 119_000, px: 110.0, sz: 1.0, buy: true, src: 3 },
            TradePrint { ts: 10_000, px: 100.0, sz: 9.0, buy: true, src: 3 },
        ];
        let fp = aggregate_footprint(&trades, 60_000, 25.0, 60_000, 180_000);
        assert_eq!(fp.len(), 1);
        let cell = fp[&(60_000, 4)];
        assert!((cell.0 - 310.0).abs() < 1e-9);
        assert!((cell.1 - 101.0).abs() < 1e-9);
        let bids = [BookLevel { px: 100.0, sz: 3.0, n: 2 }];
        let asks = [BookLevel { px: 101.0, sz: 1.0, n: 1 }];
        assert!(book_imbalance(&bids, &asks) > 0.7);
        assert_eq!(book_imbalance(&[], &[]), 0.5);
    }
    #[test]
    fn of_source_toggle_at_least_one_and_combo_label() {
        // Default HYPE only; turning HYPE off alone refused.
        let mask = [false, false, false, true];
        assert_eq!(toggle_of_source(mask, 3), None);
        let mask = toggle_of_source(mask, 0).unwrap();
        assert_eq!(mask, [true, false, false, true]);
        assert_eq!(of_source_combo_label(mask), "Σ BN+HYPE");
        assert_eq!(of_source_combo_label([false, false, false, true]), "HYPE");
        assert_eq!(of_source_combo_label([true, true, true, true]), "Σ BN+OKX+LIT+HYPE");
        let mask = toggle_of_source(mask, 3).unwrap();
        assert_eq!(toggle_of_source(mask, 0), None);
        assert_eq!(toggle_of_source(mask, 9), None);
    }
    #[test]
    fn of_alpha_scales_and_clamps() {
        assert_eq!(clamp_of_alpha_pct(5), 20);
        assert_eq!(clamp_of_alpha_pct(85), 85);
        assert_eq!(clamp_of_alpha_pct(500), 100);
        assert_eq!(of_alpha(200, 100), 200);
        assert_eq!(of_alpha(200, 50), 100);
        assert_eq!(of_alpha(200, 20), 40);
        assert!(of_alpha(226, 85) > of_alpha(226, 50));
        assert_eq!(of_alpha(255, 100), 255);
    }
    #[test]
    fn fp_grid_cells_never_overlap_and_align() {
        // 2.10.29: every cell rect derives from
        // (column, absolute bucket) with fixed gaps.
        let g = FpGrid {
            left: 100.0, top: 50.0, col_w: 68.0, row_h: 22.0,
            top_idx: 1999, bot_idx: 1982, bucket: 25.0,
        };
        assert_eq!(g.rows(), 18);
        let mut rects = Vec::new();
        for col in 0..11usize {
            for idx in g.bot_idx..=g.top_idx {
                rects.push(g.cell_rect(col, idx).unwrap());
            }
        }
        for a in 0..rects.len() {
            for b in a + 1..rects.len() {
                let (x1, y1, w1, h1) = rects[a];
                let (x2, y2, w2, h2) = rects[b];
                let overlap = x1 < x2 + w2 && x2 < x1 + w1 && y1 < y2 + h2 && y2 < y1 + h1;
                assert!(!overlap, "cells {a} {b} overlap");
            }
        }
        // Adjacent columns keep a 2px gap, rows a 1px gap.
        let c0 = g.cell_rect(0, 1990).unwrap();
        let c1 = g.cell_rect(1, 1990).unwrap();
        assert!((c1.0 - (c0.0 + c0.2) - 2.0).abs() < 1e-4);
        let r0 = g.cell_rect(0, 1990).unwrap();
        let r1 = g.cell_rect(0, 1989).unwrap();
        assert!((r1.1 - (r0.1 + r0.3) - 1.0).abs() < 1e-4);
        // Column centre = cell centre (stats/wick align).
        for col in 0..11usize {
            let r = g.cell_rect(col, 1990).unwrap();
            assert!((g.col_center(col) - (r.0 + r.2 / 2.0)).abs() < 1e-4);
        }
        // Outside the grid: no rect, no bucket, no column.
        assert!(g.cell_rect(0, 2000).is_none());
        assert!(g.cell_rect(0, 1981).is_none());
        assert_eq!(g.col_at_x(99.0, 11), None);
        assert_eq!(g.col_at_x(100.0, 11), Some(0));
        assert_eq!(g.col_at_x(100.0 + 68.0 * 10.5, 11), Some(10));
        assert_eq!(g.col_at_x(100.0 + 68.0 * 11.0, 11), None);
    }
    #[test]
    fn fp_grid_bucket_identity_is_absolute() {
        // Bucket idx <-> price range is absolute: the
        // same idx means the same prices whatever the
        // visible range is, and pointer y round-trips.
        let g = FpGrid {
            left: 0.0, top: 0.0, col_w: 60.0, row_h: 20.0,
            top_idx: 1999, bot_idx: 1982, bucket: 25.0,
        };
        assert_eq!(g.bucket_range(1974), (49_350.0, 49_375.0));
        assert_eq!(bucket_idx(49_371.0, 25.0), 1974);
        assert_eq!(bucket_idx(49_375.0, 25.0), 1975);
        for idx in g.bot_idx..=g.top_idx {
            let r = g.cell_rect(3, idx).unwrap();
            assert_eq!(g.bucket_at_y(r.1 + r.3 / 2.0), Some(idx));
            let (lo, hi) = g.bucket_range(idx);
            // Wick y for a price stays inside its row.
            let y = g.y_of_price((lo + hi) / 2.0);
            assert!(y >= r.1 - 0.5 && y <= r.1 + r.3 + 0.5);
        }
        // Range change does not move a bucket's identity:
        // a taller grid with a higher top keeps idx->price.
        let g2 = FpGrid { top_idx: 2010, ..g };
        assert_eq!(g2.bucket_range(1990), g.bucket_range(1990));
        assert_eq!(g.bucket_at_y(-1.0), None);
        assert_eq!(g.bucket_at_y(20.0 * 18.0 + 1.0), None);
    }
    #[test]
    fn big_block_threshold_adaptive_and_uncalibrated() {
        // Too few cells: nothing is ever marked.
        assert_eq!(big_block_threshold(&[1e6, 2e6]), f64::INFINITY);
        assert!(!is_big_block(1e9, big_block_threshold(&[])));
        // Median 100K -> threshold 800K (8x).
        let totals = [50_000.0, 80_000.0, 100_000.0, 100_000.0, 120_000.0,
                      90_000.0, 110_000.0, 100_000.0, 11_000_000.0];
        let th = big_block_threshold(&totals);
        assert!((th - 800_000.0).abs() < 1.0, "th={th}");
        assert!(is_big_block(11_000_000.0, th));
        assert!(!is_big_block(500_000.0, th));
        assert_eq!(fmt_notional(11_000_000.0), "11.0M");
        assert_eq!(fmt_notional(478_000.0), "478K");
        assert_eq!(fmt_notional(123_000_000.0), "123M");
    }
    #[test]
    fn heat_and_fp_alpha_capped() {
        // Heatmap can never fuse into a solid wall:
        // even max intensity at 100% opacity caps at 128.
        assert!(heat_alpha(1.0, 100) <= 128);
        assert!(heat_alpha(0.5, 100) < heat_alpha(1.0, 100));
        assert!(heat_alpha(1.0, 20) < heat_alpha(1.0, 100));
        assert!(fp_cell_alpha(1.0, 100) <= 235);
        // Sqrt intensity does not saturate like log:
        // a 38%-of-max bucket stays mid-faint.
        assert!(heat_intensity(50_000.0, 130_000.0) < 0.65);
        assert_eq!(heat_intensity(0.0, 130_000.0), 0.0);
        assert!((heat_intensity(130_000.0, 130_000.0) - 1.0).abs() < 1e-6);
        assert!(fp_cell_alpha(0.0, 85) < fp_cell_alpha(1.0, 85));
    }
    #[test]
    fn of_symbol_mapping_bn_okx() {
        assert_eq!(bn_symbol("BTC"), "btcusdt");
        assert_eq!(bn_symbol("xyz:NVDA"), "nvdausdt");
        assert_eq!(okx_inst_id("ETH"), "ETH-USDT-SWAP");
        assert_eq!(okx_inst_id("xyz:TSLA"), "TSLA-USDT-SWAP");
        assert_eq!(okx_ct_val("BTC"), 0.01);
        assert_eq!(okx_ct_val("ETH"), 0.1);
        assert_eq!(okx_ct_val("SOL"), 1.0);
        assert_eq!(okx_ct_val("DOGE"), 1.0);
        // 2.10.30 BN routed paths: trades /market, depth /public.
        let (market, public) = bn_stream_paths("BTC");
        assert_eq!(market, "/market/stream?streams=btcusdt@aggTrade");
        assert_eq!(public, "/public/stream?streams=btcusdt@depth20@100ms");
        // Down-reason categories for the chip face.
        assert_eq!(of_down_reason("handshake HTTP/1.1 451", true), "地區封鎖");
        assert_eq!(of_down_reason("no such market on Lighter", false), "no market");
        assert_eq!(of_down_reason("ws idle 45s, reconnect", true), "逾時");
        assert_eq!(of_down_reason("", false), "down");
        // Proxy URL parse for the WS CONNECT tunnel.
        assert_eq!(
            parse_proxy_url("http://127.0.0.1:3128"),
            Some(("127.0.0.1:3128".into(), None))
        );
        assert_eq!(
            parse_proxy_url("http://user:pass@proxy.example:8080/"),
            Some(("proxy.example:8080".into(), Some("user:pass".into())))
        );
        assert_eq!(
            parse_proxy_url("http://proxy.example"),
            Some(("proxy.example:8080".into(), None))
        );
        assert_eq!(parse_proxy_url("socks5://127.0.0.1:1080"), None);
        assert_eq!(parse_proxy_url(""), None);
    }
    #[test]
    fn of_mixed_footprint_and_book_merge() {
        // Sigma: BN sell + HYPE buy in same candle/bucket sum.
        let trades = vec![
            TradePrint { ts: 60_500, px: 100.0, sz: 2.0, buy: true, src: 3 },
            TradePrint { ts: 61_000, px: 101.0, sz: 1.0, buy: false, src: 0 },
            TradePrint { ts: 62_000, px: 100.0, sz: 1.0, buy: true, src: 1 },
        ];
        let fp = aggregate_footprint(&trades, 60_000, 25.0, 60_000, 120_000);
        let cell = fp[&(60_000, 4)];
        assert!((cell.0 - 300.0).abs() < 1e-9);
        assert!((cell.1 - 101.0).abs() < 1e-9);
        // DOM bucket merge: quantities + counts add.
        let b1 = [BookLevel { px: 100.0, sz: 1.0, n: 2 }];
        let a1 = [BookLevel { px: 126.0, sz: 1.0, n: 1 }];
        let b2 = [BookLevel { px: 110.0, sz: 3.0, n: 4 }, BookLevel { px: 80.0, sz: 1.0, n: 1 }];
        let a2 = [BookLevel { px: 130.0, sz: 2.0, n: 3 }];
        let (bids, asks) = merge_books_bucket(&[(&b1, &a1), (&b2, &a2)], 25.0);
        assert_eq!(bids.len(), 2);
        assert_eq!(bids[0].px, 100.0);
        assert!((bids[0].sz - 4.0).abs() < 1e-9);
        assert_eq!(bids[0].n, 6);
        assert_eq!(asks.len(), 1);
        assert!((asks[0].sz - 3.0).abs() < 1e-9);
    }
    #[test]
    fn of_bn_okx_parsers() {
        let bn = parse_bn_message(
            r#"{"stream":"btcusdt@aggTrade","data":{"e":"aggTrade","p":"100.5","q":"2","T":123,"m":true}}"#,
            999,
        );
        match bn {
            Some(OfEvent::Trades(t)) => {
                assert_eq!(t.len(), 1);
                assert!(!t[0].buy); // m=true: taker sold
                assert_eq!(t[0].src, 0);
            }
            other => panic!("bn aggTrade: {other:?}"),
        }
        let bn_book = parse_bn_message(
            r#"{"stream":"btcusdt@depth20@100ms","data":{"lastUpdateId":1,"bids":[["100","1.5"]],"asks":[["101","2"]]}}"#,
            999,
        );
        match bn_book {
            Some(OfEvent::Book { bids, asks, ts }) => {
                assert_eq!(ts, 999);
                assert_eq!(bids[0].sz, 1.5);
                assert_eq!(asks[0].px, 101.0);
            }
            other => panic!("bn depth: {other:?}"),
        }
        let okx = parse_okx_message(
            r#"{"arg":{"channel":"trades","instId":"BTC-USDT-SWAP"},"data":[{"px":"100","sz":"10","side":"buy","ts":"555"}]}"#,
            "BTC",
        );
        match okx {
            Some(OfEvent::Trades(t)) => {
                assert!(t[0].buy);
                assert!((t[0].sz - 0.1).abs() < 1e-9); // 10 contracts x 0.01
            }
            other => panic!("okx trades: {other:?}"),
        }
        let okx_book = parse_okx_message(
            r#"{"arg":{"channel":"books5","instId":"ETH-USDT-SWAP"},"data":[{"bids":[["100","10","0","3"]],"asks":[["101","20","0","4"]],"ts":"777"}]}"#,
            "ETH",
        );
        match okx_book {
            Some(OfEvent::Book { bids, asks, ts }) => {
                assert_eq!(ts, 777);
                assert!((bids[0].sz - 1.0).abs() < 1e-9); // 10 x 0.1
                assert_eq!(asks[0].n, 4);
            }
            other => panic!("okx book: {other:?}"),
        }
        assert_eq!(parse_okx_message(r#"{"event":"subscribe"}"#, "BTC"), None);
    }
    #[test]
    fn of_lit_market_and_book_delta() {
        assert_eq!(
            lit_market_id(r#"[{"symbol":"ETH","market_id":0},{"symbol":"BTC","market_id":1}]"#, "BTC"),
            Some(1)
        );
        assert_eq!(
            lit_market_id(r#"{"order_books":[{"symbol":"ETH","market_id":0}]}"#, "xyz:ETH"),
            Some(0)
        );
        assert_eq!(lit_market_id(r#"[{"symbol":"ETH","market_id":0}]"#, "DOGE"), None);
        assert_eq!(lit_market_id("not json", "BTC"), None);
        let (snap, bids, asks, nonce, _) = parse_lit_book(
            r#"{"type":"subscribed/order_book","channel":"order_book:1","order_book":{"bids":[{"price":"100","size":"1"}],"asks":[{"price":"101","size":"2"}],"nonce":10}}"#,
        )
        .unwrap();
        assert!(snap);
        let mut book = LitBook::default();
        book.apply_snapshot(&bids, &asks, nonce);
        let (snap2, db, da, n2, begin) = parse_lit_book(
            r#"{"type":"update/order_book","channel":"order_book:1","order_book":{"bids":[{"price":"100","size":"0"},{"price":"99","size":"3"}],"asks":[],"nonce":11,"begin_nonce":10}}"#,
        )
        .unwrap();
        assert!(!snap2);
        assert!(book.apply_delta(&db, &da, n2, begin));
        let (b, a) = book.levels(20);
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].px, 99.0);
        assert_eq!(a[0].px, 101.0);
        // Gap: begin_nonce != held nonce -> resync signal.
        assert!(!book.apply_delta(&[], &[], Some(13), Some(12)));
        let trades = parse_lit_trades(
            r#"{"type":"update/trade","channel":"trade:1","trades":[{"price":"100","size":"0.5","is_maker_ask":true,"timestamp":1700000000}]}"#,
            0,
        )
        .unwrap();
        assert!(trades[0].buy);
        assert_eq!(trades[0].ts, 1_700_000_000_000);
        // No side info: skipped, never guessed.
        assert_eq!(
            parse_lit_trades(
                r#"{"channel":"trade:1","trades":[{"price":"100","size":"1","timestamp":1}]}"#,
                0
            ),
            None
        );
    }

    #[test]
    fn data_card_layout_order_move_and_migration() {
        // Default order; strip always shows all six
        // (2.10.32: no mask can hide a cell).
        let d = DataCardLayout::default();
        assert_eq!(d.order, [0, 1, 2, 3, 4, 5]);
        assert_eq!(d.strip_cards(), DataCard::ALL);
        // Order parse: valid permutation kept, bad DB
        // values (dup / short / unknown / empty) fall
        // back to the default order -- a stale 2.10.31
        // row or hand-edited value never breaks the
        // strip. (The old data_cards / data_card_density
        // keys are not read at all any more.)
        assert_eq!(
            DataCardLayout::parse_order(Some("funding,liq,cvd,oi,trades,screener")),
            [5, 0, 1, 2, 3, 4]
        );
        assert_eq!(DataCardLayout::parse_order(Some("liq,liq,cvd,oi,trades,screener")), [0, 1, 2, 3, 4, 5]);
        assert_eq!(DataCardLayout::parse_order(Some("liq,cvd")), [0, 1, 2, 3, 4, 5]);
        assert_eq!(DataCardLayout::parse_order(Some("x,y,z,a,b,c")), [0, 1, 2, 3, 4, 5]);
        assert_eq!(DataCardLayout::parse_order(Some("")), [0, 1, 2, 3, 4, 5]);
        assert_eq!(DataCardLayout::parse_order(Some("none")), [0, 1, 2, 3, 4, 5]);
        assert_eq!(DataCardLayout::parse_order(None), [0, 1, 2, 3, 4, 5]);
        assert_eq!(
            DataCardLayout::order_key([5, 0, 1, 2, 3, 4]),
            "funding,liq,cvd,oi,trades,screener"
        );
        // Round trip: order -> key -> parse is identity
        // (what save_data_cards writes is what startup
        // reads back).
        let mut l = DataCardLayout::from_db(Some("funding,liq,cvd,oi,trades,screener"));
        assert_eq!(
            l.strip_cards(),
            [
                DataCard::Funding,
                DataCard::Liq,
                DataCard::Cvd,
                DataCard::Oi,
                DataCard::Trades,
                DataCard::Screener
            ]
        );
        assert_eq!(
            DataCardLayout::parse_order(Some(&DataCardLayout::order_key(l.order))),
            l.order
        );
        // Chevron move: swap with neighbour, ends stop,
        // no wrap; persisted order reflects the swap.
        assert!(l.move_card(DataCard::Liq, -1));
        assert_eq!(l.order, [0, 5, 1, 2, 3, 4]);
        assert!(!l.move_card(DataCard::Liq, -1), "left end stops");
        assert!(l.move_card(DataCard::Screener, -1));
        assert_eq!(l.order, [0, 5, 1, 2, 4, 3]);
        assert!(!l.move_card(DataCard::Trades, 1), "right end stops");
        assert_eq!(
            DataCardLayout::order_key(l.order),
            "liq,funding,cvd,oi,screener,trades"
        );
    }

    #[test]
    fn data_card_strip_cells_equal_split() {
        // Six equal cells, gaps accounted, last cell
        // flush with the strip's right edge.
        let strip = (100.0, 800.0, 1200.0, 46.0);
        let cells = card_strip_cells(strip, 8.0);
        let w = cells[0].2;
        for (i, c) in cells.iter().enumerate() {
            assert_eq!(c.2, w, "cell {i} same width");
            assert_eq!(c.1, 800.0);
            assert_eq!(c.3, 46.0);
            if i > 0 {
                let prev = cells[i - 1];
                assert!((c.0 - (prev.0 + prev.2) - 8.0).abs() < 0.001, "gap {i}");
            }
        }
        assert!((cells[0].0 - 100.0).abs() < 0.001);
        assert!((cells[5].0 + cells[5].2 - 1300.0).abs() < 0.001, "flush right");
        // Narrow strip still splits evenly, never negative.
        let narrow = card_strip_cells((0.0, 0.0, 600.0, 46.0), 8.0);
        assert!(narrow.iter().all(|c| c.2 > 90.0));
        assert!((narrow[5].0 + narrow[5].2 - 600.0).abs() < 0.001);
    }

    #[test]
    fn data_card_float_rect_clamps_and_clears_strip() {
        // Data area 1200x700 at (100,100), strip top at
        // y=754 (46px strip at the bottom), gap 8.
        let bounds = (100.0, 100.0, 1200.0, 700.0);
        let strip = (100.0, 754.0, 1200.0, 46.0);
        let cells = card_strip_cells(strip, 8.0);
        let left = card_float_rect(cells[0], strip.1, bounds, 8.0);
        let mid = card_float_rect(cells[2], strip.1, bounds, 8.0);
        let right = card_float_rect(cells[5], strip.1, bounds, 8.0);
        for (name, r) in [("left", left), ("mid", mid), ("right", right)] {
            // Inside bounds horizontally, never off-screen.
            assert!(r.0 >= bounds.0, "{name} left inside");
            assert!(r.0 + r.2 <= bounds.0 + bounds.2 + 0.001, "{name} right inside");
            // Above the strip: bottom clears strip top
            // by the gap, strip stays hoverable.
            assert!((r.1 + r.3 - (strip.1 - 8.0)).abs() < 0.001, "{name} above strip");
            assert!(r.1 >= bounds.1, "{name} top inside");
            // Readable size, not full-screen.
            assert!(r.2 >= 400.0 && r.2 <= 580.0, "{name} width {}", r.2);
            assert!(r.3 >= 280.0 && r.3 <= 400.0, "{name} height {}", r.3);
            assert!(r.2 < bounds.2 && r.3 < bounds.3, "{name} not fullscreen");
        }
        // Edge cells clamp to the bounds edges; the
        // middle cell centres on its cell.
        assert!((left.0 - bounds.0).abs() < 0.001, "left clamped to edge");
        assert!((right.0 + right.2 - (bounds.0 + bounds.2)).abs() < 0.001, "right clamped");
        let mid_cx = cells[2].0 + cells[2].2 / 2.0;
        assert!(((mid.0 + mid.2 / 2.0) - mid_cx).abs() < 0.001, "mid centred on cell");
        // Short window: height shrinks to fit above the
        // strip instead of running off the top.
        let short_bounds = (0.0, 0.0, 900.0, 420.0);
        let short_strip = (0.0, 374.0, 900.0, 46.0);
        let short_cells = card_strip_cells(short_strip, 8.0);
        let r = card_float_rect(short_cells[0], short_strip.1, short_bounds, 8.0);
        assert!(r.1 >= 0.0 && r.1 + r.3 <= short_strip.1 - 8.0 + 0.001);
    }

    #[test]
    fn data_card_hover_dwell_switch_keep_close_blocked() {
        let mut h = CardHover::default();
        // Sweeping across: candidate only, no flash
        // before the dwell elapses.
        assert_eq!(h.update(Some(DataCard::Cvd), false, false, 10.0), None);
        assert_eq!(h.update(Some(DataCard::Oi), false, false, 10.05), None);
        assert!(h.pending_in(10.05).is_some());
        // Dwell on one cell opens it.
        assert_eq!(h.update(Some(DataCard::Oi), false, false, 10.15), Some(DataCard::Oi));
        // Moving to another cell switches instantly.
        assert_eq!(
            h.update(Some(DataCard::Funding), false, false, 10.16),
            Some(DataCard::Funding)
        );
        // Pointer up into the floating card: stays open
        // indefinitely.
        assert_eq!(h.update(None, true, false, 11.0), Some(DataCard::Funding));
        assert_eq!(h.update(None, true, false, 12.0), Some(DataCard::Funding));
        // Leaving strip + float: grace, then close.
        assert_eq!(h.update(None, false, false, 12.10), Some(DataCard::Funding));
        assert_eq!(h.update(None, false, false, 12.30), None);
        // Re-enter during grace keeps it open (no flicker).
        assert_eq!(h.update(Some(DataCard::Liq), false, false, 13.0), None);
        assert_eq!(h.update(Some(DataCard::Liq), false, false, 13.10), Some(DataCard::Liq));
        assert_eq!(h.update(None, false, false, 13.15), Some(DataCard::Liq));
        assert_eq!(h.update(Some(DataCard::Liq), false, false, 13.20), Some(DataCard::Liq));
        assert_eq!(h.update(None, false, false, 13.60), None);
        // Blocked (menu/picker/context open): closes at
        // once and never opens under the layer.
        assert_eq!(h.update(Some(DataCard::Cvd), false, false, 14.0), None);
        assert_eq!(h.update(Some(DataCard::Cvd), false, false, 14.10), Some(DataCard::Cvd));
        assert_eq!(h.update(Some(DataCard::Cvd), false, true, 14.11), None);
        assert_eq!(h.update(Some(DataCard::Cvd), false, true, 14.30), None);
        // After unblock the dwell starts fresh.
        assert_eq!(h.update(Some(DataCard::Cvd), false, false, 14.31), None);
        assert_eq!(h.update(Some(DataCard::Cvd), false, false, 14.41), Some(DataCard::Cvd));
        h.close();
        assert_eq!(h.open, None);
        assert_eq!(h.pending_in(14.41), None);
    }

    fn tp(ts: i64, px: f64, sz: f64, buy: bool) -> TradePrint {
        TradePrint { ts, px, sz, buy, src: 3 }
    }

    #[test]
    fn cvd_series_and_summary() {
        let trades = vec![
            tp(0, 100.0, 2.0, true),       // +200
            tp(30_000, 100.0, 1.0, false), // -100
            tp(61_000, 100.0, 3.0, true),  // +300
            tp(62_000, 0.0, 5.0, true),    // invalid, skipped
        ];
        let s = cvd_summary(&trades);
        assert_eq!(s.cum, 400.0);
        assert_eq!(s.buy_notional, 500.0);
        assert_eq!(s.sell_notional, 100.0);
        assert_eq!(s.n, 3);
        let series = cvd_series(&trades, 60_000);
        assert_eq!(series, vec![(0, 0.0), (0, 100.0), (60_000, 400.0)]);
        assert!(cvd_series(&[], 60_000).is_empty());
        assert!(cvd_series(&trades, 0).is_empty());
    }

    #[test]
    fn oi_and_funding_math() {
        assert_eq!(oi_notional(10.0, 100.0), 1000.0);
        assert_eq!(oi_notional(0.0, 100.0), 0.0);
        assert_eq!(oi_change_pct(1000.0, 1100.0), Some(10.000000000000009));
        assert_eq!(oi_change_pct(0.0, 1100.0), None);
        let (h1, h8, apr) = funding_rates(0.0001);
        assert!((h1 - 0.0001).abs() < 1e-12);
        assert!((h8 - 0.0008).abs() < 1e-12);
        assert!((apr - 0.876).abs() < 1e-9);
        let (n1, _, napr) = funding_rates(-0.0002);
        assert!(n1 < 0.0 && napr < 0.0);
    }

    #[test]
    fn big_trades_top_and_threshold() {
        let mut trades: Vec<TradePrint> = (0..10)
            .map(|i| tp(i * 1000, 100.0, 1.0, i % 2 == 0))
            .collect();
        trades.push(tp(99_000, 100.0, 50.0, true)); // 5000
        trades.push(tp(98_000, 100.0, 20.0, false)); // 2000
        let (top, median, threshold) = big_trades(&trades, 3);
        assert_eq!(top.len(), 3);
        assert_eq!(top[0].px * top[0].sz, 5000.0);
        assert_eq!(top[1].px * top[1].sz, 2000.0);
        assert_eq!(median, 100.0);
        assert_eq!(threshold, 800.0);
        // Too few prints: no threshold judgement.
        let (_, _, th) = big_trades(&trades[..3], 3);
        assert!(th.is_infinite());
        assert!(big_trades(&[], 3).0.is_empty());
    }

    fn mkt(coin: &str, price: f64, prev: f64, vol: f64, funding: f64) -> Market {
        Market {
            coin: coin.to_string(),
            price,
            prev_day_px: prev,
            day_volume: vol,
            funding,
            open_interest: 0.0,
            day_high: 0.0,
            day_low: 0.0,
        }
    }

    #[test]
    fn screener_and_funding_extremes_rank() {
        let markets = vec![
            mkt("AAA", 110.0, 100.0, 3_000_000.0, 0.0001), // +10%
            mkt("BBB", 99.0, 100.0, 50_000_000.0, -0.001), // -1%, huge vol, extreme funding
            mkt("CCC", 101.0, 100.0, 2_000_000.0, 0.0002),
            mkt("DDD", 0.0, 100.0, 9_000_000.0, 0.01), // invalid price, excluded
        ];
        let rows = screener_rank(&markets, 3);
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|r| r.coin != "DDD"));
        // Scores are ordered and bounded.
        assert!(rows[0].score >= rows[1].score && rows[1].score >= rows[2].score);
        assert!(rows.iter().all(|r| (0.0..=1.0).contains(&r.score)));
        // AAA has the top |24h%| percentile (50% weight).
        assert_eq!(rows[0].coin, "AAA");
        assert!((rows[0].chg24_pct - 10.0).abs() < 1e-9);
        assert!(screener_rank(&[], 5).is_empty());
        let ex = funding_extremes(&markets, 2);
        assert_eq!(ex[0], ("BBB".to_string(), -0.001));
        assert_eq!(ex[1], ("CCC".to_string(), 0.0002));
    }

    #[test]
    fn bn_force_order_parse_and_summary() {
        // Combined-stream wrapper, SELL = long liquidated,
        // average price wins over order price.
        let p = parse_bn_force_order(
            r#"{"stream":"btcusdt@forceOrder","data":{"e":"forceOrder","E":1700000000000,"o":{"s":"BTCUSDT","S":"SELL","o":"LIMIT","f":"IOC","q":"0.500","p":"97000","ap":"96950.5","X":"FILLED","l":"0.500","z":"0.500","T":1700000000123}}}"#,
        )
        .unwrap();
        assert!(p.long_liquidated);
        assert_eq!(p.px, 96950.5);
        assert_eq!(p.sz, 0.5);
        assert_eq!(p.ts, 1700000000123);
        // BUY = short liquidated; ap absent falls back to p.
        let p2 = parse_bn_force_order(
            r#"{"e":"forceOrder","o":{"S":"BUY","q":"2","p":"100","T":5}}"#,
        )
        .unwrap();
        assert!(!p2.long_liquidated);
        assert_eq!(p2.notional(), 200.0);
        // Ordinary trades / junk never parse as liquidations.
        assert!(parse_bn_force_order(r#"{"e":"aggTrade","p":"1","q":"1"}"#).is_none());
        assert!(parse_bn_force_order("not json").is_none());
        assert_eq!(bn_force_order_path("BTC"), "/market/stream?streams=btcusdt@forceOrder");
        assert_eq!(bn_force_order_path("xyz:NVDA"), "/market/stream?streams=nvdausdt@forceOrder");
        let prints = vec![
            LiqPrint { ts: 1_000, px: 100.0, sz: 2.0, long_liquidated: true },
            LiqPrint { ts: 2_000, px: 100.0, sz: 1.0, long_liquidated: false },
            LiqPrint { ts: 10, px: 100.0, sz: 9.0, long_liquidated: true },
        ];
        // 1.5s window at t=2000 keeps the first two only.
        assert_eq!(liq_summary(&prints, 2_000, 1_500), (200.0, 100.0, 2));
    }
    #[test]
    fn click_intent_single_selects_double_opens() {
        assert_eq!(click_intent(false, false), 0);
        assert_eq!(click_intent(true, false), 1);
        // Second click of a double reports both; open wins.
        assert_eq!(click_intent(true, true), 2);
        assert_eq!(click_intent(false, true), 2);
    }
}
