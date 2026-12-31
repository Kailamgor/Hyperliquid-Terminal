use crate::db::Db;
use crate::model::{parse_sidebar_order, sidebar_order_key, GridMode, Scope, SidebarItem, SortMode};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Zh,
    En,
}
impl Lang {
    pub fn key(self) -> &'static str {
        match self {
            Lang::Zh => "zh",
            Lang::En => "en",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeMode {
    Light,
    Dark,
    System,
}
impl ThemeMode {
    pub fn key(self) -> &'static str {
        match self {
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
            ThemeMode::System => "system",
        }
    }
}

/// UI accent colour (2.5): default is the original teal-green.
/// Applies to UI chrome only (nav active, segmented highlight,
/// buttons, ticker hover, progress) — candle/volume/24h% red-green
/// are semantic and never change with the accent.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AccentColor {
    Teal,
    Blue,
    Purple,
    Orange,
    Pink,
    Cyan,
    Gold,
}
impl AccentColor {
    pub const ALL: [AccentColor; 7] = [
        AccentColor::Teal,
        AccentColor::Blue,
        AccentColor::Purple,
        AccentColor::Orange,
        AccentColor::Pink,
        AccentColor::Cyan,
        AccentColor::Gold,
    ];
    pub fn key(self) -> &'static str {
        match self {
            AccentColor::Teal => "teal",
            AccentColor::Blue => "blue",
            AccentColor::Purple => "purple",
            AccentColor::Orange => "orange",
            AccentColor::Pink => "pink",
            AccentColor::Cyan => "cyan",
            AccentColor::Gold => "gold",
        }
    }
    pub fn from_key(v: &str) -> AccentColor {
        match v {
            "blue" => AccentColor::Blue,
            "purple" => AccentColor::Purple,
            "orange" => AccentColor::Orange,
            "pink" => AccentColor::Pink,
            "cyan" => AccentColor::Cyan,
            "gold" => AccentColor::Gold,
            _ => AccentColor::Teal,
        }
    }
    /// Preset hue degrees (2.9.29): the custom colour slider
    /// starts from the old preset's hue when migrating.
    pub fn hue(self) -> i64 {
        match self {
            AccentColor::Teal => 172,
            AccentColor::Blue => 217,
            AccentColor::Purple => 271,
            AccentColor::Orange => 25,
            AccentColor::Pink => 330,
            AccentColor::Cyan => 189,
            AccentColor::Gold => 45,
        }
    }
    /// Nearest preset to a custom hue (for older builds that
    /// only read the accent key).
    pub fn nearest_hue(hue: i64) -> AccentColor {
        let h = hue.rem_euclid(360);
        AccentColor::ALL
            .into_iter()
            .min_by_key(|a| {
                let d = (a.hue() - h).abs();
                d.min(360 - d)
            })
            .unwrap_or(AccentColor::Teal)
    }
    /// (dark-theme, light-theme) RGB. Teal is the pre-2.5 accent.
    pub fn rgb(self) -> ((u8, u8, u8), (u8, u8, u8)) {
        match self {
            AccentColor::Teal => ((45, 212, 191), (13, 148, 136)),
            AccentColor::Blue => ((96, 165, 250), (37, 99, 235)),
            AccentColor::Purple => ((192, 132, 252), (147, 51, 234)),
            AccentColor::Orange => ((251, 146, 60), (234, 88, 12)),
            AccentColor::Pink => ((244, 114, 182), (219, 39, 119)),
            AccentColor::Cyan => ((34, 211, 238), (8, 145, 178)),
            AccentColor::Gold => ((250, 204, 21), (202, 138, 4)),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChartType {
    Candle,
    Line,
}
impl ChartType {
    pub fn key(self) -> &'static str {
        match self {
            ChartType::Candle => "candle",
            ChartType::Line => "line",
        }
    }
}

/// Text-size tier: fixed Small/Medium/Large, or Auto (scales smoothly
/// with the window size, clamped). Replaces the old free font_scale
/// slider (0.8–1.4) in 2.3.0; old values migrate to the nearest tier.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FontSize {
    Auto,
    Small,
    Medium,
    Large,
}
impl FontSize {
    pub fn key(self) -> &'static str {
        match self {
            FontSize::Auto => "auto",
            FontSize::Small => "small",
            FontSize::Medium => "medium",
            FontSize::Large => "large",
        }
    }
    pub fn from_key(v: &str) -> FontSize {
        match v {
            "small" => FontSize::Small,
            "medium" => FontSize::Medium,
            "large" => FontSize::Large,
            _ => FontSize::Auto,
        }
    }
    /// Fixed-tier scale (pixels-per-point multiplier). Auto is computed
    /// from the window size in the GUI layer; this returns its base.
    pub fn fixed_scale(self) -> f32 {
        match self {
            FontSize::Small => 0.9,
            FontSize::Medium => 1.0,
            FontSize::Large => 1.15,
            FontSize::Auto => 1.0,
        }
    }
    /// Migrate a pre-2.3.0 free font_scale (0.8–1.4) to nearest tier.
    pub fn from_legacy_scale(scale: f32) -> FontSize {
        if scale <= 0.92 {
            FontSize::Small
        } else if scale < 1.08 {
            FontSize::Medium
        } else {
            FontSize::Large
        }
    }
    /// Auto scale for a window of `width_px` physical pixels: 1.0 at
    /// the 1440px design width, clamped so text never gets silly.
    pub fn auto_scale(width_px: f32) -> f32 {
        (width_px / 1440.0).clamp(0.85, 1.25)
    }
}

/// Wall line points: any value 60..=180 since 2.5 (mouse wheel on
/// the Wall page wheel adjusts reversed 10/notch since 2.9.7). 60/90/180 stay as quick
/// presets (settings page segmented, Up/Down keys, toolbar ▲▼).
pub const POINT_CHOICES: [usize; 3] = [60, 90, 180];
pub const POINTS_MIN: usize = 60;
pub const POINTS_MAX: usize = 180;

pub fn clamp_points(v: usize) -> usize {
    v.clamp(POINTS_MIN, POINTS_MAX)
}

/// Jump to the next preset tier up/down (60 -> 90 -> 180, wrapping).
/// From a fine-tuned value it goes to the nearest tier in that
/// direction (73 up -> 90, 73 down -> 60). `dir` +1 = up, -1 = down.
pub fn cycle_points(current: usize, dir: i32) -> usize {
    if dir >= 0 {
        POINT_CHOICES
            .iter()
            .copied()
            .find(|p| *p > current)
            .unwrap_or(POINT_CHOICES[POINT_CHOICES.len() - 1]) // 2.9.17: ends stop
    } else {
        POINT_CHOICES
            .iter()
            .rev()
            .copied()
            .find(|p| *p < current)
            .unwrap_or(POINT_CHOICES[0]) // 2.9.17: ends stop
    }
}

/// One mouse-wheel notch in egui raw scroll points: winit reports
/// LineDelta ±1 per notch on Windows and egui multiplies lines by
/// line_scroll_speed = 40, so one notch = 40 raw points.
pub const WHEEL_NOTCH_PX: f32 = 40.0;

/// Apply accumulated wheel scroll to the Single shown-candle count:
/// ±1 per notch (accum sign already oriented by caller), clamped
/// to 60..=180. Wall points use wall_wheel_points instead (2.9.7).
/// Returns (new_points, leftover_accumulator). Leftover in the
/// clamped direction is discarded so reversing at the limit reacts
/// on the very next notch instead of eating stored scroll.
pub fn wheel_points(current: usize, accum_px: f32) -> (usize, f32) {
    let steps = (accum_px / WHEEL_NOTCH_PX).trunc() as i32;
    if steps == 0 {
        return (clamp_points(current), accum_px);
    }
    let mut remainder = accum_px - steps as f32 * WHEEL_NOTCH_PX;
    let next = clamp_points((current as i32 + steps).max(0) as usize);
    if (next == POINTS_MAX && steps > 0) || (next == POINTS_MIN && steps < 0) {
        remainder = 0.0;
    }
    (next, remainder)
}

/// Wall points per wheel notch (2.9.7, user-set): direction
/// REVERSED vs pre-2.9.7 and 10 points per notch — wheel up
/// (positive raw accum) = -10 points, wheel down = +10, clamped
/// to 60..=180. Same remainder/clamp rules as wheel_points.
pub const WALL_WHEEL_POINTS_PER_NOTCH: i32 = 10;

/// Points +/- shortcut (2.9.21): same 10-point step as one Wall
/// wheel notch; dir +1 = '+' key, -1 = '-' key, clamped 60..=180.
pub fn points_key_step(current: usize, dir: i32) -> usize {
    clamp_points((current as i32 + dir.signum() * WALL_WHEEL_POINTS_PER_NOTCH).max(0) as usize)
}

pub fn wall_wheel_points(current: usize, accum_px: f32) -> (usize, f32) {
    let steps = (accum_px / WHEEL_NOTCH_PX).trunc() as i32;
    if steps == 0 {
        return (clamp_points(current), accum_px);
    }
    let mut remainder = accum_px - steps as f32 * WHEEL_NOTCH_PX;
    let delta = -steps * WALL_WHEEL_POINTS_PER_NOTCH;
    let next = clamp_points((current as i32 + delta).max(0) as usize);
    if (next == POINTS_MAX && delta > 0) || (next == POINTS_MIN && delta < 0) {
        remainder = 0.0;
    }
    (next, remainder)
}

/// Retention migration (2.4): SQL is now a long-term cache, so the old
/// dashboard default (3 days, or no stored value) becomes 180 days,
/// once. A deliberate non-default value is kept (clamped to 1..=180).
/// Retention days; 0 = unlimited (2.9.19), never pruned.
pub const RETENTION_UNLIMITED: i64 = 0;

pub fn migrate_retention(stored: Option<i64>, already_migrated: bool) -> i64 {
    if already_migrated {
        return match stored {
            Some(0) => RETENTION_UNLIMITED,
            other => other.unwrap_or(180).clamp(1, 180),
        };
    }
    match stored {
        None => 180,
        Some(3) => 180, // pre-2.4 default
        Some(0) => RETENTION_UNLIMITED,
        Some(v) => v.clamp(1, 180),
    }
}

/// Database size cap (2.10.50, Yip: "限制大小
/// 300mb 500mb 1gb"): the on-disk DB file (main +
/// WAL) is kept at or under this many MiB by the
/// background maintenance thread -- free pages are
/// reclaimed first, then oldest candles are deleted
/// in batches (newest 300 per series always kept;
/// settings / watchlist / smart-money / rank history
/// never touched). Discrete choices, so the settings
/// page uses a dropdown, not a slider. Default
/// 500 MiB: the protected floor (newest 300 x every
/// stored series) plus the live working set (top-48
/// 1m newest 24h, top-100 5m) fits with room to
/// spare, while 300 MiB would start trimming 5m
/// history the retention setting promises; 1 GiB
/// keeps close to the full 180-day 5m cache.
pub const DB_CAP_OPTIONS_MB: [i64; 3] = [300, 500, 1024];
pub const DB_CAP_DEFAULT_MB: i64 = 500;

pub fn normalize_db_cap_mb(v: i64) -> i64 {
    // Nearest offered option; anything unrecognised
    // (old/corrupt stored value) lands on the default
    // side rather than an unlisted cap.
    match v {
        300 => 300,
        1024 => 1024,
        _ => DB_CAP_DEFAULT_MB,
    }
}

/// Bottom-right clock text size (2.9.30): fixed points, no
/// separate setting -- it follows the global text size scale
/// (pixels_per_point), just set larger than body text.
pub const CLOCK_FONT_PT: f32 = 17.0;

/// Custom text size (2.9.29): percent slider used when the
/// Auto toggle is off; Auto on = slider greyed, scale follows
/// the window width (FontSize::auto_scale).
pub const FONT_PCT_MIN: i64 = 80;
pub const FONT_PCT_MAX: i64 = 140;
pub fn clamp_font_pct(v: i64) -> i64 {
    v.clamp(FONT_PCT_MIN, FONT_PCT_MAX)
}

/// Custom accent colour (2.9.29): hue slider 0..=359 replaces
/// the fixed colour dots; saturation/lightness are fixed per
/// theme so any hue stays readable on the app background.
pub fn clamp_hue(v: i64) -> i64 {
    v.rem_euclid(360)
}
pub fn hsl_to_rgb(hue: i64, sat: f32, light: f32) -> (u8, u8, u8) {
    let h = clamp_hue(hue) as f32 / 60.0;
    let c = (1.0 - (2.0 * light - 1.0).abs()) * sat;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let m = light - c / 2.0;
    let (r, g, b) = if h < 1.0 {
        (c, x, 0.0)
    } else if h < 2.0 {
        (x, c, 0.0)
    } else if h < 3.0 {
        (0.0, c, x)
    } else if h < 4.0 {
        (0.0, x, c)
    } else if h < 5.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    (
        ((r + m) * 255.0).round() as u8,
        ((g + m) * 255.0).round() as u8,
        ((b + m) * 255.0).round() as u8,
    )
}
/// Accent RGB for a hue on dark / light theme.
pub fn accent_rgb_for_hue(hue: i64, dark: bool) -> (u8, u8, u8) {
    if dark {
        hsl_to_rgb(hue, 0.85, 0.58) // neon main (2.10.23)
    } else {
        hsl_to_rgb(hue, 0.62, 0.36) // chosen = site-wide main (2.10.23)
    }
}

/// Hold-to-confirm duration (2.9.17): the settings page
/// top-right button must be held this long to apply the draft;
/// a plain click does nothing.
pub const HOLD_CONFIRM_SECS: f64 = 0.8;

/// Hold progress 0..=1 from press start to now (seconds).
pub fn hold_progress(start: f64, now: f64) -> f32 {
    if now <= start {
        return 0.0;
    }
    crate::model::hold_frac((now - start) as f32, HOLD_CONFIRM_SECS as f32)
}

/// All user settings, persisted in the SQLite `settings` table.
/// Wall shows 24 cells per page over the whole pool (2.10.40).
/// Volume-bar colour mode (2.9.47): follow candle
/// red/green, red/blue, or the theme accent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeColor { RedGreen, RedBlue, Theme }
impl VolumeColor {
    pub fn key(self)->&'static str{match self{VolumeColor::RedGreen=>"red_green",VolumeColor::RedBlue=>"red_blue",VolumeColor::Theme=>"theme"}}
    pub fn from_key(k:&str)->Self{match k{"red_blue"=>VolumeColor::RedBlue,"theme"=>VolumeColor::Theme,_=>VolumeColor::RedGreen}}
    pub const ALL:[VolumeColor;3]=[VolumeColor::RedGreen,VolumeColor::RedBlue,VolumeColor::Theme];
}

#[derive(Clone, Debug)]
pub struct Settings {
    pub lang: Lang,
    pub theme: ThemeMode,
    pub default_scope: Scope,
    pub default_tf: String,
    pub chart_type: ChartType,
    pub columns: usize, // 0 = auto (6 wide / 4 narrow), else 4/6 — both divide 24
    pub refresh_secs: u64,
    pub points: usize, // wall line points: any 60..=180 (wheel up-10/down+10, presets 60/90/180)
    pub show_volume: bool,
    pub volume_color: VolumeColor,
    pub retention_days: i64,
    /// DB size cap in MiB (2.10.50): one of
    /// DB_CAP_OPTIONS_MB, enforced in the background.
    pub db_cap_mb: i64,
    /// DB slow mode (2.10.60, Yip: "新增db 慢速按鈕
    /// 模式"): background DB collection/writes run at
    /// the reduced pace in model::db_slow_params.
    /// Screen data, WS rendering and the visible lane
    /// are untouched; the 16 weight/sec cap and the
    /// 240/min HL-web reserve never move. Default off.
    pub db_slow_mode: bool,
    pub always_on_top: bool,
    pub start_maximized: bool,
    pub font_size: FontSize,
    /// Text size Auto toggle (2.9.29): on = scale follows the
    /// window width and the custom slider is greyed out;
    /// off = font_custom_pct slider rules. font_size is kept
    /// in sync (Auto / nearest tier) for older builds.
    pub font_auto: bool,
    /// Custom text size percent (2.9.29), 80..=140.
    pub font_custom_pct: i64,
    pub ticker_enabled: bool,
    /// Ticker hover card (2.10.12): mini candle + signals.
    pub ticker_hover_card: bool,
    pub ticker_speed: u64, // px per second
    pub grid_mode: GridMode,
    pub accent: AccentColor,
    /// Custom accent hue 0..=359 (2.9.29 slider); accent is
    /// kept as nearest preset for older builds.
    pub accent_hue: i64,
    /// List sort order (picker / List mode / watchlist), 2.7.
    pub sort_mode: SortMode,
    /// Watchlist coin ids in manual order (2.7), DB-persisted.
    pub watchlist: Vec<String>,
    /// Drag-reordered sidebar entries (2.9.1); Settings is pinned
    /// to the sidebar bottom and not part of this order.
    pub sidebar_order: Vec<SidebarItem>,
    /// Bottom shortcut hint bar (2.9.2), per-mode keys.
    pub show_shortcut_hints: bool,
    /// Bottom-right clock (2.9.26), shown in both Mini and
    /// Max mode; settings page toggle.
    pub show_clock: bool,
    /// Clock timezone (2.9.27): None = system local time,
    /// Some(minutes east of UTC) = fixed offset (no DST).
    pub clock_tz_min: Option<i32>,
    /// Wall auto-scroll over time (2.9.13): None = default by
    /// grid (1/4/8 on, 24 off); Some = user's manual toggle.
    pub wall_auto_scroll: Option<bool>,
    /// Dock monitor (2.9.44): stored work-rect key "l,t,r,b"
    /// physical px; empty = rightmost (old default).
    pub dock_monitor: String,
    /// Dock anchor (2.10.2, right side only): 2 top-right,
    /// 5 bottom-right. Legacy left/centre values migrate to
    /// the right corner on the same row. Default 2.
    pub dock_anchor: i64,
}

/// Right side only (2.10.2): top-right (2) / bottom-right
/// (5). Legacy left and centre anchors migrate to the
/// right corner on the same row.
pub fn normalize_dock_anchor(v: i64) -> i64 {
    match v {
        3 | 4 | 5 => 5,
        _ => 2,
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            lang: Lang::Zh,
            theme: ThemeMode::Dark,
            default_scope: Scope::Hl,
            default_tf: "15m".into(),
            chart_type: ChartType::Candle,
            columns: 0,
            refresh_secs: 20,
            points: 60,
            show_volume: true,
            volume_color: VolumeColor::RedGreen,
            retention_days: 180, // long-term SQL cache (2.4); newest 300/series always kept
            db_cap_mb: DB_CAP_DEFAULT_MB,
            db_slow_mode: false,
            always_on_top: false,
            start_maximized: false,
            font_size: FontSize::Auto,
            font_auto: true,
            font_custom_pct: 100,
            ticker_enabled: true,
            ticker_hover_card: true,
            ticker_speed: 60,
            grid_mode: GridMode::Wall24,
            accent: AccentColor::Teal,
            accent_hue: 172,
            sort_mode: SortMode::Volume,
            watchlist: Vec::new(),
            sidebar_order: SidebarItem::DEFAULT_ORDER.to_vec(),
            show_shortcut_hints: true,
            show_clock: true,
            clock_tz_min: None,
            wall_auto_scroll: None,
            dock_monitor: String::new(),
            dock_anchor: 2,
        }
    }
}

impl Settings {
    /// Effective wall auto-scroll: manual toggle wins, else
    /// default on for grid 1/4/8 and off for 24 (2.9.13).
    pub fn wall_auto_scroll_on(&self, grid: GridMode) -> bool {
        self.wall_auto_scroll.unwrap_or(grid != GridMode::Wall24)
    }

    /// Effective text scale (2.9.29): Auto toggle on follows
    /// the window width; off uses the custom percent slider.
    pub fn font_scale_for_width(&self, width_px: f32) -> f32 {
        if self.font_auto {
            FontSize::auto_scale(width_px)
        } else {
            clamp_font_pct(self.font_custom_pct) as f32 / 100.0
        }
    }

    /// Keep the legacy tier field in sync with the toggle +
    /// slider so older builds reading font_size stay sane.
    pub fn sync_font_tier(&mut self) {
        self.font_size = if self.font_auto {
            FontSize::Auto
        } else {
            FontSize::from_legacy_scale(clamp_font_pct(self.font_custom_pct) as f32 / 100.0)
        };
    }

    /// Settings-page draft (2.9.17): edits on the page are
    /// staged in a draft and only applied on Hold to confirm.
    /// True when the draft differs from `self` in any field the
    /// settings page can edit (watchlist / sort / grid etc. are
    /// edited elsewhere and never staged).
    pub fn page_draft_dirty(&self, draft: &Settings) -> bool {
        self.lang != draft.lang
            || self.theme != draft.theme
            || self.accent != draft.accent
            || self.accent_hue != draft.accent_hue
            || self.font_size != draft.font_size
            || self.font_auto != draft.font_auto
            || self.font_custom_pct != draft.font_custom_pct
            || self.ticker_enabled != draft.ticker_enabled
            || self.ticker_hover_card != draft.ticker_hover_card
            || self.show_shortcut_hints != draft.show_shortcut_hints
            || self.show_clock != draft.show_clock
            || self.clock_tz_min != draft.clock_tz_min
            || self.ticker_speed != draft.ticker_speed
            || self.default_scope != draft.default_scope
            || self.default_tf != draft.default_tf
            || self.points != draft.points
            || self.show_volume != draft.show_volume
            || self.volume_color != draft.volume_color
            || self.refresh_secs != draft.refresh_secs
            || self.retention_days != draft.retention_days
            || self.db_cap_mb != draft.db_cap_mb
            || self.db_slow_mode != draft.db_slow_mode
            || self.always_on_top != draft.always_on_top
            || self.start_maximized != draft.start_maximized
            || self.dock_monitor != draft.dock_monitor
            || self.dock_anchor != draft.dock_anchor
    }

    /// Copy only the settings-page fields from a confirmed
    /// draft into `self` (2.9.17); other fields keep their
    /// live values.
    pub fn apply_page_draft(&mut self, draft: &Settings) {
        self.lang = draft.lang;
        self.theme = draft.theme;
        self.accent = draft.accent;
        self.accent_hue = draft.accent_hue;
        self.font_size = draft.font_size;
        self.font_auto = draft.font_auto;
        self.font_custom_pct = draft.font_custom_pct;
        self.ticker_enabled = draft.ticker_enabled;
        self.ticker_hover_card = draft.ticker_hover_card;
        self.show_shortcut_hints = draft.show_shortcut_hints;
        self.show_clock = draft.show_clock;
        self.clock_tz_min = draft.clock_tz_min;
        self.ticker_speed = draft.ticker_speed;
        self.default_scope = draft.default_scope;
        self.default_tf = draft.default_tf.clone();
        self.points = draft.points;
        self.show_volume = draft.show_volume;
        self.volume_color = draft.volume_color;
        self.refresh_secs = draft.refresh_secs;
        self.retention_days = draft.retention_days;
        self.db_cap_mb = normalize_db_cap_mb(draft.db_cap_mb);
        self.db_slow_mode = draft.db_slow_mode;
        self.always_on_top = draft.always_on_top;
        self.start_maximized = draft.start_maximized;
        self.dock_monitor = draft.dock_monitor.clone();
        self.dock_anchor = normalize_dock_anchor(draft.dock_anchor);
    }

    /// Live preview (2.9.27): copy only the fields visible on
    /// the settings page itself (language / theme / accent /
    /// font / ticker / hints / clock) from the draft so edits
    /// show immediately. Data defaults (scope / TF / points /
    /// refresh / retention / system toggles) stay staged until
    /// Hold to confirm; leaving unconfirmed reverts the
    /// preview from the confirmed backup via this same copy.
    pub fn apply_preview_fields(&mut self, draft: &Settings) {
        self.lang = draft.lang;
        self.theme = draft.theme;
        self.accent = draft.accent;
        self.accent_hue = draft.accent_hue;
        self.font_size = draft.font_size;
        self.font_auto = draft.font_auto;
        self.font_custom_pct = draft.font_custom_pct;
        self.ticker_enabled = draft.ticker_enabled;
        self.ticker_hover_card = draft.ticker_hover_card;
        self.ticker_speed = draft.ticker_speed;
        self.show_shortcut_hints = draft.show_shortcut_hints;
        self.show_clock = draft.show_clock;
        self.clock_tz_min = draft.clock_tz_min;
    }

    pub fn load(db: &Db) -> Settings {
        let mut s = Settings::default();
        let get = |k: &str| db.get_setting(k);
        if let Some(v) = get("lang") {
            s.lang = if v == "en" { Lang::En } else { Lang::Zh };
        }
        if let Some(v) = get("theme") {
            s.theme = match v.as_str() {
                "light" => ThemeMode::Light,
                "system" => ThemeMode::System,
                _ => ThemeMode::Dark,
            };
        }
        if let Some(v) = get("default_scope") {
            s.default_scope = Scope::from_key(&v);
        }
        if let Some(v) = get("default_tf") {
            if crate::model::TIMEFRAMES.contains(&v.as_str()) {
                s.default_tf = v;
            }
        }
        if let Some(v) = get("chart_type") {
            s.chart_type = if v == "line" { ChartType::Line } else { ChartType::Candle };
        }
        if let Some(v) = get("columns") {
            // 5 columns would leave a ragged tail with 24 cells -> auto.
            s.columns = 0; // 2.9.13: preset removed, always auto (ignore stored value)
        }
        if let Some(v) = get("refresh_secs") {
            s.refresh_secs = v.parse::<u64>().unwrap_or(20).clamp(5, 300);
        }
        if let Some(v) = get("points") {
            // Any 60..=180 (2.5 wheel fine-tune); legacy preset
            // values 60/90/180 and old slider values read as-is.
            s.points = clamp_points(v.parse::<usize>().unwrap_or(60));
        }
        if let Some(v) = get("show_volume") {
            s.show_volume = v != "0";
        }
        if let Some(v) = get("volume_color") {
            s.volume_color = VolumeColor::from_key(&v);
        }
        {
            // 2.4 long-term cache: old 3-day default migrates to 180 once.
            let stored = get("retention_days").and_then(|v| v.parse::<i64>().ok());
            let migrated = get("retention_migrated_v24").is_some();
            s.retention_days = migrate_retention(stored, migrated);
            if !migrated {
                db.set_setting("retention_migrated_v24", "1");
                db.set_setting("retention_days", &s.retention_days.to_string());
            }
        }
        if let Some(v) = get("db_cap_mb") {
            s.db_cap_mb = normalize_db_cap_mb(v.parse::<i64>().unwrap_or(DB_CAP_DEFAULT_MB));
        }
        if let Some(v) = get("db_slow_mode") {
            s.db_slow_mode = v == "1";
        }
        if let Some(v) = get("always_on_top") {
            s.always_on_top = v == "1";
        }
        if let Some(v) = get("start_maximized") {
            s.start_maximized = v == "1";
        }
        if let Some(v) = get("font_size") {
            s.font_size = FontSize::from_key(&v);
        } else if let Some(v) = get("font_scale") {
            // pre-2.3.0 free slider value -> nearest tier
            s.font_size = FontSize::from_legacy_scale(v.parse::<f32>().unwrap_or(1.0));
        }
        // 2.9.29 Auto toggle + custom percent slider; older DBs
        // derive both from the tier (Auto -> toggle on, fixed
        // tier -> toggle off at that tier's percent).
        s.font_auto = s.font_size == FontSize::Auto;
        s.font_custom_pct = (s.font_size.fixed_scale() * 100.0).round() as i64;
        if let Some(v) = get("font_auto") {
            s.font_auto = v == "1";
        }
        if let Some(v) = get("font_custom_pct") {
            s.font_custom_pct = clamp_font_pct(v.parse::<i64>().unwrap_or(100));
        }
        s.sync_font_tier();
        if let Some(v) = get("ticker_enabled") {
            s.ticker_enabled = v != "0";
        }
        if let Some(v) = get("ticker_hover_card") {
            s.ticker_hover_card = v != "0";
        }
        if let Some(v) = get("ticker_speed") {
            s.ticker_speed = v.parse::<u64>().unwrap_or(60).clamp(10, 240);
        }
        if let Some(v) = get("grid_mode") {
            s.grid_mode = GridMode::from_key(&v);
        }
        if let Some(v) = get("accent") {
            s.accent = AccentColor::from_key(&v);
        }
        s.accent_hue = s.accent.hue();
        if let Some(v) = get("accent_hue") {
            s.accent_hue = clamp_hue(v.parse::<i64>().unwrap_or(s.accent_hue));
            s.accent = AccentColor::nearest_hue(s.accent_hue);
        }
        if let Some(v) = get("sort_mode") {
            s.sort_mode = SortMode::from_key(&v);
        }
        if let Some(v) = get("watchlist") {
            // newline-joined coin ids, manual order preserved
            s.watchlist = v
                .lines()
                .map(|c| c.trim().to_string())
                .filter(|c| !c.is_empty())
                .collect();
        }
        // 2.9.13: sidebar order fixed Wall/List/Single/Mini
        // (Settings pinned bottom); stored drag order ignored.
        s.sidebar_order = SidebarItem::DEFAULT_ORDER.to_vec();
        if let Some(v) = get("show_shortcut_hints") {
            s.show_shortcut_hints = v != "0";
        }
        if let Some(v) = get("show_clock") {
            s.show_clock = v != "0";
        }
        // clock_size (pre-2.9.30) ignored: clock follows text size.
        if let Some(v) = get("clock_tz_min") {
            s.clock_tz_min = if v == "local" {
                None
            } else {
                v.parse::<i32>().ok().map(|m| m.clamp(-720, 840))
            };
        }
        if let Some(v) = get("wall_auto_scroll") {
            s.wall_auto_scroll = Some(v == "1");
        }
        if let Some(v) = get("dock_monitor") {
            s.dock_monitor = v;
        }
        if let Some(v) = get("dock_anchor") {
            s.dock_anchor = normalize_dock_anchor(v.parse::<i64>().unwrap_or(2));
        }
        s
    }

    pub fn save(&self, db: &Db) {
        db.set_setting("lang", self.lang.key());
        db.set_setting("theme", self.theme.key());
        db.set_setting("default_scope", self.default_scope.key());
        db.set_setting("default_tf", &self.default_tf);
        db.set_setting("chart_type", self.chart_type.key());
        db.set_setting("columns", &self.columns.to_string());
        db.set_setting("refresh_secs", &self.refresh_secs.to_string());
        db.set_setting("points", &self.points.to_string());
        db.set_setting("show_volume", if self.show_volume { "1" } else { "0" });
        db.set_setting("volume_color", self.volume_color.key());
        db.set_setting("retention_days", &self.retention_days.to_string());
        db.set_setting("db_cap_mb", &normalize_db_cap_mb(self.db_cap_mb).to_string());
        db.set_setting("db_slow_mode", if self.db_slow_mode { "1" } else { "0" });
        db.set_setting("always_on_top", if self.always_on_top { "1" } else { "0" });
        db.set_setting("start_maximized", if self.start_maximized { "1" } else { "0" });
        db.set_setting("font_size", self.font_size.key());
        db.set_setting("font_auto", if self.font_auto { "1" } else { "0" });
        db.set_setting("font_custom_pct", &clamp_font_pct(self.font_custom_pct).to_string());
        db.set_setting("ticker_enabled", if self.ticker_enabled { "1" } else { "0" });
        db.set_setting("ticker_hover_card", if self.ticker_hover_card { "1" } else { "0" });
        db.set_setting("ticker_speed", &self.ticker_speed.to_string());
        db.set_setting("grid_mode", self.grid_mode.key());
        db.set_setting("accent", AccentColor::nearest_hue(self.accent_hue).key());
        db.set_setting("accent_hue", &clamp_hue(self.accent_hue).to_string());
        db.set_setting("sort_mode", self.sort_mode.key());
        db.set_setting("sidebar_order", &sidebar_order_key(&self.sidebar_order));
        db.set_setting("watchlist", &self.watchlist.join("\n"));
        db.set_setting("show_shortcut_hints", if self.show_shortcut_hints { "1" } else { "0" });
        db.set_setting("show_clock", if self.show_clock { "1" } else { "0" });
        db.set_setting(
            "clock_tz_min",
            &self.clock_tz_min.map(|m| m.to_string()).unwrap_or_else(|| "local".into()),
        );
        if let Some(v) = self.wall_auto_scroll {
            db.set_setting("wall_auto_scroll", if v { "1" } else { "0" });
        }
        db.set_setting("dock_monitor", &self.dock_monitor);
        db.set_setting("dock_anchor", &normalize_dock_anchor(self.dock_anchor).to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wall_auto_scroll_defaults_by_grid() {
        let mut s = Settings::default();
        assert!(s.wall_auto_scroll_on(GridMode::Single1));
        assert!(s.wall_auto_scroll_on(GridMode::Grid2x2));
        assert!(s.wall_auto_scroll_on(GridMode::Grid2x4));
        assert!(!s.wall_auto_scroll_on(GridMode::Wall24));
        s.wall_auto_scroll = Some(false);
        assert!(!s.wall_auto_scroll_on(GridMode::Single1));
        s.wall_auto_scroll = Some(true);
        assert!(s.wall_auto_scroll_on(GridMode::Wall24));
    }

    #[test]
    fn page_draft_staging() {
        let applied = Settings::default();
        let mut draft = applied.clone();
        assert!(!applied.page_draft_dirty(&draft));
        // Non-page fields never make the draft dirty nor get copied.
        draft.watchlist = vec!["BTC".into()];
        draft.grid_mode = GridMode::Single1;
        assert!(!applied.page_draft_dirty(&draft));
        draft.theme = ThemeMode::Light;
        draft.ticker_speed = 120;
        draft.show_clock = false;
        draft.clock_tz_min = Some(480);
        // Live preview copies visual fields only (2.9.27).
        let mut preview = applied.clone();
        preview.apply_preview_fields(&draft);
        assert_eq!(preview.clock_tz_min, Some(480));
        assert!(!preview.show_clock);
        assert_eq!(preview.points, applied.points); // staged, not previewed
        assert!(applied.page_draft_dirty(&draft));
        let mut next = applied.clone();
        next.apply_page_draft(&draft);
        assert_eq!(next.theme, ThemeMode::Light);
        assert_eq!(next.ticker_speed, 120);
        assert!(!next.show_clock); // 2.9.26 clock toggle staged
        assert_eq!(next.clock_tz_min, Some(480));
        assert_eq!(CLOCK_FONT_PT, 17.0); // 2.9.30 fixed, follows text scale
        assert!(Settings::default().show_clock); // default on
        assert!(next.watchlist.is_empty());
        assert_eq!(next.grid_mode, GridMode::Wall24);
        assert!(!next.page_draft_dirty(&draft));
        // Hold progress: click (0s) never confirms, 0.8s does.
        assert_eq!(hold_progress(10.0, 10.0), 0.0);
        assert!(hold_progress(10.0, 10.4) < 1.0);
        assert_eq!(hold_progress(10.0, 10.8), 1.0);
        assert_eq!(hold_progress(10.0, 12.0), 1.0);
    }

    #[test]
    fn points_clamp_range() {
        assert_eq!(clamp_points(0), 60);
        assert_eq!(clamp_points(59), 60);
        assert_eq!(clamp_points(60), 60);
        assert_eq!(clamp_points(73), 73); // fine-tuned value kept
        assert_eq!(clamp_points(100), 100); // old slider value kept
        assert_eq!(clamp_points(180), 180);
        assert_eq!(clamp_points(999), 180);
    }

    #[test]
    fn points_cycle_jumps_tiers() {
        assert_eq!(cycle_points(60, 1), 90);
        assert_eq!(cycle_points(90, 1), 180);
        assert_eq!(cycle_points(180, 1), 180); // 2.9.17 ends stop
        assert_eq!(cycle_points(60, -1), 60);
        assert_eq!(cycle_points(180, -1), 90);
        assert_eq!(cycle_points(73, 1), 90); // nearest tier up
        assert_eq!(cycle_points(73, -1), 60); // nearest tier down
        assert_eq!(cycle_points(179, 1), 180);
        assert_eq!(cycle_points(61, -1), 60);
    }

    #[test]
    fn wheel_one_notch_one_point() {
        // one notch up (40 raw px) = +1, down = -1
        assert_eq!(wheel_points(60, 40.0), (61, 0.0));
        assert_eq!(wheel_points(73, 40.0), (74, 0.0));
        assert_eq!(wheel_points(73, -40.0), (72, 0.0));
        // several notches in one frame add up
        assert_eq!(wheel_points(60, 400.0), (70, 0.0));
        assert_eq!(wheel_points(100, -200.0), (95, 0.0));
        // sub-notch (trackpad) accumulates, no step yet
        assert_eq!(wheel_points(73, 25.0), (73, 25.0));
        assert_eq!(wheel_points(73, 55.0), (74, 15.0));
        // clamped at both ends, leftover discarded so reverse is instant
        assert_eq!(wheel_points(180, 40.0), (180, 0.0));
        assert_eq!(wheel_points(179, 400.0), (180, 0.0));
        assert_eq!(wheel_points(60, -40.0), (60, 0.0));
        assert_eq!(wheel_points(61, -400.0), (60, 0.0));
        assert_eq!(wheel_points(180, -40.0), (179, 0.0));
        // Wall wheel (2.9.7): reversed, 10 points per notch.
        // Wheel up (positive accum) decreases, down increases.
        assert_eq!(wall_wheel_points(90, 40.0), (80, 0.0));
        assert_eq!(wall_wheel_points(90, -40.0), (100, 0.0));
        assert_eq!(wall_wheel_points(90, 120.0), (60, 0.0));
        assert_eq!(wall_wheel_points(90, -400.0), (180, 0.0));
        assert_eq!(wall_wheel_points(65, 40.0), (60, 0.0));
        assert_eq!(wall_wheel_points(175, -40.0), (180, 0.0));
        assert_eq!(wall_wheel_points(90, 25.0), (90, 25.0));
        assert_eq!(wall_wheel_points(90, 55.0), (80, 15.0));
        assert_eq!(wall_wheel_points(60, 40.0), (60, 0.0));
        assert_eq!(wall_wheel_points(180, -40.0), (180, 0.0));
        // +/- shortcut (2.9.21): +-10 per press, clamped.
        assert_eq!(points_key_step(90, 1), 100);
        assert_eq!(points_key_step(90, -1), 80);
        assert_eq!(points_key_step(175, 1), 180);
        assert_eq!(points_key_step(65, -1), 60);
        assert_eq!(points_key_step(180, 1), 180);
        assert_eq!(points_key_step(60, -1), 60);
    }

    #[test]
    fn accent_default_teal_and_keys_roundtrip() {
        assert_eq!(Settings::default().accent, AccentColor::Teal);
        // default teal is exactly the pre-2.5 accent colour
        assert_eq!(AccentColor::Teal.rgb(), ((45, 212, 191), (13, 148, 136)));
        for a in AccentColor::ALL {
            assert_eq!(AccentColor::from_key(a.key()), a);
        }
        assert_eq!(AccentColor::from_key("junk"), AccentColor::Teal);
    }

    #[test]
    fn accent_hue_slider_colour() {
        assert_eq!(Settings::default().accent_hue, 172); // teal
        assert_eq!(clamp_hue(360), 0);
        assert_eq!(clamp_hue(-10), 350);
        // Pure hues at full sat / half light.
        assert_eq!(hsl_to_rgb(0, 1.0, 0.5), (255, 0, 0));
        assert_eq!(hsl_to_rgb(120, 1.0, 0.5), (0, 255, 0));
        assert_eq!(hsl_to_rgb(240, 1.0, 0.5), (0, 0, 255));
        // Dark accent is lighter than light-theme accent.
        let d = accent_rgb_for_hue(172, true);
        let l = accent_rgb_for_hue(172, false);
        assert!(d.1 > l.1);
        assert_eq!(AccentColor::nearest_hue(175), AccentColor::Teal);
        assert_eq!(AccentColor::nearest_hue(355), AccentColor::Pink);
        // Draft carries hue.
        let applied = Settings::default();
        let mut draft = applied.clone();
        draft.accent_hue = 300;
        assert!(applied.page_draft_dirty(&draft));
        let mut preview = applied.clone();
        preview.apply_preview_fields(&draft);
        assert_eq!(preview.accent_hue, 300);
    }

    #[test]
    fn retention_migrates_to_180() {
        assert_eq!(migrate_retention(None, false), 180);
        assert_eq!(migrate_retention(Some(3), false), 180); // old default
        assert_eq!(migrate_retention(Some(30), false), 30); // deliberate, kept
        assert_eq!(migrate_retention(Some(3), true), 3); // already migrated
        assert_eq!(migrate_retention(Some(999), true), 180); // clamped
        assert_eq!(migrate_retention(None, true), 180);
        assert_eq!(migrate_retention(Some(0), true), 0); // unlimited kept
        assert_eq!(migrate_retention(Some(0), false), 0);
    }

    #[test]
    fn db_cap_options_and_default() {
        // 2.10.50: only the three offered caps stick;
        // anything else (missing/corrupt/legacy) is the
        // 500 MiB default.
        assert_eq!(DB_CAP_OPTIONS_MB, [300, 500, 1024]);
        assert_eq!(Settings::default().db_cap_mb, 500);
        assert_eq!(normalize_db_cap_mb(300), 300);
        assert_eq!(normalize_db_cap_mb(500), 500);
        assert_eq!(normalize_db_cap_mb(1024), 1024);
        assert_eq!(normalize_db_cap_mb(0), 500);
        assert_eq!(normalize_db_cap_mb(-1), 500);
        assert_eq!(normalize_db_cap_mb(99999), 500);
        // Draft plumbing: dirty + apply carry the cap.
        let applied = Settings::default();
        let mut draft = applied.clone();
        draft.db_cap_mb = 300;
        assert!(applied.page_draft_dirty(&draft));
        let mut next = applied.clone();
        next.apply_page_draft(&draft);
        assert_eq!(next.db_cap_mb, 300);
    }

    #[test]
    fn db_slow_mode_default_off_and_draft_plumbing() {
        // 2.10.60: default off; the settings-page draft
        // carries the toggle both ways (immediate apply
        // reads the same path), so on/off never needs a
        // restart.
        assert!(!Settings::default().db_slow_mode);
        let applied = Settings::default();
        let mut draft = applied.clone();
        draft.db_slow_mode = true;
        assert!(applied.page_draft_dirty(&draft));
        let mut next = applied.clone();
        next.apply_page_draft(&draft);
        assert!(next.db_slow_mode);
        assert!(!next.page_draft_dirty(&draft));
        draft.db_slow_mode = false;
        assert!(next.page_draft_dirty(&draft));
        next.apply_page_draft(&draft);
        assert!(!next.db_slow_mode);
    }

    #[test]
    fn font_legacy_scale_migrates_to_tier() {
        assert_eq!(FontSize::from_legacy_scale(0.8), FontSize::Small);
        assert_eq!(FontSize::from_legacy_scale(0.9), FontSize::Small);
        assert_eq!(FontSize::from_legacy_scale(1.0), FontSize::Medium);
        assert_eq!(FontSize::from_legacy_scale(1.05), FontSize::Medium);
        assert_eq!(FontSize::from_legacy_scale(1.2), FontSize::Large);
        assert_eq!(FontSize::from_legacy_scale(1.4), FontSize::Large);
        assert_eq!(FontSize::from_key("auto"), FontSize::Auto);
        assert_eq!(FontSize::from_key("large"), FontSize::Large);
        assert_eq!(FontSize::from_key("junk"), FontSize::Auto);
    }

    #[test]
    fn font_auto_toggle_and_custom_pct() {
        let mut s = Settings::default();
        assert!(s.font_auto); // default Auto on, slider greyed
        // Auto on: width rules, custom pct ignored.
        s.font_custom_pct = 140;
        assert!((s.font_scale_for_width(1440.0) - 1.0).abs() < 0.001);
        // Auto off: slider percent rules at any width, clamped.
        s.font_auto = false;
        assert!((s.font_scale_for_width(900.0) - 1.40).abs() < 0.001);
        s.font_custom_pct = 999;
        assert!((s.font_scale_for_width(1440.0) - 1.40).abs() < 0.001);
        s.font_custom_pct = 10;
        assert!((s.font_scale_for_width(1440.0) - 0.80).abs() < 0.001);
        assert_eq!(clamp_font_pct(80), 80);
        assert_eq!(clamp_font_pct(140), 140);
        // Legacy tier stays in sync for older builds.
        s.font_custom_pct = 115;
        s.sync_font_tier();
        assert_eq!(s.font_size, FontSize::Large);
        s.font_auto = true;
        s.sync_font_tier();
        assert_eq!(s.font_size, FontSize::Auto);
        // Draft dirty / preview / apply carry both fields.
        let applied = Settings::default();
        let mut draft = applied.clone();
        draft.font_auto = false;
        draft.font_custom_pct = 125;
        assert!(applied.page_draft_dirty(&draft));
        let mut preview = applied.clone();
        preview.apply_preview_fields(&draft);
        assert!(!preview.font_auto);
        assert_eq!(preview.font_custom_pct, 125);
    }

    #[test]
    fn font_auto_scale_clamped() {
        assert!((FontSize::auto_scale(1440.0) - 1.0).abs() < 0.001);
        assert!((FontSize::auto_scale(900.0) - 0.85).abs() < 0.001);
        assert!((FontSize::auto_scale(3840.0) - 1.25).abs() < 0.001);
        assert!(FontSize::auto_scale(1920.0) > 1.0);
    }
}
