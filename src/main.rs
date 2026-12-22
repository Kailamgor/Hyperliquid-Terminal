#![cfg_attr(windows, windows_subsystem = "windows")]

//! Hyperliquid Terminal 2.9.16 — Wall / List / Single modes,
//! watchlist, full-market search, sorting, funding/OI, mini mode,
//! layout memory, RPG keyboard loop. (Formerly HLWall.)
//! Pure Rust: egui + eframe (wgpu GPU renderer), rusqlite (bundled SQLite),
//! ureq -> Hyperliquid public read-only API. Single exe, no runtime install.

mod chart;
mod i18n;
mod settings_ui;
mod theme;
mod wall;

use egui::{Pos2, Rect, RichText, Vec2, ViewportCommand, WindowLevel};
use hyperliquid_terminal::api;
use hyperliquid_terminal::update::{self, Release, VersionButtonState};
use hyperliquid_terminal::db::{default_db_path, Db};
use hyperliquid_terminal::model::{
    clamp_window, cycle_tf, ease_out_cubic, cycle_tf_wrap, dock_top_right_pos_exact, dock_window_indices, rounded_rect_border_point, rounded_rect_perimeter, mini_next_idx, MINI_POOL, DOCK_W, DOCK_H, lerp_rect, rightmost_work_area, prefetch_frac, effective_grid, fmt_pct, fmt_price, fmt_usd, esc_action, grid_capacity, list_columns, EscAction, FocusZone, Panel,
    MIN_WINDOW_H, MIN_WINDOW_W,
    classify_first_letter, classify_tab, move_sidebar_item, move_wall_cursor, move_watchlist, wall_cell_at,
    resolve_pending_letter, search_markets, secs_to_next_funding, sort_items, tf_millis,
    LetterKeyOutcome, PendingLetterOutcome,
    sidebar_focus_allows, tab_cycle_page, tab_step_page, TabPage, classify_esc,
    EscGesture, SidebarItem, TabGesture,
    toggle_watchlist, window_change_pct, candle_priority, rate_cooldown_secs, fit_label, auto_scroll_wheel_on, Candle, GridMode, Market, Scope,
    candle_request_weight, candle_budget_refill_per_sec, incremental_fetch_points,
    history_fetch_points, merge_candles, VISIBLE_CANDLE_CONCURRENCY,
    VISIBLE_CANDLE_START_MS, HISTORY_CANDLE_CONCURRENCY, HISTORY_CANDLE_START_MS,
    TOTAL_CANDLE_CONCURRENCY, CANDLE_BUDGET_CAPACITY, CANDLE_BUDGET_INITIAL,
    CANDLE_BUDGET_HISTORY_RESERVE,
    SortMode, TickerItem, TIMEFRAMES,
};
use hyperliquid_terminal::settings::{
    CLOCK_FONT_PT, clamp_points, cycle_points, points_key_step, wall_wheel_points, wheel_points, AccentColor, FontSize, Lang, Settings, ThemeMode,
};
use settings_ui::SettingsAction;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(PartialEq, Clone, Copy)]
enum View {
    Wall,
    Focus,
    List,
    Settings,
}

/// Env override lookup: new HLTERMINAL_* name first, legacy
/// HLWALL_* (pre-2.5 rename) still honoured.

/// Progress-animation baseline (2.9.40): the Dock/Dashboard
/// mode transition the user approved — 340ms, ease-out cubic
/// (fast start, soft landing). Every other progress
/// animation follows this curve; durations that carry
/// meaning (hold 400/800ms, Checking 2.0-3.7s, showing 10s)
/// keep their own clocks, only the feel is unified.
const ANIM_BASE_SECS: f32 = 0.34;

/// Actual renderer in use (2.9.40): false = wgpu, true =
/// glow fallback. Set in main() so the status line shows
/// which backend really drew the frame.
static RENDERER_GLOW: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Small completion firework (2.9.40): 18 sparks, 450ms,
/// ~34px radius, ease-out expansion + fade. A finishing
/// touch at the control that completed — never a show.
fn draw_firework(painter: &egui::Painter, center: egui::Pos2, frac: f32, pal: &theme::Palette) {
    let f = frac.clamp(0.0, 1.0);
    let expand = ease_out_cubic(f);
    let alpha = ((1.0 - f) * 235.0) as u8;
    let colors = [
        pal.accent,
        pal.up,
        egui::Color32::from_rgb(245, 197, 66),
        egui::Color32::WHITE,
    ];
    for i in 0..18 {
        let ang = std::f32::consts::TAU * i as f32 / 18.0 + 0.35;
        let dist = (10.0 + (i % 3) as f32 * 7.0) * expand + 4.0;
        let pos = egui::Pos2::new(
            center.x + dist * ang.cos(),
            center.y + dist * ang.sin() + 9.0 * f * f,
        );
        let c = colors[i % colors.len()];
        painter.circle_filled(
            pos,
            1.9 - 0.9 * f,
            egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha),
        );
        let tail = egui::Pos2::new(
            center.x + (dist - 5.0).max(0.0) * ang.cos(),
            center.y + (dist - 5.0).max(0.0) * ang.sin() + 9.0 * f * f,
        );
        painter.line_segment(
            [tail, pos],
            egui::Stroke::new(
                1.2_f32,
                egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha / 2),
            ),
        );
    }
}

/// Press-and-hold hint icon (2.9.40): a fingertip dot inside
/// a ring; the accent arc sweeps with hold progress so the
/// gesture reads at a glance without a long sentence.
fn draw_hold_icon(painter: &egui::Painter, center: egui::Pos2, r: f32, frac: f32, pal: &theme::Palette) {
    painter.circle_stroke(center, r, egui::Stroke::new(1.4_f32, pal.muted));
    painter.circle_filled(center, r * 0.34, pal.accent);
    let sweep = if frac > 0.0 { ease_out_cubic(frac) } else { 0.22 };
    let steps = 28;
    let mut prev: Option<egui::Pos2> = None;
    for i in 0..=steps {
        let a = -std::f32::consts::FRAC_PI_2
            + std::f32::consts::TAU * sweep * i as f32 / steps as f32;
        let pos = egui::Pos2::new(center.x + r * a.cos(), center.y + r * a.sin());
        if let Some(p) = prev {
            painter.line_segment([p, pos], egui::Stroke::new(2.0_f32, pal.accent));
        }
        prev = Some(pos);
    }
}

/// Shared Dock/Dashboard mode toggle (2.9.40): quiet cell
/// surface with an accent tint + border instead of a solid
/// teal slab; hold progress fills left-to-right. A click
/// alone never switches — callers keep the 400ms hold logic.
fn draw_mode_toggle(
    painter: &egui::Painter,
    rect: Rect,
    label: &str,
    on: bool,
    hold_frac: f32,
    ppp: f32,
    pal: &theme::Palette,
) {
    painter.rect_filled(rect, 8.0, pal.cell_bg);
    let a = pal.accent;
    painter.rect_filled(
        rect,
        8.0,
        egui::Color32::from_rgba_unmultiplied(a.r(), a.g(), a.b(), if on { 34 } else { 16 }),
    );
    if hold_frac > 0.0 {
        let mut fill = rect;
        fill.set_width(rect.width() * ease_out_cubic(hold_frac));
        painter.rect_filled(
            fill,
            8.0,
            egui::Color32::from_rgba_unmultiplied(a.r(), a.g(), a.b(), 72),
        );
        painter.line_segment(
            [
                egui::Pos2::new(fill.right() - 1.0, rect.top() + 4.0),
                egui::Pos2::new(fill.right() - 1.0, rect.bottom() - 4.0),
            ],
            egui::Stroke::new(2.0_f32, pal.accent),
        );
    }
    painter.rect_stroke(
        rect,
        8.0,
        egui::Stroke::new(
            if on || hold_frac > 0.0 { 1.5_f32 } else { 1.0_f32 },
            if on || hold_frac > 0.0 { pal.accent } else { pal.border },
        ),
        egui::StrokeKind::Inside,
    );
    // Mode glyph: window outline with a filled corner block.
    let glyph = Rect::from_center_size(
        egui::Pos2::new(rect.left() + 17.0, rect.center().y),
        Vec2::splat(13.0),
    );
    painter.rect_stroke(glyph, 3.0, egui::Stroke::new(1.4_f32, pal.accent), egui::StrokeKind::Inside);
    let block = Rect::from_min_max(
        egui::Pos2::new(glyph.left() + 2.0, glyph.top() + 2.0),
        egui::Pos2::new(glyph.center().x, glyph.center().y),
    );
    painter.rect_filled(block, 1.5, pal.accent);
    painter.text(
        egui::Pos2::new(rect.left() + 30.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.0),
        pal.text,
    );
    let snap = |v: f32| (v * ppp.max(0.5)).round() / ppp.max(0.5);
    let pill = Rect::from_center_size(
        egui::Pos2::new(snap(rect.right() - 25.0), snap(rect.center().y)),
        Vec2::new(34.0, 19.0),
    );
    painter.rect_filled(pill, 9.5, if on { pal.active_bg } else { pal.hover_bg });
    painter.rect_stroke(pill, 9.5, egui::Stroke::new(1.0_f32, pal.border), egui::StrokeKind::Inside);
    let knob_x = if on { pill.right() - 9.5 } else { pill.left() + 9.5 };
    painter.circle_filled(
        egui::Pos2::new(knob_x, pill.center().y),
        6.0,
        if on { pal.accent } else { egui::Color32::WHITE },
    );
}

fn env_override(suffix: &str) -> Option<String> {
    std::env::var(format!("HLTERMINAL_{suffix}"))
        .or_else(|_| std::env::var(format!("HLWALL_{suffix}")))
        .ok()
}

/// Startup log (2.9.5): the GUI subsystem has no console, so a
/// panic or a failed run_native used to look like "double-click,
/// nothing happens". Every stage appends to hyperliquid-terminal.log
/// next to the exe (fallback: temp dir), and a panic hook records
/// the crash before the process dies.
fn startup_log(msg: &str) {
    let line = format!("[{}] {}\n", now_ms(), msg);
    let mut paths: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            paths.push(dir.join("hyperliquid-terminal.log"));
        }
    }
    paths.push(std::env::temp_dir().join("hyperliquid-terminal.log"));
    for path in paths {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
            let _ = f.write_all(line.as_bytes());
            return;
        }
    }
}

fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        startup_log(&format!("PANIC: {info}"));
        prev(info);
    }));
}

enum Msg {
    Meta {
        gen: u64,
        scope: Scope,
        result: Result<(Vec<Market>, Vec<TickerItem>, [Vec<TickerItem>; 3], Vec<TickerItem>), String>,
    },
    /// `focus` = Single Chart long window (300, candle mode on demand);
    /// otherwise the wall batch (settings.points, close+volume for line).
    Candles {
        gen: u64,
        coin: String,
        tf: String,
        points: usize,
        /// Bars actually requested (2.9.36 incremental fetch:
        /// may be far fewer than `points` when cache is warm).
        fetch_points: usize,
        focus: bool,
        history: bool,
        result: Result<Vec<Candle>, String>,
    },
    Daily { coin: String, high: f64, low: f64 },
    /// Self-update (2.9.19): GitHub Releases check result.
    UpdateCheck(Result<Release, String>),
    UpdateProgress(u64, u64),
    /// (is_exe, version, result path)
    UpdateDownloaded(bool, String, Result<std::path::PathBuf, String>),
}

/// Self-update state (2.9.19), driven from the sidebar version
/// button: press to check, press again to download, press to
/// restart into the new exe.
enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Available(Release),
    Downloading(Release, u64, u64),
    ReadyToRestart(String, std::path::PathBuf),
    ZipDownloaded(std::path::PathBuf),
    Failed(String),
}

/// Fixed wall size: Top 24 by rolling 24h volume.
const WALL_COUNT: usize = 24;

/// One queued candle request. Wall batch and focus long-window requests
/// for the same coin are distinct and de-duplicated separately.
#[derive(Clone)]
struct CandleReq {
    coin: String,
    tf: String,
    /// Window the caller wants to end up with.
    points: usize,
    /// Bars actually requested from HL (2.9.36): == points on a
    /// cold cache, last-few on a warm one (merged on arrival).
    fetch_points: usize,
    focus: bool,
    /// Background long-history / other-TF cache fill (low priority,
    /// DB only — never blocks the visible wall).
    history: bool,
}
impl CandleReq {
    fn key(&self) -> String {
        format!("{}|{}|{}|{}|{}|{}", self.coin, self.tf, self.points, self.fetch_points, self.focus, self.history)
    }
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Bottom-right clock (2.9.26): local HH:MM:SS, shown in both
/// Mini and Max mode when Settings.show_clock is on. The app
/// already repaints every 250ms, so the seconds tick live.
fn clock_text(tz_min: Option<i32>) -> String {
    match tz_min {
        None => chrono::Local::now().format("%H:%M:%S").to_string(),
        Some(m) => {
            let offset = chrono::FixedOffset::east_opt(m * 60)
                .unwrap_or_else(|| chrono::FixedOffset::east_opt(0).unwrap());
            chrono::Utc::now().with_timezone(&offset).format("%H:%M:%S").to_string()
        }
    }
}

/// Format a candle timestamp in the clock timezone (2.9.27),
/// so wall-cell time labels and the clock always agree.
pub fn fmt_ts_tz(ts_ms: i64, tz_min: Option<i32>, fmt: &str) -> String {
    let dt = chrono::DateTime::from_timestamp_millis(ts_ms);
    match (dt, tz_min) {
        (Some(dt), None) => dt.with_timezone(&chrono::Local).format(fmt).to_string(),
        (Some(dt), Some(m)) => {
            let offset = chrono::FixedOffset::east_opt(m * 60)
                .unwrap_or_else(|| chrono::FixedOffset::east_opt(0).unwrap());
            dt.with_timezone(&offset).format(fmt).to_string()
        }
        (None, _) => "--:--".to_string(),
    }
}

/// Task state snapshot taken when entering mini mode (2.9.4):
/// Space back to maximised restores the exact task the user
/// left — view, scope, TF, coin, grid page, cursors — instead
/// of landing on whatever mini cycling touched.
#[derive(Clone)]
struct MiniSnapshot {
    view: View,
    scope: Scope,
    tf: String,
    focus_idx: usize,
    pinned_focus_coin: Option<String>,
    grid_page: usize,
    wall_cursor: usize,
    list_sel: usize,
    wall_paused: bool,
    chart_visible: usize,
    chart_offset: usize,
    points: usize,
}

/// Mini/max window shrink-grow animation (2.9.23): the window
/// rect lerps between the full rect and the mini rect (whose
/// toggle row aligns with the sidebar toggle), so the mode
/// toggle reads as one component the window shrinks into and
/// grows back out of. Rects are (x, y, w, h) in egui points.
struct WinAnim {
    started: Instant,
    from: (f32, f32, f32, f32),
    to: (f32, f32, f32, f32),
    to_mini: bool,
    /// Last rect actually sent to the OS (whole points), so a
    /// frame that rounds to the same rect sends nothing --
    /// every InnerSize change recreates the wgpu surface.
    last_sent: Option<(f32, f32, f32, f32)>,
}

struct App {
    db: Db,
    settings: Settings,
    view: View,
    scope: Scope,
    tf: String,
    markets: Vec<Market>,
    /// Wall batch per coin (settings.points candles).
    candles: HashMap<String, Vec<Candle>>,
    /// Single Chart long window per coin (300), fetched ONLY in candle
    /// mode — line mode reuses the wall batch and never fetches this.
    focus_candles: HashMap<String, Vec<Candle>>,
    focus_fetched_at: HashMap<String, Instant>,
    focus_attempt_at: HashMap<String, Instant>,
    daily_hl: HashMap<String, (f64, f64)>,
    focus_idx: usize,
    chart_view: chart::ViewState,
    hovered: Option<usize>,
    // async data plumbing
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    gen: u64,
    meta_in_flight: bool,
    candle_in_flight: usize,
    /// Split in-flight counts (2.9.36): visible may fly
    /// 12-wide, background history 3-wide, 12 total.
    visible_in_flight: usize,
    history_in_flight: usize,
    /// Rate-limit pacing: last request start per lane, global
    /// 429 cooldown deadline + consecutive streak, and the
    /// weight token budget (2.9.36). Visible requests spend
    /// from the budget but are never blocked by it (user action
    /// first, 429 cooldown is the backstop); history only
    /// spends down to the 1% reserve, silently, only once
    /// nothing visible is queued or in flight (2.9.37).
    last_visible_start: Option<Instant>,
    last_history_start: Option<Instant>,
    rate_cooldown_until: Option<Instant>,
    rate_fail_streak: u32,
    rate_tokens: f64,
    rate_tokens_at: Instant,
    candle_queue: Vec<CandleReq>,
    candle_queued: HashSet<String>,
    candle_fetched_at: HashMap<String, Instant>,
    last_meta_at: Option<Instant>,
    last_meta_ok: Option<Instant>,
    last_switch: Instant,
    status_msg: String,
    applied_on_top: bool,
    frames: u64,
    frame_ms_ema: f32,
    frame_ms_peak: f32,
    last_single_visible: usize,
    poll_backlog: bool,
    saved_at: Option<Instant>,
    /// Settings-page draft (2.9.17): staged edits, applied
    /// only on Hold to confirm; leaving the page discards it.
    settings_draft: Option<Settings>,
    /// Confirmed settings snapshot while the settings page is
    /// open (2.9.27 live preview): draft visual fields preview
    /// in `settings` immediately; leaving unconfirmed reverts
    /// from this backup, Hold to confirm saves + refreshes it.
    settings_backup: Option<Settings>,
    /// Page to return to from Settings via hold-Back (2.9.28):
    /// wherever Settings was entered from; Wall at startup.
    settings_return_view: View,
    /// Last theme/accent pushed into egui visuals, so preview
    /// and revert both re-apply without explicit call sites.
    applied_visuals: Option<(bool, i64)>,
    applied_font_scale: f32,
    candle_in_flight_set: HashSet<String>,
    screenshot_path: Option<String>,
    screenshot_sent: bool,
    // ticker tape (top scrolling bar, 3 markets combined, top 48)
    ticker: Vec<TickerItem>,
    ticker_offset: f32,
    ticker_hovered: bool,
    /// Background SQLite writer: candle upserts (incl. 5000-row
    /// history) never block the UI thread.
    db_writer: Sender<(String, String, Vec<Candle>)>,
    pending_focus_coin: Option<String>,
    // wall grid paging (G cycles 24 -> 1 -> 2x2 -> 2x4)
    grid_page: usize,
    /// What fits the current window (auto 24/8/4/1 with hysteresis);
    /// effective grid = min(manual preference, capacity).
    grid_capacity_mode: GridMode,
    page_started: Instant,
    wall_paused: bool,
    // background cache backfill (other TFs + 180d history)
    /// Wall shows the watchlist pool instead of the Top-24
    /// ranking (Wall key 4, 2.9.7).
    wall_watch: bool,
    history_queue: Vec<CandleReq>,
    history_queued: HashSet<String>,
    // Top-48 picker + pinned focus coin (picked from Top48/ticker,
    // may sit outside the Top-24 ranking; survives meta refreshes)
    top48_query: String,
    top48_wanted: bool,
    /// Per-market Top-48 lists (HL/Crypto/xyz) for the coin picker.
    top48_lists: [Vec<TickerItem>; 3],
    /// Full universe (both dexes) for cross-market search (2.7),
    /// from the same meta payload — search never refetches.
    all_markets: Vec<TickerItem>,
    /// Which market the List page is showing.
    top48_scope: Scope,
    /// List page tab: false = market Top-48, true = watchlist.
    list_watch_tab: bool,
    /// Exchange-style coin picker dropdown (None = closed).
    picker_open: Option<Scope>,
    picker_watch: bool,
    picker_query: String,
    /// Highlighted row in the filtered picker list (Up/Down move,
    /// clamped at both ends; Enter opens it).
    picker_sel: usize,
    picker_scroll_to_sel: bool,
    /// K-Line wheel accumulator (shown candles ±1 per notch).
    focus_wheel_accum_px: f32,
    /// Side-wheel accumulator for header zones (zone id, raw px).
    toolbar_wheel: (u8, f32),
    pinned_focus_coin: Option<String>,
    // Wall wheel fine-tune: accumulated raw scroll px + debounced
    // candle fetch after the points value settles
    wheel_accum_px: f32,
    points_fetch_due: Option<Instant>,
    backfill_started: bool,
    /// Backfill waits until the first screen is fully loaded (+delay)
    /// so it never competes with visible data for bandwidth.
    backfill_due: Option<Instant>,
    // 2.8: mini mode, reconnect, layout
    mini: bool,
    meta_fail_count: u32,
    next_retry_at: Option<Instant>,
    layout_saved_at: Instant,
    last_layout: String,
    // 2.9 RPG focus loop: None = legacy keys only; Tab activates.
    focus_zone: Option<FocusZone>,
    sidebar_sel: usize,
    wall_cursor: usize,
    wall_cols: usize,
    list_sel: usize,
    /// Last frame's zone rects (Sidebar/Market/TF/PointsGrid/Main)
    /// for the breathing focus frame.
    zone_rects: [Option<Rect>; 5],
    sidebar_item_rects: Vec<Rect>,
    /// When the current floating panel opened (click-outside
    /// close ignores the opening click itself).
    panel_opened_at: Instant,
    picker_rect: Option<Rect>,
    // 2.9.1 long-press Tab cheatsheet + sidebar drag reorder
    tab_down_at: Option<Instant>,
    tab_shift: bool,
    cheatsheet: bool,
    sidebar_drag: Option<usize>,
    last_esc_at: Option<Instant>,
    /// Long-press Esc (2.9.3): when Esc went down, and whether
    /// the long-press (open Settings) already fired this hold.
    esc_down_at: Option<Instant>,
    esc_long_fired: bool,
    /// A real text input (picker / list search) held egui focus
    /// last frame. Everything else is focus-locked (2.9.3) so
    /// egui's native Tab/arrow widget cycling cannot collide
    /// with the app shortcuts.
    text_input_focused: bool,
    /// Function letter waiting out the 280ms search window
    /// (2.9.2): (letter, shift held, pressed at).
    pending_letter: Option<(char, bool, Instant)>,
    list_scroll_to_sel: bool,
    // 2.9.4 DB predictive prefetch progress: real done/total of
    // history-queue work enqueued this session (never a fake
    // 100% while items are still queued).
    prefetch_total: usize,
    prefetch_done: usize,
    last_prefetch_at: Option<Instant>,
    mini_snapshot: Option<MiniSnapshot>,
    /// 2.9.15 mini carousel: last auto/manual coin switch.
    mini_cycle_at: Instant,
    mini_wheel_accum: f32,
    /// Dock market (2.9.34): HL/Crypto/xyz Top-48 pool the
    /// Dock carousel runs over; top-right button switches.
    dock_scope: Scope,
    /// 2.9.23 mini/max shrink-grow window animation in flight.
    win_anim: Option<WinAnim>,
    /// Maximize queued for the rightmost monitor (2.9.30):
    /// move into that work area first, maximize a beat later
    /// so Windows maximizes on the rightmost screen.
    pending_maximize: Option<Instant>,
    /// Sidebar Mini/Max toggle row rect (window coords, last
    /// frame): the mini window aligns its own toggle row here.
    sidebar_toggle_rect: Option<Rect>,
    version_rect: Option<Rect>,
    /// 2.9.23 hold-to-toggle: when the current hold started,
    /// source (1 = Space key, 2 = mouse on toggle), and whether
    /// it already fired (one toggle per hold).
    hold_toggle_at: Option<Instant>,
    hold_toggle_source: u8,
    hold_toggle_fired: bool,
    update_state: UpdateState,
    /// Checking animation (2.9.34): light dot laps the version
    /// button border; lap/hold duration random 2.0-3.7s per
    /// check, result held until it elapses.
    check_anim_start: Option<Instant>,
    check_anim_dur: f32,
    pending_update: Option<UpdateState>,
    /// Completion firework (2.9.40): started + centre point.
    firework: Option<(Instant, egui::Pos2)>,
    /// Recorded Dock position (2.9.41): the Dock is freely
    /// draggable and its outer position is persisted in the
    /// DB (dock_x/dock_y); entering Dock restores it. None
    /// (never moved) defaults to the top-right corner.
    dock_pos: Option<(f32, f32)>,
    dock_pos_saved_at: Instant,
    /// True once the Dock has been seen sitting at its
    /// default corner; moving away after that is a user
    /// drag to record, not a placement to snap back.
    dock_landed: bool,
    /// 2.9.24 header dropdown list: kind (1 market, 2 TF,
    /// 3 points/candles, 4 grid, 25 sort) + anchor button rect.
    /// Click opens the list to pick from; hover wheel unchanged.
    header_menu: Option<u8>,
    header_menu_anchor: Option<Rect>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> App {
        load_cjk_font(&cc.egui_ctx);
        let db_path = env_override("DB")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(default_db_path);
        let mut db = match Db::open(db_path.clone()) {
            Ok(db) => { startup_log(&format!("db open ok: {}", db_path.display())); db }
            Err(e) => {
                // Never die silently on a locked/corrupt DB: log it
                // and fall back to a fresh DB in the temp dir.
                startup_log(&format!("db open FAILED ({e}) at {}; falling back to temp db", db_path.display()));
                let fallback = std::env::temp_dir().join("hyperliquid-terminal-fallback.db");
                Db::open(fallback).expect("open fallback sqlite db")
            }
        };
        let mut settings = Settings::load(&db);
        // Dev/preview overrides (not persisted): HLTERMINAL_THEME=
        // light|dark, HLTERMINAL_CHART=candle|line (HLWALL_* legacy ok).
        match env_override("THEME").as_deref() {
            Some("light") => settings.theme = ThemeMode::Light,
            Some("dark") => settings.theme = ThemeMode::Dark,
            _ => {}
        }
        if let Some(v) = env_override("ACCENT") {
            settings.accent = AccentColor::from_key(&v);
            settings.accent_hue = settings.accent.hue();
        }
        // HLTERMINAL_FONT=auto|small|medium|large, HLTERMINAL_POINTS=60..180
        if let Some(v) = env_override("FONT") {
            settings.font_size = FontSize::from_key(&v);
            settings.font_auto = settings.font_size == FontSize::Auto;
            settings.font_custom_pct =
                (settings.font_size.fixed_scale() * 100.0).round() as i64;
            settings.sync_font_tier();
        }
        if let Some(v) = env_override("POINTS") {
            if let Ok(n) = v.parse::<usize>() {
                settings.points = clamp_points(n);
            }
        }
        // HLTERMINAL_GRID=24|1|2x2|2x4 preview override (not persisted)
        if let Some(v) = env_override("GRID") {
            settings.grid_mode = GridMode::from_key(&v);
        }
        // Prune off the startup path: own connection on a thread, so
        // first paint never waits on a 180-day table scan.
        {
            let (path, days) = (db.path.clone(), settings.retention_days);
            std::thread::spawn(move || {
                if let Ok(bg) = Db::open(path) {
                    bg.prune(days, now_ms());
                }
            });
        }
        // Layout memory (2.8): last scope/TF/view/tab restore;
        // env preview overrides still win. Window rect restores
        // in main() via the viewport builder.
        let scope = db
            .get_setting("layout_scope")
            .map(|v| Scope::from_key(&v))
            .unwrap_or(settings.default_scope);
        let tf = db
            .get_setting("layout_tf")
            .filter(|v| TIMEFRAMES.contains(&v.as_str()))
            .unwrap_or_else(|| settings.default_tf.clone());
        let layout_view = db.get_setting("layout_view");
        let layout_watch_tab = db.get_setting("layout_watch_tab").as_deref() == Some("1");
        let dock_scope = db
            .get_setting("dock_scope")
            .map(|v| Scope::from_key(&v))
            .unwrap_or(Scope::Hl);
        // Recorded Dock position (2.9.41), sanity-clamped;
        // absent = default top-right corner.
        let dock_pos = match (
            db.get_setting("dock_x").and_then(|v| v.parse::<f32>().ok()),
            db.get_setting("dock_y").and_then(|v| v.parse::<f32>().ok()),
        ) {
            (Some(x), Some(y)) if x.is_finite() && y.is_finite() => {
                Some((x.clamp(-4000.0, 12000.0), y.clamp(-200.0, 8000.0)))
            }
            _ => None,
        };
        // Instant display from DB, then background refresh.
        let markets = db.load_last_markets(scope);
        let coins: Vec<String> = markets.iter().map(|m| m.coin.clone()).collect();
        let candles = db.load_candles_batch(&coins, &tf, settings.points);
        let (tx, rx) = channel();
        // Self-update (2.9.19): one quiet check at startup so the
        // version button can badge a new release, Tailscale-style.
        // Any HLTERMINAL_UPDATE preview state suppresses the
        // startup check so screenshots keep the faked state.
        if env_override("UPDATE").is_none() {
            let txu = tx.clone();
            std::thread::spawn(move || {
                let _ = txu.send(Msg::UpdateCheck(update::check_latest()));
            });
        }
        let (db_writer, db_writer_rx) = channel::<(String, String, Vec<Candle>)>();
        {
            let path = db.path.clone();
            std::thread::spawn(move || {
                if let Ok(mut wdb) = Db::open(path) {
                    while let Ok((coin, tf, cs)) = db_writer_rx.recv() {
                        if !cs.is_empty() {
                            wdb.upsert_candles(&coin, &tf, &cs);
                        }
                    }
                }
            });
        }
        theme::apply(&cc.egui_ctx, theme::resolve_dark(settings.theme), settings.accent_hue);
        cc.egui_ctx.set_pixels_per_point(if settings.font_auto {
            1.0
        } else {
            settings.font_custom_pct as f32 / 100.0
        });
        // start_maximized: pending_maximize moves to the
        // rightmost monitor first (2.9.30).
        let single_visible = db.get_setting("single_visible")
            .and_then(|v| v.parse::<usize>().ok())
            .map(clamp_points)
            .unwrap_or(chart::FOCUS_DEFAULT_VISIBLE);
        let start_maximized = settings.start_maximized;
        App {
            db,
            settings,
            view: match env_override("VIEW").as_deref() {
                Some("settings") => View::Settings,
                Some("focus") | Some("single") => View::Focus,
                Some("top48") | Some("list") | Some("watchlist") => View::List,
                Some(_) => View::Wall,
                None => match layout_view.as_deref() {
                    Some("list") => View::List,
                    Some("single") => View::Focus,
                    Some("settings") => View::Settings,
                    _ => View::Wall,
                },
            },
            scope,
            tf,
            markets,
            candles,
            focus_candles: HashMap::new(),
            focus_fetched_at: HashMap::new(),
            focus_attempt_at: HashMap::new(),
            daily_hl: HashMap::new(),
            focus_idx: 0,
            chart_view: chart::ViewState {
                visible: single_visible,
                offset: 0,
            },
            hovered: None,
            tx,
            rx,
            gen: 1,
            meta_in_flight: false,
            candle_in_flight: 0,
            visible_in_flight: 0,
            history_in_flight: 0,
            last_visible_start: None,
            last_history_start: None,
            rate_cooldown_until: None,
            rate_fail_streak: 0,
            rate_tokens: CANDLE_BUDGET_INITIAL,
            rate_tokens_at: Instant::now(),
            candle_queue: Vec::new(),
            candle_queued: HashSet::new(),
            candle_fetched_at: HashMap::new(),
            last_meta_at: None,
            last_meta_ok: None,
            last_switch: Instant::now(),
            status_msg: String::new(),
            applied_on_top: false,
            frames: 0,
            frame_ms_ema: 0.0,
            frame_ms_peak: 0.0,
            last_single_visible: 0,
            poll_backlog: false,
            saved_at: None,
            settings_draft: None,
            settings_backup: None,
            settings_return_view: View::Wall,
            applied_visuals: None,
            applied_font_scale: 1.0,
            candle_in_flight_set: HashSet::new(),
            screenshot_path: env_override("SCREENSHOT"),
            screenshot_sent: false,
            ticker: Vec::new(),
            ticker_offset: 0.0,
            ticker_hovered: false,
            db_writer,
            pending_focus_coin: None,
            grid_capacity_mode: GridMode::Wall24,
            wall_watch: false,
            grid_page: env_override("PAGE")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(0),
            page_started: Instant::now(),
            wall_paused: false,
            history_queue: Vec::new(),
            history_queued: HashSet::new(),
            backfill_started: false,
            backfill_due: None,
            top48_query: env_override("QUERY").unwrap_or_default(),
            top48_wanted: true,
            top48_lists: [Vec::new(), Vec::new(), Vec::new()],
            all_markets: Vec::new(),
            top48_scope: scope,
            list_watch_tab: env_override("VIEW").as_deref() == Some("watchlist") || layout_watch_tab,
            picker_open: match env_override("PICKER").as_deref() {
                Some("hl") => Some(Scope::Hl),
                Some("crypto") => Some(Scope::Crypto),
                Some("xyz") => Some(Scope::Xyz),
                _ => None,
            },
            picker_watch: false,
            picker_query: env_override("PICKER_QUERY").unwrap_or_default(),
            picker_sel: 0,
            picker_scroll_to_sel: false,
            focus_wheel_accum_px: 0.0,
            toolbar_wheel: (0, 0.0),
            pinned_focus_coin: None,
            wheel_accum_px: 0.0,
            points_fetch_due: None,
            mini: env_override("MINI").as_deref() == Some("1"),
            meta_fail_count: 0,
            next_retry_at: None,
            layout_saved_at: Instant::now(),
            last_layout: String::new(),
            focus_zone: match env_override("FOCUS").as_deref() {
                Some("sidebar") => Some(FocusZone::Sidebar),
                Some("market") => Some(FocusZone::Market),
                Some("tf") => Some(FocusZone::Timeframe),
                Some("points") => Some(FocusZone::PointsGrid),
                Some("main") => Some(FocusZone::Main),
                _ => None,
            },
            sidebar_sel: 0,
            wall_cursor: env_override("CURSOR")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(0)
                .min(WALL_COUNT - 1),
            wall_cols: 6,
            list_sel: 0,
            zone_rects: [None; 5],
            sidebar_item_rects: Vec::new(),
            panel_opened_at: Instant::now(),
            picker_rect: None,
            tab_down_at: None,
            tab_shift: false,
            cheatsheet: env_override("CHEATSHEET").as_deref() == Some("1"),
            sidebar_drag: None,
            last_esc_at: None,
            esc_down_at: None,
            esc_long_fired: false,
            text_input_focused: false,
            pending_letter: None,
            list_scroll_to_sel: false,
            prefetch_total: 0,
            prefetch_done: 0,
            last_prefetch_at: None,
            mini_snapshot: None,
            mini_cycle_at: Instant::now(),
            mini_wheel_accum: 0.0,
            dock_scope,
            win_anim: None,
            firework: None,
            dock_pos,
            dock_pos_saved_at: Instant::now(),
            dock_landed: false,
            pending_maximize: if start_maximized { Some(Instant::now()) } else { None },
            sidebar_toggle_rect: None,
            version_rect: None,
            hold_toggle_at: None,
            hold_toggle_source: 0,
            hold_toggle_fired: false,
            update_state: match env_override("UPDATE").as_deref() {
                // Preview overrides: fake update states for
                // screenshots (2.9.38: every version-button
                // state, so label fit can be eyeballed).
                Some("available") => UpdateState::Available(Release {
                    version: "2.9.41".into(), tag: "v2.9.41".into(),
                    html_url: String::new(), exe: None, zip: None,
                }),
                Some("checking") => UpdateState::Checking,
                Some("uptodate") => UpdateState::UpToDate,
                Some("downloading") => UpdateState::Downloading(Release {
                    version: "2.9.41".into(), tag: "v2.9.41".into(),
                    html_url: String::new(), exe: None, zip: None,
                }, 100, 100),
                Some("restart") => UpdateState::ReadyToRestart(
                    "2.9.41".into(), std::path::PathBuf::new()),
                Some("zip") => UpdateState::ZipDownloaded(
                    std::path::PathBuf::new()),
                Some("failed") => UpdateState::Failed(
                    "preview failure".into()),
                _ => UpdateState::Idle,
            },
            // Preview: start the dot lap so screenshots show it.
            check_anim_start: if env_override("UPDATE").as_deref() == Some("checking") {
                Some(Instant::now())
            } else { None },
            check_anim_dur: 2.0,
            pending_update: None,
            header_menu: match env_override("MENU").as_deref() {
                Some("market") => Some(1),
                Some("tf") => Some(2),
                Some("points") => Some(3),
                Some("grid") => Some(4),
                Some("sort") => Some(25),
                _ => None,
            },
            header_menu_anchor: None,
        }
    }

    fn is_live(&self) -> bool {
        self.last_meta_ok
            .map(|t| t.elapsed() < Duration::from_secs(self.settings.refresh_secs * 2 + 30))
            .unwrap_or(false)
    }

    fn request_meta(&mut self) {
        if self.meta_in_flight {
            return;
        }
        self.meta_in_flight = true;
        self.last_meta_at = Some(Instant::now());
        let tx = self.tx.clone();
        let want_ticker = true; // ticker + per-market Top-48 picker lists
        let (gen, scope) = (self.gen, self.scope);
        std::thread::spawn(move || {
            // One parallel dex pair feeds ranking AND ticker (was 4
            // meta requests: ranking and ticker fetched separately).
            let result = api::fetch_ranking_and_ticker(scope, want_ticker);
            let _ = tx.send(Msg::Meta { gen, scope, result });
        });
    }

    /// Queue wall candles, visible page first. Coins whose in-memory
    /// series is already fresh (newest bar is the current TF bar and
    /// count covers the points) are skipped — DB cache hits must not
    /// refetch on every launch / scope / TF switch.
    fn queue_wall_candles(&mut self) {
        let pool = self.markets.len().min(WALL_COUNT);
        let range = self.effective_grid().page_range(self.grid_page, pool);
        let mut order: Vec<usize> = range.clone().collect();
        order.extend((0..pool).filter(|i| !range.contains(i)));
        let fresh_after = now_ms() - tf_millis(&self.tf);
        for i in order {
            let Some(m) = self.markets.get(i) else { continue };
            let coin = m.coin.clone();
            let fresh = self
                .candles
                .get(&coin)
                .map(|cs| {
                    cs.len() >= self.settings.points
                        && cs.last().map(|c| c.ts > fresh_after).unwrap_or(false)
                })
                .unwrap_or(false);
            if fresh {
                self.candle_fetched_at.insert(coin, Instant::now());
            } else {
                self.queue_candles(&coin, self.settings.points, false);
            }
        }
    }

    fn queue_candles(&mut self, coin: &str, points: usize, focus: bool) {
        self.queue_candles_tf(coin, &self.tf.clone(), points, focus, false);
    }

    fn queue_candles_tf(
        &mut self,
        coin: &str,
        tf: &str,
        points: usize,
        focus: bool,
        history: bool,
    ) {
        // Incremental fetch (2.9.36): a warm cache only needs
        // the last few bars. Visible lanes check memory first,
        // then SQLite (loading the cached window into memory so
        // the merge on arrival has something to merge into);
        // history checks DB coverage. Cold/short/long-gap stays
        // a full-window fetch.
        let fetch_points = if history {
            let (covered, latest) = self.db.candle_coverage(coin, tf, points * 9 / 10);
            history_fetch_points(
                covered,
                (latest > 0).then_some(latest),
                points,
                tf,
                now_ms(),
            )
        } else if tf == self.tf {
            let have = if focus {
                self.focus_candles.get(coin)
            } else {
                self.candles.get(coin)
            };
            let (len, last) = have
                .map(|cs| (cs.len(), cs.last().map(|c| c.ts)))
                .unwrap_or((0, None));
            if len >= points {
                incremental_fetch_points(len, last, points, tf, now_ms())
            } else {
                let cached = self.db.load_candles(coin, tf, points);
                let (clen, clast) = (cached.len(), cached.last().map(|c| c.ts));
                if clen > len {
                    if focus {
                        self.focus_candles.insert(coin.to_string(), cached);
                    } else {
                        self.candles.insert(coin.to_string(), cached);
                    }
                }
                incremental_fetch_points(clen.max(len), clast.or(last), points, tf, now_ms())
            }
        } else {
            points
        };
        self.queue_candles_fetch(coin, tf, points, fetch_points, focus, history);
    }

    fn queue_candles_fetch(
        &mut self,
        coin: &str,
        tf: &str,
        points: usize,
        fetch_points: usize,
        focus: bool,
        history: bool,
    ) {
        // de-duplicate: same coin+tf+size+purpose never flies twice
        let req = CandleReq {
            coin: coin.to_string(),
            tf: tf.to_string(),
            points,
            fetch_points: fetch_points.clamp(1, points.max(1)),
            focus,
            history,
        };
        if self.candle_in_flight_set.contains(&req.key()) {
            return;
        }
        if history {
            if self.history_queued.insert(req.key()) {
                self.history_queue.push(req);
                self.prefetch_total += 1;
            }
        } else if self.candle_queued.insert(req.key()) {
            self.candle_queue.push(req);
        }
    }

    /// Full-wiring DB prefetch (2.9.6): queue EVERY coin in the
    /// full market (Crypto + xyz, ~393) x every TF into the
    /// history queue, so all wired data eventually lands in
    /// SQLite. The ~300 coins nearest the current page (focus
    /// coin neighbourhood in the full ranking) go first at the
    /// current TF, then their other TFs; the rest fills in
    /// behind. Fetching is weight-budgeted background work
    /// (pump_candle_queue), respecting the HL rate limit, and
    /// anything already fresh in DB is skipped. Sidebar progress
    /// is real done/total of this queue.
    fn start_backfill(&mut self) {
        if self.backfill_started || (self.markets.is_empty() && self.all_markets.is_empty()) {
            return;
        }
        self.backfill_started = true;
        let mut coins: Vec<String> = if !self.all_markets.is_empty() {
            self.all_markets.iter().map(|t| t.market.coin.clone()).collect()
        } else {
            self.markets.iter().map(|m| m.coin.clone()).collect()
        };
        coins.dedup();
        // Order by distance from the focus coin in the ranking:
        // current-page neighbourhood first.
        let focus_coin = self.pinned_focus_coin.clone()
            .or_else(|| self.markets.get(self.focus_idx).map(|m| m.coin.clone()));
        if let Some(fc) = &focus_coin {
            if let Some(fi) = coins.iter().position(|c| c == fc) {
                let mut idx: Vec<usize> = (0..coins.len()).collect();
                idx.sort_by_key(|&i| (i as i64 - fi as i64).abs());
                coins = idx.into_iter().map(|i| coins[i].clone()).collect();
            }
        }
        let (near, rest) = coins.split_at(coins.len().min(300));
        let cur_tf = self.tf.clone();
        // Other TFs ordered by distance from the current TF.
        let cur_i = TIMEFRAMES.iter().position(|t| *t == cur_tf).unwrap_or(0) as i64;
        let mut other_tfs: Vec<&str> = TIMEFRAMES.iter().copied()
            .filter(|t| *t != cur_tf).collect();
        other_tfs.sort_by_key(|t| {
            (TIMEFRAMES.iter().position(|x| x == t).unwrap_or(0) as i64 - cur_i).abs()
        });
        let points = self.settings.points;
        let pts_for = |tf: &str| -> usize {
            if ["1d", "4h", "1h"].contains(&tf) {
                api::history_points(tf)
            } else {
                points
            }
        };
        let mut queue_if_stale = |app: &mut App, coin: &str, tf: &str| {
            let pts = pts_for(tf);
            let (covered, last_ts) = app.db.candle_coverage(coin, tf, pts * 9 / 10);
            let fresh = covered && last_ts > now_ms() - tf_millis(tf) * 2;
            if !fresh {
                // Covered-but-stale series fetch only the stale
                // gap (2.9.36); uncovered fetch the full window.
                let fetch = history_fetch_points(
                    covered,
                    (last_ts > 0).then_some(last_ts),
                    pts,
                    tf,
                    now_ms(),
                );
                app.queue_candles_fetch(coin, tf, pts, fetch, false, true);
            }
        };
        // 1) Nearby 300 at current TF. 2) Nearby 300 other TFs.
        // 3) Rest at current TF. 4) Rest other TFs.
        for coin in near { queue_if_stale(self, coin, &cur_tf.clone()); }
        for tf in &other_tfs {
            for coin in near { queue_if_stale(self, coin, tf); }
        }
        for coin in rest { queue_if_stale(self, coin, &cur_tf.clone()); }
        for tf in &other_tfs {
            for coin in rest { queue_if_stale(self, coin, tf); }
        }
    }

    /// Predictive DB prefetch (2.9.4): guess the user's next
    /// moves and warm the SQLite cache ahead of them, slowly —
    /// history queue only, weight-budgeted in idle slots,
    /// so it never competes with visible data or the HL rate
    /// limit. Targets: focus-coin neighbours (±2, for Single /
    /// mini cycling), focus coin on adjacent TFs (T key), the
    /// next Wall page, List rows below the cursor, watchlist.
    /// Anything already fresh in DB is skipped, so repeat scans
    /// cost nothing. Called on a slow timer from update().
    fn queue_predictive_prefetch(&mut self) {
        if self.all_markets.is_empty() && self.markets.is_empty() {
            return;
        }
        // Full-wiring queue is large by design (2.9.6); fetching
        // still spends only surplus token budget. Reprioritise:
        // current-page neighbourhood (focus +-150 in the full
        // ranking, ~300 coins) at the current TF jumps the queue.
        {
            let focus_coin = self.pinned_focus_coin.clone()
                .or_else(|| self.markets.get(self.focus_idx).map(|m| m.coin.clone()));
            if let Some(fc) = &focus_coin {
                if let Some(fi) = self.all_markets.iter()
                    .position(|t| &t.market.coin == fc)
                {
                    let near: std::collections::HashSet<&str> = self.all_markets
                        .iter().enumerate()
                        .filter(|(i, _)| (*i as i64 - fi as i64).abs() <= 150)
                        .map(|(_, t)| t.market.coin.as_str())
                        .collect();
                    let cur_tf = self.tf.clone();
                    self.history_queue.sort_by_key(|r| {
                        !(r.tf == cur_tf && near.contains(r.coin.as_str()))
                    });
                }
            }
        }
        let points = self.settings.points;
        let tf = self.tf.clone();
        let mut targets: Vec<(String, String, usize)> = Vec::new();
        let focus_coin = self.pinned_focus_coin.clone()
            .or_else(|| self.markets.get(self.focus_idx).map(|m| m.coin.clone()));
        // Neighbours of the focus coin in the full ranking.
        if let Some(fc) = &focus_coin {
            if let Some(i) = self.all_markets.iter().position(|t| &t.market.coin == fc) {
                for d in [-2i32, -1, 1, 2] {
                    let j = i as i32 + d;
                    if j >= 0 {
                        if let Some(t) = self.all_markets.get(j as usize) {
                            targets.push((t.market.coin.clone(), tf.clone(), chart::FOCUS_CANDLES));
                        }
                    }
                }
            }
            // Adjacent TFs for the focus coin (T / Shift+T).
            if let Some(i) = TIMEFRAMES.iter().position(|t| *t == tf) {
                for d in [-1i32, 1] {
                    let j = i as i32 + d;
                    if j >= 0 {
                        if let Some(ntf) = TIMEFRAMES.get(j as usize) {
                            targets.push((fc.clone(), ntf.to_string(), chart::FOCUS_CANDLES));
                        }
                    }
                }
            }
        }
        // Next Wall page (paging / G grid change lands there).
        let pool = self.markets.len().min(WALL_COUNT);
        if pool > 0 {
            let mode = self.effective_grid();
            let pages = mode.page_count(pool);
            if pages > 1 {
                let next = (self.grid_page + 1) % pages;
                for i in mode.page_range(next, pool) {
                    if let Some(m) = self.markets.get(i) {
                        targets.push((m.coin.clone(), tf.clone(), points));
                    }
                }
            }
        }
        // List rows just below the cursor (scrolling down).
        let list = &self.top48_lists[self.top48_scope.index()];
        for t in list.iter().skip(self.list_sel).take(16) {
            targets.push((t.market.coin.clone(), tf.clone(), points));
        }
        // Watchlist (4 key / mini cycling pool).
        for coin in self.settings.watchlist.clone() {
            targets.push((coin, tf.clone(), points));
        }
        for (coin, t, pts) in targets {
            let (covered, last_ts) = self.db.candle_coverage(&coin, &t, pts * 9 / 10);
            let fresh = covered && last_ts > now_ms() - tf_millis(&t) * 2;
            if !fresh {
                let fetch = history_fetch_points(
                    covered,
                    (last_ts > 0).then_some(last_ts),
                    pts,
                    &t,
                    now_ms(),
                );
                self.queue_candles_fetch(&coin, &t, pts, fetch, false, true);
            }
        }
    }

    /// Candle mode on demand: fetch the 300-candle long window for the
    /// focus coin. Called only while Single Chart is in candle mode;
    /// line mode never triggers this (it reuses the wall batch).
    fn ensure_focus_candles(&mut self, coin: &str) {
        let fresh = self
            .focus_fetched_at
            .get(coin)
            .map(|t| t.elapsed() < Duration::from_secs(60))
            .unwrap_or(false);
        let have = self.focus_candles.get(coin).map(|c| c.len()).unwrap_or(0);
        if fresh && have >= chart::FOCUS_CANDLES {
            return;
        }
        // DB cache first (instant), fetch only if short or stale.
        if have < chart::FOCUS_CANDLES {
            let cs = self.db.load_candles(coin, &self.tf.clone(), chart::FOCUS_CANDLES);
            if cs.len() > have {
                self.focus_candles.insert(coin.to_string(), cs);
            }
        }
        let attempted_recently = self
            .focus_attempt_at
            .get(coin)
            .map(|t| t.elapsed() < Duration::from_secs(30))
            .unwrap_or(false);
        if attempted_recently {
            return;
        }
        self.focus_attempt_at.insert(coin.to_string(), Instant::now());
        let texts = i18n::t(self.settings.lang);
        self.status_msg = format!(
            "{} {} {}×{}…",
            texts.fetching_candles, coin, chart::FOCUS_CANDLES, self.tf
        );
        self.queue_candles(coin, chart::FOCUS_CANDLES, true);
    }

    fn pump_candle_queue(&mut self) {
        // Refill the weight token budget (2.9.36) even during
        // cooldown, so recovery pacing reflects elapsed time.
        {
            let now = Instant::now();
            let elapsed = now.duration_since(self.rate_tokens_at).as_secs_f64();
            self.rate_tokens_at = now;
            let refill = candle_budget_refill_per_sec(self.settings.refresh_secs);
            self.rate_tokens =
                (self.rate_tokens + elapsed * refill).min(CANDLE_BUDGET_CAPACITY);
        }
        // Global 429 cooldown (2.9.7): dispatch nothing until it
        // expires — visible or prefetch alike.
        if let Some(until) = self.rate_cooldown_until {
            if Instant::now() < until {
                return;
            }
            self.rate_cooldown_until = None;
        }
        // Current screen first (2.9.7): re-sort the visible queue
        // every pump so whatever is loading on screen right now
        // (focus coin, visible Wall page) jumps ahead of pool /
        // list / stale-TF leftovers. Stable sort keeps FIFO
        // inside each priority band.
        if self.candle_queue.len() > 1 {
            let pool_n = self.markets.len().min(WALL_COUNT);
            let range = self.effective_grid().page_range(self.grid_page, pool_n);
            let visible: Vec<String> = range
                .filter_map(|i| self.markets.get(i).map(|m| m.coin.clone()))
                .collect();
            let pool: Vec<String> = self
                .markets
                .iter()
                .take(pool_n)
                .map(|m| m.coin.clone())
                .collect();
            let cur_tf = self.tf.clone();
            self.candle_queue.sort_by_key(|r| {
                candle_priority(r.focus, &r.coin, &r.tf, &cur_tf, &visible, &pool)
            });
        }
        loop {
            // Concurrency (2.9.36, weight-budgeted): visible
            // 12-wide at 35ms start spacing — a 24-coin wall
            // (504 weight of the 1200/min IP budget) measured
            // 1.81s vs 2.72s at 8-wide/50ms and ~3.2s for the
            // old 3-wide/120ms. History flies
            // 3-wide at 150ms spacing, but only once nothing
            // visible is queued OR in flight and only down to
            // the 1% token reserve (2.9.37: 99% of the
            // 1200/min budget, rendering filled first, the
            // rest silently behind). Visible requests always dispatch
            // (spending tokens, possibly into deficit): the
            // 429 global cooldown remains the hard backstop.
            let since_visible = self
                .last_visible_start
                .map(|t| t.elapsed())
                .unwrap_or(Duration::from_secs(60));
            let since_history = self
                .last_history_start
                .map(|t| t.elapsed())
                .unwrap_or(Duration::from_secs(60));
            let history_cost = self
                .history_queue
                .first()
                .map(|r| candle_request_weight(r.fetch_points))
                .unwrap_or(0.0);
            let req = if !self.candle_queue.is_empty()
                && self.visible_in_flight < VISIBLE_CANDLE_CONCURRENCY
                && self.candle_in_flight < TOTAL_CANDLE_CONCURRENCY
                && since_visible >= Duration::from_millis(VISIBLE_CANDLE_START_MS)
            {
                let req = self.candle_queue.remove(0);
                self.candle_queued.remove(&req.key());
                self.last_visible_start = Some(Instant::now());
                self.visible_in_flight += 1;
                req
            } else if self.candle_queue.is_empty()
                && self.visible_in_flight == 0
                && !self.history_queue.is_empty()
                && self.history_in_flight < HISTORY_CANDLE_CONCURRENCY
                && self.candle_in_flight < TOTAL_CANDLE_CONCURRENCY
                && since_history >= Duration::from_millis(HISTORY_CANDLE_START_MS)
                && self.rate_tokens >= CANDLE_BUDGET_HISTORY_RESERVE + history_cost
            {
                let req = self.history_queue.remove(0);
                self.history_queued.remove(&req.key());
                self.last_history_start = Some(Instant::now());
                self.history_in_flight += 1;
                req
            } else {
                break;
            };
            self.rate_tokens -= candle_request_weight(req.fetch_points);
            self.candle_in_flight_set.insert(req.key());
            self.candle_in_flight += 1;
            let tx = self.tx.clone();
            let gen = self.gen;
            std::thread::spawn(move || {
                let result = api::fetch_candles(&req.coin, &req.tf, req.fetch_points);
                let _ = tx.send(Msg::Candles {
                    gen,
                    coin: req.coin,
                    tf: req.tf,
                    points: req.points,
                    fetch_points: req.fetch_points,
                    focus: req.focus,
                    history: req.history,
                    result,
                });
            });
        }
    }

    fn request_daily(&mut self, coin: &str) {
        if self.daily_hl.contains_key(coin) {
            return;
        }
        let tx = self.tx.clone();
        let coin = coin.to_string();
        std::thread::spawn(move || {
            if let Ok(cs) = api::fetch_candles(&coin, "1d", 2) {
                if let Some(last) = cs.last() {
                    let _ = tx.send(Msg::Daily { coin, high: last.high, low: last.low });
                }
            }
        });
    }

    /// Switch timeframe (toolbar buttons, ‹ ›, Q–I, Wall ←/→).
    fn set_tf(&mut self, tf: &str) {
        if self.tf != tf {
            self.tf = tf.to_string();
            self.on_scope_or_tf_changed();
        }
    }

    /// Jump wall points to a preset tier (60/90/180;
    /// toolbar ▲▼, settings presets): slice from DB cache when it
    /// already holds enough, refetch only the short ones.
    fn set_points(&mut self, points: usize) {
        let points = clamp_points(points);
        if self.settings.points == points {
            return;
        }
        self.settings.points = points;
        self.settings.save(&self.db);
        self.points_fetch_due = None;
        self.grid_page = 0;
        self.page_started = Instant::now();
        self.apply_points_fetch();
    }

    /// Wheel adjust on the Wall page: reversed, 10 points per notch (2.9.7),
    /// clamped 60..=180. The value (and window label) updates
    /// instantly — decreasing slices the loaded series, increasing
    /// shows what is loaded — while the candle fetch is debounced
    /// until scrolling settles, so a fast scroll never fires a
    /// 24-coin request per notch.
    fn wheel_set_points(&mut self, points: usize) {
        let points = clamp_points(points);
        if self.settings.points == points {
            return;
        }
        self.settings.points = points;
        self.db.set_setting("points", &points.to_string());
        let need_more = self
            .markets
            .iter()
            .take(WALL_COUNT)
            .any(|m| self.candles.get(&m.coin).map(|c| c.len()).unwrap_or(0) < points);
        self.points_fetch_due = if need_more {
            Some(Instant::now() + Duration::from_millis(350))
        } else {
            None
        };
    }

    /// Load DB cache for the current points value and queue fetches
    /// for coins still short.
    fn apply_points_fetch(&mut self) {
        let points = self.settings.points;
        self.gen += 1;
        self.candle_fetched_at.clear();
        let coins: Vec<String> = self.markets.iter().map(|m| m.coin.clone()).collect();
        let cached = self.db.load_candles_batch(&coins, &self.tf.clone(), points);
        for (coin, cs) in cached {
            if cs.len() >= points {
                self.candles.insert(coin, cs);
            }
        }
        self.queue_wall_candles();
    }

    /// Open a coin's K-line (candle) Single Chart from the Top-48
    /// picker or the ticker tape. The coin may sit outside the
    /// Top-24 ranking: it is pinned so meta refreshes keep showing
    /// it (appended after the ranking; wall pool stays Top 24),
    /// and the Dock Loop pauses so the picked coin stays put.
    fn open_coin_candle(&mut self, coin: String) {
        self.pinned_focus_coin = Some(coin.clone());
        if self.markets.iter().any(|m| m.coin == coin)
            || self.ticker.iter().any(|t| t.market.coin == coin)
            || self
                .top48_lists
                .iter()
                .any(|l| l.iter().any(|t| t.market.coin == coin))
            || self.all_markets.iter().any(|t| t.market.coin == coin)
        {
            self.apply_pinned_focus();
            self.switch_view(View::Focus);
            self.chart_view.offset = 0; // keep user candle count (2.9.3)
        } else {
            // Not loaded yet: resolve when the next ranking lands.
            self.pending_focus_coin = Some(coin);
            self.last_meta_at = None;
            self.request_meta();
        }
    }

    /// Rows currently visible in the picker: empty search = the
    /// market's Top-48 in the chosen sort order; typing searches
    /// the FULL universe across both dexes (2.7), relevance-ranked
    /// (exact > prefix > substring, volume inside a tier) unless a
    /// non-volume sort is chosen. Capped at 50 rows + total count.
    fn picker_visible_items(&self) -> (Vec<TickerItem>, usize) {
        let Some(scope) = self.picker_open else {
            return (Vec::new(), 0);
        };
        if self.picker_watch {
            self.list_rows(None, &self.picker_query)
        } else {
            self.list_rows(Some(scope), &self.picker_query)
        }
    }

    /// Shared row builder for picker + List mode. `scope` None =
    /// watchlist tab (manual order unless a sort is chosen).
    fn list_rows(&self, scope: Option<Scope>, query: &str) -> (Vec<TickerItem>, usize) {
        if !query.trim().is_empty() {
            let (mut hits, total) = search_markets(&self.all_markets, query, usize::MAX);
            if self.settings.sort_mode != SortMode::Volume
                && self.settings.sort_mode != SortMode::Custom
            {
                sort_items(&mut hits, self.settings.sort_mode);
            }
            return (hits, total);
        }
        match scope {
            Some(scope) => {
                // Full market (2.9.3): HL = Crypto+xyz combined
                // (~393), Crypto/xyz = whole dex, not Top 48.
                // all_markets already carries combined rank.
                let mut items: Vec<TickerItem> = match scope {
                    Scope::Hl => self.all_markets.clone(),
                    Scope::Crypto | Scope::Xyz => self.all_markets.iter()
                        .filter(|i| i.source == scope).cloned().collect(),
                };
                if items.is_empty() {
                    items = self.top48_lists[scope.index()].clone();
                }
                let mode = if self.settings.sort_mode == SortMode::Custom {
                    SortMode::Volume
                } else {
                    self.settings.sort_mode
                };
                sort_items(&mut items, mode);
                let n = items.len();
                (items, n)
            }
            None => {
                // Watchlist: stored manual order, live data joined
                // from the full universe; coins not loaded yet show
                // as placeholders so the list never loses entries.
                let mut items: Vec<TickerItem> = self
                    .settings
                    .watchlist
                    .iter()
                    .map(|coin| {
                        self.all_markets
                            .iter()
                            .find(|t| &t.market.coin == coin)
                            .cloned()
                            .unwrap_or_else(|| TickerItem {
                                market: Market {
                                    coin: coin.clone(),
                                    price: 0.0,
                                    prev_day_px: 0.0,
                                    day_volume: 0.0,
                                    funding: 0.0,
                                    open_interest: 0.0,
                                    day_high: 0.0,
                                    day_low: 0.0,
                                },
                                source: if coin.starts_with("xyz:") {
                                    Scope::Xyz
                                } else {
                                    Scope::Crypto
                                },
                                rank: 0,
                            })
                    })
                    .collect();
                if self.settings.sort_mode != SortMode::Custom {
                    sort_items(&mut items, self.settings.sort_mode);
                }
                let n = items.len();
                (items, n)
            }
        }
    }

    fn picker_filtered_coins(&self) -> Vec<String> {
        self.picker_visible_items()
            .0
            .iter()
            .map(|t| t.market.coin.clone())
            .collect()
    }

    /// Star toggle (picker / List rows / wall right-click / Single
    /// header): persists to DB immediately.
    fn toggle_watch(&mut self, coin: &str) {
        toggle_watchlist(&mut self.settings.watchlist, coin);
        self.settings.save(&self.db);
    }

    fn set_sort_mode(&mut self, mode: SortMode) {
        if self.settings.sort_mode != mode {
            self.settings.sort_mode = mode;
            self.settings.save(&self.db);
            self.picker_sel = 0;
        }
    }

    /// Shared handling for list/picker row actions. `pick_scope`
    /// is the wall scope a Pick should follow.
    fn handle_row_action(&mut self, action: Option<RowAction>, pick_scope: Scope) {
        match action {
            Some(RowAction::Pick(coin, _)) => self.pick_coin(pick_scope, coin),
            Some(RowAction::ToggleWatch(coin)) => self.toggle_watch(&coin),
            Some(RowAction::MoveWatch(coin, dir)) => {
                move_watchlist(&mut self.settings.watchlist, &coin, dir);
                self.settings.save(&self.db);
            }
            Some(RowAction::Sort(mode)) => self.set_sort_mode(mode),
            Some(RowAction::OpenHl(coin)) => open_hl_page(&coin),
            Some(RowAction::Pin(coin)) => {
                self.picker_open = None;
                self.open_coin_candle(coin);
            }
            None => {}
        }
    }

    /// Open/switch/close the coin picker for a market, resetting
    /// search + highlight. Same market again toggles it closed.
    fn toggle_picker(&mut self, scope: Scope) {
        let was_watch = self.picker_watch;
        self.picker_watch = false;
        self.picker_open = if self.picker_open == Some(scope) && !was_watch {
            None
        } else {
            Some(scope)
        };
        if self.picker_open.is_some() {
            self.panel_opened_at = Instant::now();
        }
        self.picker_query.clear();
        self.picker_sel = 0;
        self.picker_scroll_to_sel = true;
        self.top48_wanted = true;
        if self.picker_open.is_some() && self.top48_lists[scope.index()].is_empty() {
            self.last_meta_at = None;
            self.request_meta();
        }
    }

    /// Key 4 / header button: watchlist picker, same list UI
    /// as 1/2/3 (arrows + Enter + Esc + search).
    fn toggle_watch_picker(&mut self) {
        if self.picker_open.is_some() && self.picker_watch {
            self.picker_open = None;
            self.picker_watch = false;
        } else {
            self.picker_open = Some(Scope::Hl);
            self.picker_watch = true;
            self.panel_opened_at = Instant::now();
            self.top48_wanted = true;
        }
        self.picker_query.clear();
        self.picker_sel = 0;
        self.picker_scroll_to_sel = true;
    }

    /// Pick a coin from a market's Top-48 list (picker dropdown,
    /// Top-48 page): the wall scope follows the picked market, then
    fn pick_coin(&mut self, scope: Scope, coin: String) {
        self.picker_open = None;
        self.picker_query.clear();
        // Cross-market search pick: if the coin lives on the other
        // dex and the picker market doesn't contain it, the wall
        // scope follows the coin's own market; HL contains both.
        let scope = if scope == Scope::Hl {
            scope
        } else if let Some(item) = self.all_markets.iter().find(|t| t.market.coin == coin) {
            if item.source == scope { scope } else { item.source }
        } else {
            scope
        };
        self.top48_scope = scope;
        self.list_watch_tab = false;
        if self.scope != scope {
            self.scope = scope;
            self.pinned_focus_coin = Some(coin.clone());
            self.on_scope_or_tf_changed();
        }
        self.open_coin_candle(coin);
    }

    /// Full volume ranking for the current 1/2/3 filter (2.9.22):
    /// 1 HL = Crypto+xyz combined, 2 Crypto, 3 xyz — the digits
    /// are only Wall/List filters. Wall cells stay Top 24; the
    /// coin button, Single arrows and picker use this full list.
    fn full_ranked_coins(&self) -> Vec<String> {
        if self.wall_watch {
            return self.settings.watchlist.clone();
        }
        let mut coins: Vec<String> = self.all_markets.iter()
            .filter(|t| self.scope == Scope::Hl || t.source == self.scope)
            .map(|t| t.market.coin.clone())
            .collect();
        if coins.is_empty() {
            coins = self.markets.iter().take(WALL_COUNT)
                .map(|m| m.coin.clone()).collect();
        }
        coins
    }

    /// Rank label for the header coin button: position in the
    /// full filtered ranking (a pinned coin beyond the wall
    /// Top 24 shows its real rank, e.g. #137, not #25).
    fn focus_rank_label(&self) -> usize {
        if let Some(m) = self.markets.get(self.focus_idx) {
            let coins = self.full_ranked_coins();
            if let Some(i) = coins.iter().position(|c| c == &m.coin) {
                return i + 1;
            }
        }
        self.focus_idx + 1
    }

    /// Step the focus coin through the FULL ranking (2.9.22),
    /// wrapping at both ends. Inside Top 24 the wall cursor and
    /// page follow; beyond 24 the coin is pinned after the wall
    /// pool so Wall cells remain Top 24 untouched.
    fn step_focus_full_rank(&mut self, steps: i32) {
        let coins = self.full_ranked_coins();
        if coins.is_empty() || steps == 0 { return; }
        let cur_coin = self.markets.get(self.focus_idx)
            .map(|m| m.coin.clone());
        let cur = cur_coin.as_ref()
            .and_then(|c| coins.iter().position(|x| x == c))
            .unwrap_or(0);
        let next = hyperliquid_terminal::model::full_rank_loop_idx(
            cur, steps, coins.len());
        let coin = coins[next].clone();
        if let Some(i) = self.markets.iter().take(WALL_COUNT)
            .position(|m| m.coin == coin)
        {
            self.pinned_focus_coin = None;
            // Drop any previously pinned coin beyond the wall.
            self.markets.truncate(WALL_COUNT);
            self.focus_idx = i;
            self.wall_cursor = i;
            if self.view == View::Wall {
                let mode = self.effective_grid();
                self.grid_page = i / mode.cells().max(1);
                self.page_started = Instant::now();
            }
        } else {
            self.pinned_focus_coin = Some(coin.clone());
            self.apply_pinned_focus();
            // Header window % needs this coin's candles too.
            if !self.candles.contains_key(&coin) {
                let pts = self.settings.points;
                self.queue_candles(&coin, pts, false);
            }
        }
        self.chart_view.offset = 0;
        self.last_switch = Instant::now();
    }

    /// Point focus_idx at the pinned coin, appending its market
    /// after the Top-24 ranking when it ranks below 24.
    fn apply_pinned_focus(&mut self) {
        let Some(coin) = self.pinned_focus_coin.clone() else { return };
        if let Some(i) = self.markets.iter().position(|m| m.coin == coin) {
            self.focus_idx = i;
        } else if let Some(item) = self
            .top48_lists
            .iter()
            .flatten()
            .find(|t| t.market.coin == coin)
            .or_else(|| self.ticker.iter().find(|t| t.market.coin == coin))
            .or_else(|| self.all_markets.iter().find(|t| t.market.coin == coin))
        {
            self.markets.truncate(WALL_COUNT);
            self.markets.push(item.market.clone());
            self.focus_idx = self.markets.len() - 1;
        }
    }

    fn effective_grid(&self) -> GridMode {
        effective_grid(self.settings.grid_mode, self.grid_capacity_mode)
    }

    /// G / grid button: cycle 24 -> 1 -> 2x2 -> 2x4 -> 24
    /// from the EFFECTIVE mode (manual choice then sticks while
    /// it fits; shrinking below it auto-downgrades).
    fn cycle_grid_mode(&mut self) {
        self.settings.grid_mode = self.effective_grid().stepped(1);
        self.settings.save(&self.db);
        self.grid_page = 0;
        self.page_started = Instant::now();
    }

    /// Wall 1/2/3 (2.9.7): switch the Wall market directly,
    /// no picker menu. Single keeps the picker; List switches
    /// its own tabs.
    fn switch_wall_scope(&mut self, scope: Scope) {
        let was_watch = self.wall_watch;
        self.wall_watch = false;
        if self.scope != scope || was_watch {
            self.scope = scope;
            self.top48_scope = scope;
            self.pinned_focus_coin = None;
            self.on_scope_or_tf_changed();
        }
    }

    /// Wall 4 (2.9.7): Wall pool becomes the watchlist directly.
    fn switch_wall_watch(&mut self) {
        if self.settings.watchlist.is_empty() {
            self.status_msg = if self.settings.lang == Lang::Zh {
                "自選清單係空嘅".to_string()
            } else {
                "Watchlist is empty".to_string()
            };
            return;
        }
        self.wall_watch = true;
        self.rebuild_wall_watch();
        self.on_scope_or_tf_changed();
    }

    /// Current market state for the one-button header (2.9.8):
    /// 0 HL, 1 Crypto, 2 xyz, 3 watchlist.
    fn market_state(&self) -> usize {
        match self.view {
            View::Wall if self.wall_watch => 3,
            View::List if self.list_watch_tab => 3,
            View::List => self.top48_scope.index(),
            View::Focus if self.picker_watch && self.picker_open.is_some() => 3,
            _ => self.scope.index(),
        }
    }

    /// Rotate the market button (click / hover wheel, 2.9.8).
    /// Per-page behaviour is unchanged: Wall switches its pool
    /// directly, List switches its tab, Single follows with the
    /// picker. 1/2/3/4 keys keep working as before.
    fn cycle_market_state(&mut self, steps: i32) {
        if steps == 0 {
            return;
        }
        let next = (self.market_state() as i32 + steps).clamp(0, 3) as usize; // 2.9.17 ends stop
        self.set_market_state(next);
    }

    /// Pick a market state directly (dropdown list, 2.9.24).
    fn set_market_state(&mut self, next: usize) {
        match self.view {
            View::Wall => {
                if next == 3 {
                    self.switch_wall_watch();
                } else {
                    self.switch_wall_scope(Scope::ALL[next]);
                }
            }
            View::List => {
                if next == 3 {
                    self.list_watch_tab = true;
                } else {
                    self.top48_scope = Scope::ALL[next];
                    self.list_watch_tab = false;
                }
                self.list_sel = 0;
                self.top48_wanted = true;
            }
            _ => {
                if next == 3 {
                    if !(self.picker_watch && self.picker_open.is_some()) {
                        self.toggle_watch_picker();
                    }
                } else {
                    let scope = Scope::ALL[next];
                    if self.picker_open.is_some() {
                        if self.picker_watch || self.picker_open != Some(scope) {
                            self.toggle_picker(scope);
                        }
                    } else if self.scope != scope {
                        self.scope = scope;
                        self.top48_scope = scope;
                        self.pinned_focus_coin = None;
                        self.on_scope_or_tf_changed();
                    }
                }
            }
        }
    }

    fn rebuild_wall_watch(&mut self) {
        let watch = self.settings.watchlist.clone();
        let mut pool: Vec<Market> = Vec::new();
        for coin in &watch {
            if let Some(item) = self.all_markets.iter().find(|t| &t.market.coin == coin) {
                pool.push(item.market.clone());
            } else if let Some(m) = self.markets.iter().find(|m| &m.coin == coin) {
                pool.push(m.clone());
            }
        }
        if !pool.is_empty() {
            self.markets = pool;
        }
    }

    fn on_scope_or_tf_changed(&mut self) {
        self.grid_page = 0;
        self.page_started = Instant::now();
        self.gen += 1;
        self.candle_queue.clear();
        self.candle_queued.clear();
        self.candle_in_flight_set.clear();
        self.candle_fetched_at.clear();
        self.chart_view.offset = 0; // keep user candle count (2.9.3)
        // Show whatever DB has for the new scope/tf instantly.
        // Watchlist wall keeps its own pool (2.9.7).
        if self.wall_watch {
            self.rebuild_wall_watch();
        } else {
            let snap = self.db.load_last_markets(self.scope);
            if !snap.is_empty() {
                self.markets = snap;
            }
        }
        self.candles.clear();
        self.focus_candles.clear();
        self.focus_fetched_at.clear();
        self.focus_attempt_at.clear();
        self.apply_pinned_focus();
        let coins: Vec<String> = self.markets.iter().map(|m| m.coin.clone()).collect();
        self.candles = self
            .db
            .load_candles_batch(&coins, &self.tf.clone(), self.settings.points);
        self.queue_wall_candles();
        self.last_meta_at = None;
        self.request_meta();
    }

    fn start_update_check(&mut self) {
        self.update_state = UpdateState::Checking;
        // Random 2.0-3.7s checking animation (2.9.34).
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        self.check_anim_dur = 2.0 + (nanos % 1700) as f32 / 1000.0;
        self.check_anim_start = Some(Instant::now());
        self.pending_update = None;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::UpdateCheck(update::check_latest()));
        });
    }

    fn start_update_download(&mut self, rel: Release) {
        let (asset, is_exe, dest) = if let Some(exe) = rel.exe.clone() {
            match update::staged_exe_path() {
                Ok(p) => (exe, true, p),
                Err(e) => { self.update_state = UpdateState::Failed(e); return; }
            }
        } else if let Some(zip) = rel.zip.clone() {
            let dir = update::current_exe().ok()
                .and_then(|p| p.parent().map(|d| d.to_path_buf()))
                .unwrap_or_else(std::env::temp_dir);
            let dest = dir.join(&zip.name);
            (zip, false, dest)
        } else {
            self.update_state = UpdateState::Failed(
                "release has no exe/zip asset".into());
            return;
        };
        let version = rel.version.clone();
        self.update_state = UpdateState::Downloading(rel, 0, asset.size);
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let txp = tx.clone();
            let result = update::download(&asset, &dest, move |done, total| {
                let _ = txp.send(Msg::UpdateProgress(done, total));
            }).map(|_| dest);
            let _ = tx.send(Msg::UpdateDownloaded(is_exe, version, result));
        });
    }

    fn poll_messages(&mut self) {
        if self.pending_update.is_some() {
            let elapsed = self
                .check_anim_start
                .map(|t| t.elapsed().as_secs_f32())
                .unwrap_or(99.0);
            if elapsed >= self.check_anim_dur {
                if let Some(next) = self.pending_update.take() {
                    self.update_state = next;
                    // Checking done: small firework at the
                    // version button (sidebar bottom).
                    self.firework = Some((
                        Instant::now(),
                        self.version_rect.map(|r| r.center()).unwrap_or(egui::Pos2::new(98.0, 700.0)),
                    ));
                }
                self.check_anim_start = None;
            }
        }
        // Per-frame budget (2.9.40): a meta + candle burst
        // used to be processed whole in one frame, spiking
        // frame time exactly while data was loading.
        let poll_start = Instant::now();
        let mut poll_count = 0usize;
        self.poll_backlog = false;
        while let Ok(msg) = self.rx.try_recv() {
            poll_count += 1;
            match msg {
                Msg::Meta { gen, scope, result } => {
                    self.meta_in_flight = false;
                    if gen != self.gen || scope != self.scope {
                        continue; // stale response, discard
                    }
                    match result {
                        Ok((markets, ticker, lists, all)) => {
                            if !ticker.is_empty() {
                                self.ticker = ticker;
                            }
                            if lists.iter().any(|l| !l.is_empty()) {
                                self.top48_lists = lists;
                            }
                            if !all.is_empty() {
                                self.all_markets = all;
                            }
                            self.db.save_last_markets(scope, &markets);
                            if self.wall_watch {
                                self.rebuild_wall_watch();
                            } else {
                                self.markets = markets;
                            }
                            // Top-48/ticker pick on a coin outside the
                            // Top 24: resolve now the ranking landed.
                            if let Some(coin) = self.pending_focus_coin.take() {
                                self.open_coin_candle(coin);
                            } else {
                                // Keep a pinned pick (rank > 24) in
                                // place across ranking refreshes.
                                self.apply_pinned_focus();
                            }
                            // Backfill only after the first screen is
                            // loaded (+8s), never competing with it.
                            if !self.backfill_started && self.backfill_due.is_none() {
                                self.backfill_due =
                                    Some(Instant::now() + Duration::from_secs(8));
                            }
                            if self.meta_fail_count > 0 {
                                let texts = i18n::t(self.settings.lang);
                                self.status_msg = texts.recovered.to_string();
                            }
                            self.meta_fail_count = 0;
                            self.next_retry_at = None;
                            self.last_meta_ok = Some(Instant::now());
                            self.queue_wall_candles();
                        }
                        Err(e) => {
                            self.meta_fail_count += 1;
                            let backoff = (5u64 << self.meta_fail_count.min(4)).min(60);
                            self.next_retry_at =
                                Some(Instant::now() + Duration::from_secs(backoff));
                            self.status_msg = e;
                        }
                    }
                }
                Msg::Candles { gen, coin, tf, points, fetch_points, focus, history, result } => {
                    self.candle_in_flight = self.candle_in_flight.saturating_sub(1);
                    if history {
                        self.history_in_flight = self.history_in_flight.saturating_sub(1);
                    } else {
                        self.visible_in_flight = self.visible_in_flight.saturating_sub(1);
                    }
                    let req = CandleReq {
                        coin: coin.clone(),
                        tf: tf.clone(),
                        points,
                        fetch_points,
                        focus,
                        history,
                    };
                    self.candle_in_flight_set.remove(&req.key());
                    // 429 (2.9.7): start/extend the global cooldown
                    // and put the request back at the FRONT of its
                    // queue — loading cells retry first once the
                    // cooldown expires instead of waiting for the
                    // next meta refresh. Success clears the streak.
                    // 2.9.36: also drain the token budget so history
                    // stays parked long after the cooldown ends.
                    match &result {
                        Ok(_) => self.rate_fail_streak = 0,
                        Err(e) if e.contains("429") => {
                            self.rate_fail_streak += 1;
                            let secs = rate_cooldown_secs(self.rate_fail_streak);
                            self.rate_cooldown_until =
                                Some(Instant::now() + Duration::from_secs(secs));
                            self.rate_tokens = self.rate_tokens.min(-300.0);
                            self.status_msg = if self.settings.lang == Lang::Zh {
                                format!("限流 (429) · 等 {secs} 秒")
                            } else {
                                format!("rate limited (429) · {secs}s")
                            };
                            if history {
                                if self.history_queued.insert(req.key()) {
                                    self.history_queue.insert(0, req);
                                }
                            } else if self.candle_queued.insert(req.key()) {
                                self.candle_queue.insert(0, req);
                            }
                            continue;
                        }
                        Err(_) => {}
                    }
                    if history {
                        self.prefetch_done += 1;
                        // Cache fill only: always store, never disturb
                        // the visible wall (even after scope/TF switches).
                        // Incremental rows merge into SQLite by PK.
                        if let Ok(cs) = result {
                            let _ = self.db_writer.send((coin, tf, cs));
                        }
                        continue;
                    }
                    if let Ok(cs) = result {
                        if !cs.is_empty() {
                            // Store even if the user already switched
                            // scope/TF: background DB fill continues
                            // (2.9.36), only the display merge is
                            // generation-gated. The writer upserts
                            // just these fetched rows, changed-only.
                            let _ = self.db_writer.send((coin.clone(), tf.clone(), cs.clone()));
                            if gen == self.gen && tf == self.tf {
                                if focus {
                                    let existing = self
                                        .focus_candles
                                        .get(&coin)
                                        .cloned()
                                        .unwrap_or_default();
                                    let merged = merge_candles(&existing, &cs, points);
                                    let n = merged.len();
                                    self.focus_candles.insert(coin.clone(), merged);
                                    self.focus_fetched_at.insert(coin.clone(), Instant::now());
                                    let texts = i18n::t(self.settings.lang);
                                    self.status_msg =
                                        format!("{} {} {}×{}", texts.fetched_candles, coin, n, tf);
                                } else {
                                    let existing = self
                                        .candles
                                        .get(&coin)
                                        .cloned()
                                        .unwrap_or_default();
                                    let merged = merge_candles(&existing, &cs, points);
                                    self.candles.insert(coin.clone(), merged);
                                    self.candle_fetched_at.insert(coin, Instant::now());
                                }
                            }
                        }
                    }
                }
                Msg::Daily { coin, high, low } => {
                    self.daily_hl.insert(coin, (high, low));
                }
                Msg::UpdateCheck(result) => {
                    let next = match result {
                        Ok(rel) if update::is_newer(&rel.version, env!("CARGO_PKG_VERSION")) => {
                            UpdateState::Available(rel)
                        }
                        Ok(_) => UpdateState::UpToDate,
                        Err(e) => UpdateState::Failed(e),
                    };
                    // Hold the result until the checking
                    // animation has run its random duration.
                    let elapsed = self
                        .check_anim_start
                        .map(|t| t.elapsed().as_secs_f32())
                        .unwrap_or(99.0);
                    if elapsed < self.check_anim_dur {
                        self.pending_update = Some(next);
                    } else {
                        self.update_state = next;
                        self.check_anim_start = None;
                    }
                }
                Msg::UpdateProgress(done, total) => {
                    if let UpdateState::Downloading(_, d, t) = &mut self.update_state {
                        *d = done;
                        *t = total;
                    }
                }
                Msg::UpdateDownloaded(is_exe, version, result) => {
                    self.update_state = match result {
                        Ok(path) if is_exe => UpdateState::ReadyToRestart(version, path),
                        Ok(path) => UpdateState::ZipDownloaded(path),
                        Err(e) => UpdateState::Failed(e),
                    };
                }
            }
            if poll_count > 4 && poll_start.elapsed() > Duration::from_millis(3) {
                self.poll_backlog = true;
                break;
            }
        }
        self.pump_candle_queue();
    }

    /// Switch page. Entering Single Chart resets the Dock Loop timer so
    /// leaving the page effectively pauses the carousel (no background
    /// coin jumps, no instant jump on return).
    /// Open the full-market search picker with `query` already in
    /// the box (type-to-search, 2.9.2). The search field requests
    /// focus in ui_picker, so following letters keep typing.
    fn open_search(&mut self, query: String) {
        self.pending_letter = None;
        self.picker_open = Some(Scope::Hl);
        self.picker_watch = false;
        self.picker_query = query;
        self.picker_sel = 0;
        self.picker_scroll_to_sel = true;
        self.panel_opened_at = Instant::now();
        self.top48_wanted = true;
    }

    /// Run a lone function letter after its search window expires
    /// (2.9.2): L Wall/List, M mini, P pause, T TF cycle
    /// (Shift+T backwards), G grid cycle (Shift+G backwards,
    /// Wall only). TF/grid also live on toolbar buttons and the
    /// side wheel; arrows never change TF any more.
    fn execute_function_letter(&mut self, ctx: &egui::Context, c: char, shift: bool) {
        match c.to_ascii_lowercase() {
            'l' => self.switch_view(if self.view == View::List {
                View::Wall
            } else {
                View::List
            }),
            'm' => self.toggle_mini(ctx),
            'p' => match self.view {
                View::Wall => {
                    // P toggles wall auto-scroll (2.9.13), same
                    // state as the Wall toggle button, persisted.
                    let on = self.settings.wall_auto_scroll_on(self.effective_grid());
                    self.settings.wall_auto_scroll = Some(!on);
                    self.settings.save(&self.db);
                    self.page_started = Instant::now();
                }
                // Single: no carousel, P does nothing (2.9.38).
                _ => {}
            },
            't' => {
                if self.view != View::Settings {
                    let tf = cycle_tf_wrap(&self.tf, if shift { -1 } else { 1 });
                    self.set_tf(tf);
                }
            }
            'g' => {
                if self.view == View::Wall {
                    if shift {
                        self.settings.grid_mode = self.effective_grid().stepped(-1);
                        self.settings.save(&self.db);
                        self.grid_page = 0;
                        self.page_started = Instant::now();
                    } else {
                        self.cycle_grid_mode();
                    }
                    // Keep the cursor visible after a grid change.
                    let cells = self.effective_grid().cells().max(1);
                    self.grid_page = self.wall_cursor / cells;
                }
            }
            _ => {}
        }
    }

    fn switch_view(&mut self, target: View) {
        if self.view != target {
            // Remember where Settings was entered from so the
            // hold-Back button returns there (2.9.28).
            if target == View::Settings {
                self.settings_return_view = self.view;
            }
            // Leaving Settings discards unconfirmed draft edits
            // (2.9.17 Hold to confirm).
            if target != View::Settings {
                // Live preview (2.9.27): unconfirmed edits revert
                // to the confirmed backup on the way out.
                if let Some(backup) = self.settings_backup.take() {
                    self.settings.apply_preview_fields(&backup);
                }
                self.settings_draft = None;
            }
            self.view = target;
            if target == View::Focus {
                self.last_switch = Instant::now();
            }
            if target == View::List {
                // Picker needs the combined Top-48 pool even when
                // the ticker tape itself is switched off.
                self.top48_wanted = true;
                if self.ticker.is_empty() {
                    self.last_meta_at = None;
                    self.request_meta();
                }
            }
        }
    }

    /// Which floating panel is open. Only the coin picker remains
    /// (the ? shortcuts panel was removed in 2.9.2; hold Tab for
    /// the cheatsheet instead).
    fn current_panel(&self) -> Panel {
        if self.picker_open.is_some() {
            Panel::Picker
        } else {
            Panel::None
        }
    }

    fn close_panels(&mut self) {
        self.header_menu = None;
        self.picker_open = None;
        self.picker_watch = false;
        self.picker_query.clear();
        self.panel_opened_at = Instant::now();
    }

    fn export_csv(&mut self) {
        let Some(m) = self.markets.get(self.focus_idx) else { return };
        let coin = m.coin.clone();
        let cs = self.db.load_candles(&coin, &self.tf, 5000);
        let fname = format!("{}-{}.csv", coin.replace(':', "-"), self.tf);
        let dir = self.db.path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let path = dir.join(&fname);
        let mut out = String::from("ts,open,high,low,close,volume\n");
        for c in &cs {
            out.push_str(&format!(
                "{},{},{},{},{},{}\n",
                c.ts, c.open, c.high, c.low, c.close, c.volume
            ));
        }
        if std::fs::write(&path, out).is_ok() {
            let texts = i18n::t(self.settings.lang);
            self.status_msg = format!("{} {}", texts.exported, path.display());
        }
    }
}


/// What a list row interaction asks the app to do.
enum RowAction {
    Pick(String, Scope),
    ToggleWatch(String),
    MoveWatch(String, i32),
    Sort(SortMode),
    OpenHl(String),
    Pin(String),
}

/// Shared list rows (picker dropdown + List mode): star / rank /
/// coin / mini sparkline + window % / price / 24h % / 24h volume /
/// source. Column headers click to sort (arrow shows direction).
/// Rows are pre-filtered/sorted by the caller (search + sort live
/// in App::list_rows); sparkline uses the wall candle batch when
/// loaded. Watchlist tab in Custom order gets ↑/↓ reorder buttons.
#[allow(clippy::too_many_arguments)]
fn picker_rows(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    texts: &i18n::T,
    list: &[TickerItem],
    current_coin: Option<&str>,
    sel: Option<usize>,
    scroll_to_sel: bool,
    watchlist: &[String],
    sort_mode: SortMode,
    candles: &HashMap<String, Vec<Candle>>,
    points: usize,
    tf: &str,
    reorder: bool,
) -> Option<RowAction> {
    // Fixed-pixel columns (2.8.1): the old fraction-of-width
    // columns squeezed the window-% label into the price at
    // narrow widths ("60x15m -0$46915"). Numeric columns are
    // fixed width + right-aligned, the coin column flexes, and
    // secondary columns drop out as the row narrows
    // (model::list_columns) — text can never overlap.
    #[derive(Clone, Copy, PartialEq)]
    enum Col {
        Rank,
        Coin,
        Spark,
        Window,
        Price,
        Change,
        Volume,
        Funding,
        Source,
    }
    // (column, width px, header, sort mode, right-aligned?)
    let layout = |width: f32| -> Vec<(Col, f32, f32)> {
        // returns (col, x offset, width)
        let show = list_columns(width);
        let mut right: Vec<(Col, f32)> = Vec::new();
        if show.sparkline {
            right.push((Col::Spark, 84.0));
        }
        right.push((Col::Window, 98.0));
        right.push((Col::Price, 98.0));
        right.push((Col::Change, 80.0));
        if show.volume {
            right.push((Col::Volume, 88.0));
        }
        if show.funding {
            right.push((Col::Funding, 80.0));
        }
        if show.source {
            right.push((Col::Source, 64.0));
        }
        let reserve = if reorder { 52.0 } else { 6.0 };
        let right_w: f32 = right.iter().map(|(_, w)| w).sum();
        let coin_w = (width - 72.0 - right_w - reserve).max(70.0);
        let mut cols = vec![(Col::Rank, 28.0, 44.0), (Col::Coin, 72.0, coin_w)];
        let mut x = 72.0 + coin_w;
        for (col, w) in right {
            cols.push((col, x, w));
            x += w;
        }
        cols
    };
    let header_of = |col: Col| -> (&str, Option<SortMode>, bool) {
        match col {
            Col::Rank => (texts.rank, Some(SortMode::Volume), false),
            Col::Coin => (texts.coin, Some(SortMode::Name), false),
            Col::Spark => ("", None, false),
            Col::Window => (texts.window, None, true),
            Col::Price => (texts.price, Some(SortMode::Price), true),
            Col::Change => (texts.change24, Some(SortMode::ChangeDesc), true),
            Col::Volume => (texts.volume24, Some(SortMode::Volume), true),
            Col::Funding => (texts.funding, Some(SortMode::Funding), true),
            Col::Source => (texts.source, None, false),
        }
    };
    let width = ui.available_width();
    let cols = layout(width);
    let (hrect, _) = ui.allocate_exact_size(Vec2::new(width, 22.0), egui::Sense::hover());
    let mut action: Option<RowAction> = None;
    for (ci, (col, xoff, w)) in cols.iter().enumerate() {
        let (label, mode, right_align) = header_of(*col);
        if label.is_empty() {
            continue;
        }
        let rect = Rect::from_min_size(
            Pos2::new(hrect.left() + xoff, hrect.top()),
            Vec2::new(*w, 22.0),
        );
        let resp = ui.interact(rect, ui.id().with(("sort_hdr", ci)), egui::Sense::click());
        // 2.9.10: every sortable header toggles asc/desc; the
        // arrow shows the live direction on the active column.
        let active = mode.map(|m| m.same_column(sort_mode)).unwrap_or(false);
        let arrow = if !active {
            ""
        } else if sort_mode.is_ascending() {
            " \u{25b2}"
        } else {
            " \u{25bc}"
        };
        let (pos, align) = if right_align {
            (Pos2::new(rect.right() - 4.0, hrect.center().y), egui::Align2::RIGHT_CENTER)
        } else {
            (Pos2::new(rect.left() + 2.0, hrect.center().y), egui::Align2::LEFT_CENTER)
        };
        ui.painter_at(rect).text(
            pos,
            align,
            format!("{label}{arrow}"),
            egui::FontId::proportional(12.0),
            if active { pal.accent } else { pal.muted },
        );
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            if let Some(m) = mode {
                // Re-clicking the active column flips direction;
                // a fresh column starts at its default direction.
                let next = if m.same_column(sort_mode) {
                    sort_mode.toggled()
                } else {
                    m
                };
                action = Some(RowAction::Sort(next));
            }
        }
    }
    ui.separator();
    // Virtualised rows (2.9.3): full-market list is ~393 rows;
    // only the visible slice is drawn.
    let viewport_h = ui.available_height();
    let mut scroll_area = egui::ScrollArea::vertical()
        .auto_shrink([false, false]);
    if scroll_to_sel {
        if let Some(s) = sel {
            scroll_area = scroll_area.vertical_scroll_offset(
                (s as f32 * 36.0 - viewport_h / 2.0).max(0.0));
        }
    }
    scroll_area.show_rows(ui, 36.0, list.len().max(1), |ui, range| {
            let width = ui.available_width();
            let cols = layout(width);
            let col_rect = |rect: Rect, col: Col| -> Option<Rect> {
                cols.iter()
                    .find(|(c, _, _)| *c == col)
                    .map(|(_, xoff, w)| {
                        Rect::from_min_size(
                            Pos2::new(rect.left() + xoff, rect.top()),
                            Vec2::new(*w, rect.height()),
                        )
                    })
            };
            for this_idx in range {
                let Some(item) = list.get(this_idx) else {
                    ui.label(RichText::new(texts.no_match).color(pal.muted));
                    continue;
                };
                let m = &item.market;
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(width, 36.0), egui::Sense::click());
                let painter = ui.painter_at(rect);
                if sel == Some(this_idx) {
                    painter.rect(
                        rect,
                        8.0,
                        pal.active_bg,
                        egui::Stroke::new(1.5_f32, pal.accent),
                        egui::StrokeKind::Inside,
                    );
                } else if current_coin == Some(m.coin.as_str()) {
                    painter.rect_filled(rect, 8.0, pal.active_bg);
                    let bar = Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height()));
                    painter.rect_filled(bar, 1.5, pal.accent);
                } else if resp.hovered() {
                    painter.rect_filled(rect, 8.0, pal.hover_bg);
                }
                let cy = rect.center().y;
                let ch = m.change_24h_pct();
                // Star toggle (watchlist) — its own click target.
                let starred = watchlist.iter().any(|c| c == &m.coin);
                let star_rect = Rect::from_center_size(
                    Pos2::new(rect.left() + 14.0, cy),
                    Vec2::splat(24.0),
                );
                let star_resp = ui.interact(
                    star_rect,
                    ui.id().with(("star", &m.coin)),
                    egui::Sense::click(),
                );
                painter.text(
                    star_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    if starred { "\u{2605}" } else { "\u{2606}" },
                    egui::FontId::proportional(16.0),
                    if starred { pal.accent } else { pal.muted },
                );
                if star_resp
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(if starred {
                        texts.remove_watch
                    } else {
                        texts.add_watch
                    })
                    .clicked()
                {
                    action = Some(RowAction::ToggleWatch(m.coin.clone()));
                }
                // Window % from the wall candle batch when loaded.
                let mut win_label = "\u{2014}".to_string();
                let mut win_col = pal.muted;
                let slice: Option<&[Candle]> =
                    candles.get(&m.coin).filter(|c| c.len() >= 2).map(|cs| {
                        if cs.len() > points {
                            &cs[cs.len() - points..]
                        } else {
                            &cs[..]
                        }
                    });
                if let Some(slice) = slice {
                    if let Some(p) = window_change_pct(slice) {
                        win_label = format!("{}\u{d7}{} {}", slice.len(), tf, fmt_pct(p));
                        win_col = if p >= 0.0 { pal.up } else { pal.down };
                    }
                    if let Some(sr) = col_rect(rect, Col::Spark) {
                        let spark_rect = sr.shrink2(Vec2::new(4.0, 5.0));
                        chart::draw_mini(ui, spark_rect, slice, false, pal);
                    }
                }
                // Text cells, each clipped to its own column rect.
                let cell = |col: Col, txt: String, color: egui::Color32, size: f32, right_align: bool| {
                    if let Some(cr) = col_rect(rect, col) {
                        let (pos, align) = if right_align {
                            (Pos2::new(cr.right() - 4.0, cy), egui::Align2::RIGHT_CENTER)
                        } else {
                            (Pos2::new(cr.left() + 2.0, cy), egui::Align2::LEFT_CENTER)
                        };
                        ui.painter_at(cr).text(
                            pos,
                            align,
                            txt,
                            egui::FontId::proportional(size),
                            color,
                        );
                    }
                };
                cell(
                    Col::Rank,
                    if item.rank > 0 {
                        format!("#{}", item.rank)
                    } else {
                        "\u{2014}".into()
                    },
                    pal.muted,
                    13.0,
                    false,
                );
                cell(Col::Coin, m.coin.clone(), pal.text, 14.0, false);
                cell(Col::Window, win_label, win_col, 11.0, true);
                cell(Col::Price, fmt_price(m.price), pal.text, 13.0, true);
                cell(
                    Col::Change,
                    fmt_pct(ch),
                    if ch >= 0.0 { pal.up } else { pal.down },
                    13.0,
                    true,
                );
                cell(Col::Volume, fmt_usd(m.day_volume), pal.muted, 13.0, true);
                cell(
                    Col::Funding,
                    format!("{:.4}%", m.funding * 100.0),
                    if m.funding >= 0.0 { pal.up } else { pal.down },
                    12.0,
                    true,
                );
                if let Some(cr) = col_rect(rect, Col::Source) {
                    let dot_col = if item.source == Scope::Xyz {
                        egui::Color32::from_rgb(240, 160, 60)
                    } else {
                        pal.accent
                    };
                    let p = ui.painter_at(cr);
                    p.circle_filled(Pos2::new(cr.left() + 7.0, cy), 3.5, dot_col);
                    p.text(
                        Pos2::new(cr.left() + 16.0, cy),
                        egui::Align2::LEFT_CENTER,
                        item.source.label(),
                        egui::FontId::proportional(12.0),
                        pal.muted,
                    );
                }
                if reorder {
                    for (k, (glyph, dir)) in [("\u{2191}", -1i32), ("\u{2193}", 1i32)]
                        .iter()
                        .enumerate()
                    {
                        let r = Rect::from_center_size(
                            Pos2::new(rect.right() - 34.0 + k as f32 * 24.0, cy),
                            Vec2::splat(22.0),
                        );
                        let rr = ui.interact(
                            r,
                            ui.id().with(("move_watch", &m.coin, dir)),
                            egui::Sense::click(),
                        );
                        painter.text(
                            r.center(),
                            egui::Align2::CENTER_CENTER,
                            *glyph,
                            egui::FontId::proportional(14.0),
                            if rr.hovered() { pal.accent } else { pal.muted },
                        );
                        if rr.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            action = Some(RowAction::MoveWatch(m.coin.clone(), *dir));
                        }
                    }
                }
                if resp
                    .clone()
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    action = Some(RowAction::Pick(m.coin.clone(), item.source));
                }
                resp.context_menu(|ui| {
                    if ui.button(texts.open_single).clicked() {
                        action = Some(RowAction::Pick(m.coin.clone(), item.source));
                        ui.close();
                    }
                    if ui.button(texts.pin_coin).clicked() {
                        action = Some(RowAction::Pin(m.coin.clone()));
                        ui.close();
                    }
                    if ui
                        .button(if starred { texts.remove_watch } else { texts.add_watch })
                        .clicked()
                    {
                        action = Some(RowAction::ToggleWatch(m.coin.clone()));
                        ui.close();
                    }
                    if ui.button(texts.open_hl).clicked() {
                        action = Some(RowAction::OpenHl(m.coin.clone()));
                        ui.close();
                    }
                });
            }
        });
    action
}

/// Sidebar theme button: painter-drawn sun/moon/monitor icon only
/// (no text label; hover tooltip explains), accent border + tint
/// when selected.
fn theme_icon_button(
    ui: &mut egui::Ui,
    mode: ThemeMode,
    label: &str,
    selected: bool,
    pal: &theme::Palette,
    width: f32,
) -> bool {
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(width, 30.0), egui::Sense::click());
    let painter = ui.painter_at(rect);
    let bg = if selected {
        pal.active_bg
    } else if resp.hovered() {
        pal.hover_bg
    } else {
        pal.cell_bg
    };
    painter.rect(rect, 8.0, bg, egui::Stroke::new(1.0, if selected { pal.border } else { pal.border }), egui::StrokeKind::Inside);
    let fg = if selected { pal.text } else { pal.muted };
    theme::draw_theme_icon(&painter, mode, rect.center(), 18.0, fg, bg);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(label)
        .clicked()
}

/// One sidebar navigation row: icon + label (+ optional sub-label),
/// accent bar + tinted background when active, hover tint otherwise.
/// Layout concept only (card-style sidebar nav), written from scratch.
fn nav_item(
    ui: &mut egui::Ui,
    icon: &str,
    label: &str,
    sub: Option<&str>,
    active: bool,
    pal: &theme::Palette,
    draggable: bool,
) -> (bool, Rect, bool, bool, Option<Pos2>) {
    // All nav rows one height (2.9.42 tidy): the Single
    // coin sub-label sits right-aligned on the same line
    // instead of a second orphan line making its row taller.
    let height = 42.0;
    let width = ui.available_width();
    let sense = if draggable { egui::Sense::click_and_drag() } else { egui::Sense::click() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), sense);
    let painter = ui.painter_at(rect);
    if resp.is_pointer_button_down_on() {
        painter.rect_filled(rect, 8.0, pal.active_bg);
    } else if active {
        painter.rect_filled(rect, 8.0, pal.active_bg);
        // left accent bar
        let bar = Rect::from_min_size(rect.min, Vec2::new(3.0, height));
        painter.rect_filled(bar, 1.5, pal.accent);
    } else if resp.hovered() {
        painter.rect_filled(rect, 8.0, pal.hover_bg);
    }
    let fg = if active { pal.text } else { pal.muted };
        painter.text(
            Pos2::new(rect.left() + 14.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            icon,
            egui::FontId::proportional(16.0),
            fg,
        );
        painter.text(
            Pos2::new(rect.left() + 42.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(15.0),
            fg,
        );
        if let Some(sub) = sub {
            // Right-aligned, auto-fit so a long coin name
            // never truncates or collides with the label.
            let avail = (rect.width() - 42.0 - 64.0).max(24.0);
            let mut pt = 11.5_f32;
            loop {
                let w = ui.fonts(|f| {
                    f.layout_no_wrap(sub.to_string(), egui::FontId::proportional(pt), pal.muted)
                        .size().x
                });
                if w <= avail || pt <= 8.5 { break; }
                pt *= (avail / w).clamp(0.82, 0.98);
            }
            painter.text(
                Pos2::new(rect.right() - 12.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                sub,
                egui::FontId::proportional(pt),
                pal.muted,
            );
        }
    // 2.9.13: no grip dots, sidebar order fixed, no drag reorder.
    let pointer = resp.interact_pointer_pos();
    let resp = resp.on_hover_cursor(if draggable {
        egui::CursorIcon::Grab
    } else {
        egui::CursorIcon::PointingHand
    });
    (resp.clicked(), rect, resp.dragged(), resp.drag_stopped(), pointer)
}


/// Quiet toolbar button (2.9.1): no filled highlight. Selected =
/// accent-coloured text + thin underline; hover gets a faint bg.
fn quiet_button(ui:&mut egui::Ui,label:&str,selected:bool,size:Vec2,pal:&theme::Palette)->egui::Response{
    let (rect,resp)=ui.allocate_exact_size(size,egui::Sense::click());
    let painter=ui.painter_at(rect);
    if resp.hovered() || resp.is_pointer_button_down_on() {
        painter.rect_filled(rect, 8.0,pal.hover_bg);
    }
    painter.text(rect.center(),egui::Align2::CENTER_CENTER,label,
        egui::FontId::proportional(13.5),
        if selected { pal.accent } else { pal.muted });
    if selected {
        // Clean selected underline (2.9.3): pixel-snapped filled
        // bar, no anti-aliased glow/uneven ends.
        let ppp=ui.ctx().pixels_per_point().max(0.5);
        let snap=|v:f32| (v*ppp).round()/ppp;
        let bar=Rect::from_min_max(
            Pos2::new(snap(rect.left()+10.0),snap(rect.bottom()-4.0)),
            Pos2::new(snap(rect.right()-10.0),snap(rect.bottom()-2.0)));
        painter.rect_filled(bar,1.0,pal.accent);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn load_cjk_font(ctx: &egui::Context) {
    // Use the OS CJK font (Microsoft JhengHei on Windows) instead of
    // embedding a multi-MB font into the exe.
    let candidates = [
        r"C:\Windows\Fonts\msjh.ttc",
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\simhei.ttf",
        r"C:\Windows\Fonts\simsun.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "cjk".to_owned(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts.families.entry(family).or_default().push("cjk".to_owned());
            }
            ctx.set_fonts(fonts);
            return;
        }
    }
}

impl eframe::App for App {
    /// Clear colour follows the theme background. The default (black)
    /// showed through the 2px unpainted gap beside the sidebar as a
    /// black strip in light theme.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        let bg = theme::palette(theme::resolve_dark(self.settings.theme), self.settings.accent_hue).bg;
        [
            bg.r() as f32 / 255.0,
            bg.g() as f32 / 255.0,
            bg.b() as f32 / 255.0,
            1.0,
        ]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Text size (2.9.29): Auto toggle on = smooth scale
        // with window width (physical px, so changing ppp
        // does not feed back); off = custom percent slider.
        let width_px = ctx.screen_rect().width() * ctx.pixels_per_point();
        let target_scale = self.settings.font_scale_for_width(width_px);
        // 2.9.30 animation lag fix: while the window rect is
        // lerping, the width changes every frame, so Auto text
        // size used to call set_pixels_per_point every frame --
        // full relayout + font atlas rescale + point/physical
        // feedback on the animation rect itself. Freeze the
        // scale until the animation lands, then ease as usual.
        if self.win_anim.is_none() && (target_scale - self.applied_font_scale).abs() > 0.002 {
            // ease toward the target so resizing does not jump
            self.applied_font_scale += (target_scale - self.applied_font_scale) * 0.25;
            if (target_scale - self.applied_font_scale).abs() <= 0.002 {
                self.applied_font_scale = target_scale;
            }
            // Quantize to 0.01 steps (2.9.40): every distinct
            // pixels-per-point rebuilds the font atlas and
            // relayouts; a resize drag produced a new scale
            // almost every frame.
            let quantized = (self.applied_font_scale * 100.0).round() / 100.0;
            if (ctx.pixels_per_point() - quantized).abs() > 0.001 {
                ctx.set_pixels_per_point(quantized);
            }
            ctx.request_repaint();
        }
        let frame_start = Instant::now();
        self.frames += 1;
        // Focus lock (2.9.3): egui natively cycles widget focus
        // with Tab/arrows and activates the focused button with
        // Space/Enter — that collided with the app shortcuts
        // (Tab cycling options, settings options moving). Park
        // egui focus on a dummy id with a full event filter so
        // Tab/arrows/Esc never move widget focus. Real text
        // inputs (picker / list search) are the only exception.
        if !self.text_input_focused {
            let lock_id = egui::Id::new("hl_focus_lock");
            ctx.memory_mut(|mem| {
                if mem.focused() != Some(lock_id) {
                    mem.request_focus(lock_id);
                }
                mem.set_focus_lock_filter(lock_id, egui::EventFilter {
                    tab: true,
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    escape: true,
                });
            });
        }
        self.step_win_anim(ctx);
        // Completion firework overlay (2.9.40), foreground so
        // it sits over whichever panel is showing.
        {
            let pal_fw = theme::palette(
                theme::resolve_dark(self.settings.theme),
                self.settings.accent_hue,
            );
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("firework"),
            ));
            if env_override("FIREWORK").as_deref() == Some("1") {
                // Preview hook: frozen mid-burst at the toggle.
                let screen = ctx.screen_rect();
                let centre = if self.mini {
                    egui::Pos2::new(96.0, screen.bottom() - 26.0)
                } else {
                    self.sidebar_toggle_rect
                        .map(|r| r.center())
                        .unwrap_or(egui::Pos2::new(98.0, screen.bottom() - 210.0))
                };
                draw_firework(&painter, centre, 0.55, &pal_fw);
            } else if let Some((started, centre)) = self.firework {
                let frac = started.elapsed().as_secs_f32() / 0.45;
                if frac >= 1.0 {
                    self.firework = None;
                } else {
                    draw_firework(&painter, centre, frac, &pal_fw);
                    ctx.request_repaint();
                }
            }
        }
        self.step_pending_maximize(ctx);
        self.pin_dock(ctx);
        // Defer message processing / prefetch while animating:
        // candle batches and DB checks mid-shrink steal the
        // frame budget (2.9.30 lag fix); the channel queues.
        if self.win_anim.is_none() {
            self.poll_messages();
            if self.poll_backlog {
                ctx.request_repaint();
            }
        }
        // periodic meta refresh
        let due = self
            .next_retry_at
            .map(|t| Instant::now() >= t)
            .unwrap_or_else(|| {
                self.last_meta_at
                    .map(|t| t.elapsed() >= Duration::from_secs(self.settings.refresh_secs))
                    .unwrap_or(true)
            });
        if due {
            self.request_meta();
        }
        // Backfill gate: first screen loaded and delay elapsed.
        if self.win_anim.is_none() {
        if let Some(due_at) = self.backfill_due {
            if Instant::now() >= due_at
                && self.candle_queue.is_empty()
                && self.candle_in_flight == 0
            {
                self.backfill_due = None;
                self.start_backfill();
            }
        }
        }
        // Predictive prefetch scan (2.9.4): every 6s once the
        // first screen is in; queueing is deduped + DB-fresh
        // checked, fetching spends only surplus token budget.
        if self.win_anim.is_none()
            && self.backfill_started
            && self.last_prefetch_at
                .map(|t| t.elapsed() >= Duration::from_secs(6))
                .unwrap_or(true)
        {
            self.last_prefetch_at = Some(Instant::now());
            self.queue_predictive_prefetch();
        }
        // Wall grid paging: modes under 24 cells advance one page
        // every 10s (1 -> next coin, 2x2 -> next 4, 2x4 -> next 8).
        if self.view == View::Wall
            && self.settings.wall_auto_scroll_on(self.effective_grid())
            && !self.markets.is_empty()
            && self.page_started.elapsed() >= Duration::from_secs(10)
        {
            let pages = self.effective_grid().page_count(self.markets.len().min(WALL_COUNT));
            self.grid_page = (self.grid_page + 1) % pages;
            self.page_started = Instant::now();
        }
        // Debounced candle fetch after wheel points fine-tuning.
        if let Some(due) = self.points_fetch_due {
            if Instant::now() >= due {
                self.points_fetch_due = None;
                self.apply_points_fetch();
            }
        }
        // Single never carousels (2.9.38): the coin stays put
        // until the user switches it (arrows / picker / wheel).
        if !self.mini && self.win_anim.is_none()
            && self.settings.always_on_top != self.applied_on_top {
            self.applied_on_top = self.settings.always_on_top;
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(
                if self.applied_on_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal },
            ));
        }
        if !self.candle_queue.is_empty() || self.rate_cooldown_until.is_some() {
            // Paced queue / cooldown wakeup (2.9.7).
            ctx.request_repaint_after(Duration::from_millis(60));
        }
        if self.settings.ticker_enabled && !self.ticker.is_empty() && !self.ticker_hovered {
            // ~30fps is plenty for the tape; uncapped repaint redraws
            // the whole wall at display rate for a scrolling label.
            ctx.request_repaint_after(Duration::from_millis(33));
        } else {
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        let dark_now = theme::resolve_dark(self.settings.theme);
        if self.applied_visuals != Some((dark_now, self.settings.accent_hue)) {
            self.applied_visuals = Some((dark_now, self.settings.accent_hue));
            theme::apply(ctx, dark_now, self.settings.accent_hue);
        }
        let pal = theme::palette(dark_now, self.settings.accent_hue);
        let texts = i18n::t(self.settings.lang);
        let live = self.is_live();

        // Keyboard (2.9.2 final map, not while typing in an input):
        //   Wall   arrows select cell, Enter opens Single,
        //          T TF (Shift+T back), G grid (Shift+G back)
        //   Single Left/Right coin, Up/Down shown tier, T TF, P pause
        //   List   Up/Down row, Enter opens Single, T TF, L back
        //   1/2/3/4 HL/Crypto/xyz/watch picker, F1-F4 modes,
        //   L Wall/List, Space/M mini, Tab sidebar, hold Tab
        //   cheatsheet, Esc Esc Wall. Arrows never change TF;
        //   wall points = wheel / toolbar ▲▼ / side wheel.
        //   Letters: function-first (L/M/P/T/G alone run after a
        //   280ms window; a second letter inside it searches the
        //   pair), other letters search immediately.
        // Picker click-outside close (2.9.3): clicking anywhere
        // outside the search panel dismisses it and the click is
        // consumed so it cannot hit buttons underneath. The
        // opening click is ignored via panel_opened_at.
        if self.picker_open.is_some()
            && self.panel_opened_at.elapsed() > Duration::from_millis(250)
        {
            let outside_click = ctx.input(|i| {
                i.pointer.button_pressed(egui::PointerButton::Primary)
                    && i.pointer.interact_pos()
                        .map(|p| self.picker_rect
                            .map(|r| !r.contains(p)).unwrap_or(false))
                        .unwrap_or(false)
            });
            if outside_click {
                self.close_panels();
                self.text_input_focused = false;
                ctx.input_mut(|i| {
                    i.events.retain(|e| !matches!(e,
                        egui::Event::PointerButton {
                            button: egui::PointerButton::Primary,
                            pressed: true, ..
                        }));
                });
            }
        }
        // Esc gesture (2.9.3): short tap unwinds one layer on
        // release, Esc Esc (two short taps within 600ms) lands
        // on Wall, long press >=400ms opens Settings and the
        // release afterwards does not unwind anything.
        let sidebar_focus = self.focus_zone == Some(FocusZone::Sidebar);
        let esc_down = ctx.input(|i| i.key_down(egui::Key::Escape));
        if esc_down && self.esc_down_at.is_none() {
            self.esc_down_at = Some(Instant::now());
            self.esc_long_fired = false;
        }
        let mut short_esc = false;
        let mut esc_esc_handled = false;
        if let Some(since) = self.esc_down_at {
            let held = since.elapsed().as_millis() as u64;
            match classify_esc(held, !esc_down) {
                EscGesture::LongPress => {
                    if !self.esc_long_fired {
                        self.esc_long_fired = true;
                        self.close_panels();
                        self.focus_zone = None;
                        self.cheatsheet = false;
                        self.pending_letter = None;
                        self.last_esc_at = None;
                        self.switch_view(View::Settings);
                    }
                    if !esc_down {
                        self.esc_down_at = None;
                        self.esc_long_fired = false;
                    }
                    esc_esc_handled = true;
                }
                EscGesture::ShortTap => {
                    short_esc = true;
                    self.esc_down_at = None;
                }
                EscGesture::Pending => {
                    ctx.request_repaint_after(Duration::from_millis(50));
                    esc_esc_handled = true;
                }
            }
        }
        if short_esc {
            if self.last_esc_at.map(|at| at.elapsed() <= Duration::from_millis(600)).unwrap_or(false) {
                self.close_panels();
                self.focus_zone = None;
                self.cheatsheet = false;
                self.pending_letter = None;
                self.switch_view(View::Wall);
                self.last_esc_at = None;
                esc_esc_handled = true;
            } else {
                self.last_esc_at = Some(Instant::now());
            }
        }
        // Letter keys (2.9.2): function-first with search burst.
        if !esc_esc_handled && !sidebar_focus && self.picker_open.is_none()
            && !self.text_input_focused
        {
            let typed: Vec<char> = ctx.input(|i| {
                i.events.iter().flat_map(|e| match e {
                    egui::Event::Text(s) => s.chars()
                        .filter(|c| c.is_ascii_alphabetic())
                        .collect::<Vec<_>>(),
                    _ => Vec::new(),
                }).collect()
            });
            let shift = ctx.input(|i| i.modifiers.shift);
            let first_typed = typed.first().copied();
            let mut rest = typed.into_iter();
            // Resolve a pending function letter first.
            if let Some((first, first_shift, at)) = self.pending_letter {
                let elapsed = at.elapsed().as_millis() as u64;
                match resolve_pending_letter(first, first_typed, elapsed) {
                    PendingLetterOutcome::Search(q) => {
                        rest.next();
                        let tail: String = rest.by_ref().collect();
                        self.open_search(format!("{q}{tail}"));
                    }
                    PendingLetterOutcome::Function(c) => {
                        self.pending_letter = None;
                        self.execute_function_letter(ctx, c, first_shift);
                    }
                    PendingLetterOutcome::Wait => {
                        ctx.request_repaint_after(Duration::from_millis(30));
                    }
                }
            }
            if self.pending_letter.is_none() && self.picker_open.is_none() {
                if let Some(c) = rest.next() {
                    match classify_first_letter(c) {
                        LetterKeyOutcome::Search(q) => {
                            let tail: String = rest.by_ref().collect();
                            self.open_search(format!("{q}{tail}"));
                        }
                        LetterKeyOutcome::Pending(first) => {
                            let tail: String = rest.by_ref().collect();
                            if tail.is_empty() {
                                self.pending_letter = Some((first, shift, Instant::now()));
                                ctx.request_repaint_after(Duration::from_millis(30));
                            } else {
                                // Two letters in one frame = search.
                                self.open_search(format!("{first}{tail}"));
                            }
                        }
                    }
                }
            }
        } else if sidebar_focus || self.picker_open.is_some()
            || self.text_input_focused {
            self.pending_letter = None;
        }
        if esc_esc_handled {
            // skip the rest of keyboard handling this frame
        } else if self.picker_open.is_some() {
            // Picker keyboard: Up/Down move the highlight (clamped
            // at both ends, list scrolls to follow), Enter opens
            // the highlighted coin's K-Line, Esc closes back to the
            // page underneath, 1/2/3 switch the list's market.
            // Works while typing in the search box too; while the
            // picker is open Up/Down never jump point tiers and
            // Enter opens the coin (grid is G).
            let pressed = |k: egui::Key| ctx.input(|i| i.key_pressed(k));
            if short_esc {
                self.picker_open = None;
                self.picker_query.clear();
                self.picker_sel = 0;
            } else if pressed(egui::Key::ArrowDown) {
                let n = self.picker_filtered_coins().len();
                if n > 0 && self.picker_sel + 1 < n {
                    self.picker_sel += 1;
                    self.picker_scroll_to_sel = true;
                }
            } else if pressed(egui::Key::ArrowUp) {
                if self.picker_sel > 0 {
                    self.picker_sel -= 1;
                    self.picker_scroll_to_sel = true;
                }
            } else if pressed(egui::Key::Enter) {
                let coins = self.picker_filtered_coins();
                if let (Some(scope), Some(coin)) =
                    (self.picker_open, coins.get(self.picker_sel).cloned())
                {
                    self.pick_coin(scope, coin);
                }
            } else if !self.text_input_focused || self.picker_query.is_empty() {
                // 1/2/3 switch market; with text in the search box
                // digits type into the search instead.
                for (key, scope) in [
                    (egui::Key::Num1, Scope::Hl),
                    (egui::Key::Num2, Scope::Crypto),
                    (egui::Key::Num3, Scope::Xyz),
                ] {
                    if pressed(key) {
                        self.toggle_picker(scope);
                    }
                }
                if pressed(egui::Key::Num4) {
                    self.toggle_watch_picker();
                }
            }
        } else if !self.text_input_focused {
            let pressed = |k: egui::Key| ctx.input(|i| i.key_pressed(k));
            let shift = ctx.input(|i| i.modifiers.shift);
            // ---- RPG focus loop (2.9): Tab cycles zones
            // Sidebar -> Market -> TF -> Points/Grid -> Main ->
            // Sidebar (Shift+Tab backwards). Until Tab first
            // activates it, every legacy key is untouched. While
            // active, arrows/Enter act on the focused zone:
            //   Sidebar  Up/Down pick item, Enter activate
            //   Market   Left/Right switch market, Enter picker
            //   TF       Left/Right cycle TF, Enter -> Main
            //   Points   Up/Down tier, Left/Right grid, Enter grid/pause
            //   Main     Wall arrows move cell cursor, Enter opens
            //            Single; List Up/Down row, Enter opens;
            //            Single Left/Right coin, Up/Down shown
            // Enter adjudication (2.9.2): Wall cell / List row =
            // open Single; grid is G, TF is T, arrows select.
            // Esc unwinds one layer: panel > picker > focus > page.
            // Long-press Tab (2.9.1): hold >=400ms shows the
            // cheatsheet overlay while held (release hides it);
            // a short tap cycles the focus loop on release, so
            // short taps are not delayed waiting to decide.
            if self.current_panel() == Panel::None {
                let tab_down = ctx.input(|i| i.key_down(egui::Key::Tab));
                if tab_down && self.tab_down_at.is_none() {
                    self.tab_down_at = Some(Instant::now());
                    self.tab_shift = shift;
                }
                if let Some(since) = self.tab_down_at {
                    let held = since.elapsed().as_millis() as u64;
                    match classify_tab(held, !tab_down) {
                        TabGesture::LongPress => {
                            self.cheatsheet = tab_down;
                            if !tab_down {
                                self.tab_down_at = None;
                            }
                        }
                        TabGesture::ShortTap => {
                            // Tab directly cycles sidebar pages
                            // (2.9.6): Wall -> List -> Single ->
                            // Settings (sidebar drag order, Mini
                            // skipped); Shift+Tab backwards.
                            // One tap switches page at once —
                            // no sidebar-focus/Enter step.
                            if !self.mini {
                                let cur = match self.view {
                                    View::Wall => TabPage::Wall,
                                    View::List => TabPage::List,
                                    View::Focus => TabPage::Single,
                                    View::Settings => TabPage::Settings,
                                };
                                let dir = if self.tab_shift { -1 } else { 1 };
                                // Tab LOOP wraps (2.9.23 fix: the
                                // 2.9.17 wheel ends-stop step was
                                // reused here and killed the loop
                                // at Settings / Shift+Tab at Wall).
                                let next = tab_cycle_page(
                                    &self.settings.sidebar_order, cur, dir);
                                self.focus_zone = None;
                                self.sidebar_sel = match next {
                                    TabPage::Settings => 4,
                                    TabPage::Wall => self.settings.sidebar_order
                                        .iter().position(|i| *i == SidebarItem::Wall).unwrap_or(0),
                                    TabPage::List => self.settings.sidebar_order
                                        .iter().position(|i| *i == SidebarItem::List).unwrap_or(1),
                                    TabPage::Single => self.settings.sidebar_order
                                        .iter().position(|i| *i == SidebarItem::Single).unwrap_or(2),
                                };
                                self.switch_view(match next {
                                    TabPage::Wall => View::Wall,
                                    TabPage::List => View::List,
                                    TabPage::Single => View::Focus,
                                    TabPage::Settings => View::Settings,
                                });
                            }
                            self.tab_down_at = None;
                        }
                        TabGesture::Pending => {
                            ctx.request_repaint_after(Duration::from_millis(50));
                        }
                    }
                }
            } else {
                self.tab_down_at = None;
                self.cheatsheet = false;
            }
            let focus = self.focus_zone;
            let mut consumed = false;
            if let Some(zone) = focus {
                let (up, down, left, right, enter) = (
                    pressed(egui::Key::ArrowUp),
                    pressed(egui::Key::ArrowDown),
                    pressed(egui::Key::ArrowLeft),
                    pressed(egui::Key::ArrowRight),
                    pressed(egui::Key::Enter),
                );
                if up || down || left || right || enter {
                    consumed = true;
                    match zone {
                        FocusZone::Sidebar => {
                            if down {
                                self.sidebar_sel = (self.sidebar_sel + 1) % 5;
                            } else if up {
                                self.sidebar_sel = (self.sidebar_sel + 4) % 5;
                            } else if enter {
                                // Order follows the user's drag
                                // reorder; last index is Settings,
                                // pinned to the sidebar bottom.
                                if self.sidebar_sel >= 4 {
                                    self.switch_view(View::Settings);
                                } else {
                                    match self.settings.sidebar_order[self.sidebar_sel] {
                                        SidebarItem::Wall => self.switch_view(View::Wall),
                                        SidebarItem::List => self.switch_view(View::List),
                                        SidebarItem::Single => self.switch_view(View::Focus),
                                        SidebarItem::Mini => self.toggle_mini(ctx),
                                    }
                                }
                            }
                        }
                        FocusZone::Market => {
                            if left || right {
                                let dir = if right { 1 } else { -1 };
                                let idx = (self.scope.index() as i32 + dir).clamp(0, 2) as usize;
                                let scope = Scope::ALL[idx];
                                if scope != self.scope {
                                    self.scope = scope;
                                    self.top48_scope = scope;
                                    self.pinned_focus_coin = None;
                                    self.on_scope_or_tf_changed();
                                }
                            } else if enter {
                                let scope = self.scope;
                                self.toggle_picker(scope);
                            }
                        }
                        FocusZone::Timeframe => {
                            if left || right {
                                let tf = cycle_tf(&self.tf, if right { 1 } else { -1 });
                                self.set_tf(tf);
                            } else if enter {
                                self.focus_zone = Some(FocusZone::Main);
                            }
                        }
                        FocusZone::PointsGrid => {
                            if up || down {
                                let dir = if up { 1 } else { -1 };
                                if self.view == View::Focus {
                                    self.chart_view.visible = cycle_points(
                                        clamp_points(self.chart_view.visible),
                                        dir,
                                    );
                                    self.chart_view.offset = 0;
                                } else {
                                    let pts = cycle_points(self.settings.points, dir);
                                    self.set_points(pts);
                                }
                            } else if left || right {
                                if self.view == View::Wall {
                                    let mut mode = self.effective_grid();
                                    mode = mode.stepped(if right { 1 } else { -1 });
                                    self.settings.grid_mode = mode;
                                    self.settings.save(&self.db);
                                    self.grid_page = 0;
                                    self.page_started = Instant::now();
                                }
                            }
                        }
                        FocusZone::Main => match self.view {
                            View::Wall => {
                                let pool = self.markets.len().min(WALL_COUNT);
                                let cols = self.wall_cols.max(1);
                                let (dx, dy) = if right { (1, 0) }
                                    else if left { (-1, 0) }
                                    else if down { (0, 1) }
                                    else if up { (0, -1) }
                                    else { (0, 0) };
                                if dx != 0 || dy != 0 {
                                    self.wall_cursor =
                                        move_wall_cursor(self.wall_cursor, pool, cols, dx, dy);
                                    // Header follows the cursor (2.9.16).
                                    if self.wall_cursor < self.markets.len() {
                                        self.focus_idx = self.wall_cursor;
                                        self.pinned_focus_coin = None;
                                    }
                                } else if enter {
                                    if self.wall_cursor < self.markets.len() {
                                        self.pinned_focus_coin = None;
                                        self.focus_idx = self.wall_cursor;
                                        self.switch_view(View::Focus);
                                        self.chart_view.offset = 0; // keep user candle count (2.9.3)
                                    }
                                }
                                // Keep the cursor's page on screen.
                                let mode = self.effective_grid();
                                self.grid_page = self.wall_cursor / mode.cells().max(1);
                                self.page_started = Instant::now();
                            }
                            View::List => {
                                let scope = if self.list_watch_tab {
                                    None
                                } else {
                                    Some(self.top48_scope)
                                };
                                let (items, _) =
                                    self.list_rows(scope, &self.top48_query.clone());
                                if down && self.list_sel + 1 < items.len() {
                                    self.list_sel += 1;
                                    self.list_scroll_to_sel = true;
                                } else if up && self.list_sel > 0 {
                                    self.list_sel -= 1;
                                    self.list_scroll_to_sel = true;
                                } else if enter {
                                    if let Some(item) = items.get(self.list_sel) {
                                        let coin = item.market.coin.clone();
                                        let src = item.source;
                                        self.handle_row_action(
                                            Some(RowAction::Pick(coin, src)),
                                            src,
                                        );
                                    }
                                }
                            }
                            View::Focus => {
                                if left || right {
                                    // Full ranking (2.9.22), not Top 24.
                                    self.step_focus_full_rank(
                                        if right { 1 } else { -1 });
                                } else if up || down {
                                    self.chart_view.visible = cycle_points(
                                        clamp_points(self.chart_view.visible),
                                        if up { 1 } else { -1 },
                                    );
                                    self.chart_view.offset = 0;
                                }
                            }
                            View::Settings => {}
                        },
                    }
                }
            }
            // Sidebar focus isolation (2.9.3): only Up/Down,
            // Enter, Tab, Esc (and hold-Tab cheatsheet) act;
            // 1-4, F1-F4, Space, letters never leak through.
            debug_assert!(!sidebar_focus || sidebar_focus_allows("tab"));
            if !sidebar_focus {
                // 1/2/3/4 per view (2.9.7, user-set):
                //   Wall   switch the Wall market / watchlist
                //          pool directly, NO picker menu
                //   List   switch the List's own tabs
                //   Single open the coin picker list (as before)
                //   Settings: picker as before
                let in_list = self.view == View::List && self.picker_open.is_none();
                let in_wall = self.view == View::Wall && self.picker_open.is_none();
                for (key, scope) in [
                    (egui::Key::Num1, Scope::Hl),
                    (egui::Key::Num2, Scope::Crypto),
                    (egui::Key::Num3, Scope::Xyz),
                ] {
                    if pressed(key) {
                        if in_list {
                            self.top48_scope = scope;
                            self.list_watch_tab = false;
                            self.list_sel = 0;
                            self.top48_wanted = true;
                        } else if in_wall {
                            self.switch_wall_scope(scope);
                        } else {
                            self.toggle_picker(scope);
                        }
                    }
                }
                if pressed(egui::Key::Num4) {
                    if in_list {
                        self.list_watch_tab = true;
                        self.list_sel = 0;
                    } else if in_wall {
                        self.switch_wall_watch();
                    } else {
                        self.toggle_watch_picker();
                    }
                }
                if pressed(egui::Key::F1) {
                    self.switch_view(View::Wall);
                } else if pressed(egui::Key::F2) {
                    self.switch_view(View::List);
                } else if pressed(egui::Key::F3) {
                    self.switch_view(View::Focus);
                } else if pressed(egui::Key::F4) {
                    self.switch_view(View::Settings);
                }
            }
            if short_esc && self.focus_zone == Some(FocusZone::Sidebar) {
                self.focus_zone = Some(FocusZone::Main);
            } else if short_esc {
                match esc_action(
                    self.current_panel(),
                    self.focus_zone.is_some(),
                    self.view == View::Wall,
                ) {
                    EscAction::ClosePicker => {
                        self.picker_open = None;
                        self.picker_query.clear();
                    }
                    EscAction::BlurFocus => self.focus_zone = None,
                    EscAction::BackToWall => self.switch_view(View::Wall),
                    EscAction::None => {}
                }
            }
            if !consumed && !sidebar_focus {
                // Default arrows (2.9.2, no focus zone needed):
                // Wall select cell + Enter Single; Single coin /
                // shown tier; List row + Enter Single.
                let (up, down, left, right, enter) = (
                    pressed(egui::Key::ArrowUp),
                    pressed(egui::Key::ArrowDown),
                    pressed(egui::Key::ArrowLeft),
                    pressed(egui::Key::ArrowRight),
                    pressed(egui::Key::Enter),
                );
                match self.view {
                    View::Wall => {
                        let pool = self.markets.len().min(WALL_COUNT);
                        let (dx, dy) = if right { (1, 0) }
                            else if left { (-1, 0) }
                            else if down { (0, 1) }
                            else if up { (0, -1) }
                            else { (0, 0) };
                        if dx != 0 || dy != 0 {
                            self.wall_cursor = move_wall_cursor(
                                self.wall_cursor, pool, self.wall_cols.max(1), dx, dy);
                            // Header follows the cursor (2.9.16).
                            if self.wall_cursor < self.markets.len() {
                                self.focus_idx = self.wall_cursor;
                                self.pinned_focus_coin = None;
                            }
                            let mode = self.effective_grid();
                            self.grid_page = self.wall_cursor / mode.cells().max(1);
                            self.page_started = Instant::now();
                        } else if enter && self.wall_cursor < self.markets.len() {
                            self.pinned_focus_coin = None;
                            self.focus_idx = self.wall_cursor;
                            self.switch_view(View::Focus);
                            self.chart_view.offset = 0; // keep user candle count (2.9.3)
                        }
                    }
                    View::Focus => {
                        if left || right {
                            let n = self.markets.len().max(1);
                            let dir = if right { 1i32 } else { -1 };
                            self.focus_idx = (self.focus_idx as i32 + dir)
                                .rem_euclid(n as i32) as usize;
                            self.pinned_focus_coin = None;
                            self.chart_view.offset = 0; // keep user candle count (2.9.3)
                            self.last_switch = Instant::now();
                        } else if up || down {
                            self.chart_view.visible = cycle_points(
                                clamp_points(self.chart_view.visible),
                                if up { 1 } else { -1 },
                            );
                            self.chart_view.offset = 0;
                        }
                    }
                    View::List => {
                        let scope = if self.list_watch_tab {
                            None
                        } else {
                            Some(self.top48_scope)
                        };
                        let (items, _) = self.list_rows(scope, &self.top48_query.clone());
                        if down && self.list_sel + 1 < items.len() {
                            self.list_sel += 1;
                            self.list_scroll_to_sel = true;
                        } else if up && self.list_sel > 0 {
                            self.list_sel -= 1;
                            self.list_scroll_to_sel = true;
                        } else if enter {
                            if let Some(item) = items.get(self.list_sel) {
                                let coin = item.market.coin.clone();
                                let src = item.source;
                                self.handle_row_action(
                                    Some(RowAction::Pick(coin, src)), src);
                            }
                        }
                    }
                    View::Settings => {}
                }
            }
            // Mouse side buttons (2.9.3): Single back/forward
            // switch coin, same order as Left/Right keys.
            if !sidebar_focus && self.view == View::Focus
                && !self.markets.is_empty()
            {
                let (back, fwd) = ctx.input(|i| (
                    i.pointer.button_clicked(egui::PointerButton::Extra1),
                    i.pointer.button_clicked(egui::PointerButton::Extra2),
                ));
                if back || fwd {
                    self.step_focus_full_rank(if fwd { 1 } else { -1 });
                }
            }
            // Points +/- shortcut (2.9.21): same 10-point step
            // as one Wall wheel notch, clamped 60..=180. Wall /
            // List only (points shown there); '+' is Shift+= on
            // the main row or numpad +, '=' alone also counts.
            if !sidebar_focus && !self.mini
                && matches!(self.view, View::Wall | View::List)
            {
                let dir = if pressed(egui::Key::Plus) || pressed(egui::Key::Equals) {
                    1
                } else if pressed(egui::Key::Minus) {
                    -1
                } else { 0 };
                if dir != 0 {
                    let pts = points_key_step(self.settings.points, dir);
                    self.wheel_set_points(pts);
                }
            }
            // Hold Space to toggle mini/full (2.9.23): hold
            // 400ms, progress fills the toggle row; a tap does
            // nothing. M is the instant letter backup
            // (function-first, handled above). No ? panel (2.9.2).
            let space_down = ctx.input(|i| i.key_down(egui::Key::Space));
            if !sidebar_focus && space_down {
                if self.hold_toggle_source == 0 {
                    self.hold_toggle_at = Some(Instant::now());
                    self.hold_toggle_source = 1;
                    self.hold_toggle_fired = false;
                }
                if self.hold_toggle_source == 1 {
                    ctx.request_repaint();
                    if !self.hold_toggle_fired
                        && self.hold_toggle_progress() >= 1.0
                    {
                        self.hold_toggle_fired = true;
                        self.pending_letter = None;
                        self.toggle_mini(ctx);
                    }
                }
            } else if self.hold_toggle_source == 1 {
                self.hold_toggle_at = None;
                self.hold_toggle_source = 0;
                self.hold_toggle_fired = false;
            }
        }

        // Layout memory (2.8): persist window rect + view/scope/TF/
        // tab every 2s when changed (not in mini mode).
        if !self.mini && self.win_anim.is_none()
            && self.layout_saved_at.elapsed() >= Duration::from_secs(2) {
            self.layout_saved_at = Instant::now();
            if let Some(rect) = ctx.input(|i| i.viewport().outer_rect) {
                let view_key = match self.view {
                    View::Wall => "wall",
                    View::List => "list",
                    View::Focus => "single",
                    View::Settings => "settings",
                };
                let layout = format!(
                    "{:.0},{:.0},{:.0},{:.0},{},{},{},{}",
                    rect.min.x,
                    rect.min.y,
                    rect.width(),
                    rect.height(),
                    view_key,
                    self.scope.key(),
                    self.tf,
                    if self.list_watch_tab { 1 } else { 0 }
                );
                if layout != self.last_layout {
                    self.last_layout = layout;
                    self.db.set_setting("layout_x", &format!("{:.0}", rect.min.x));
                    self.db.set_setting("layout_y", &format!("{:.0}", rect.min.y));
                    self.db.set_setting("layout_w", &format!("{:.0}", rect.width()));
                    self.db.set_setting("layout_h", &format!("{:.0}", rect.height()));
                    self.db.set_setting("layout_view", view_key);
                    self.db.set_setting("layout_scope", self.scope.key());
                    self.db.set_setting("layout_tf", &self.tf.clone());
                    self.db.set_setting(
                        "layout_watch_tab",
                        if self.list_watch_tab { "1" } else { "0" },
                    );
                }
            }
        }

        // Persist Single candle count when the user changes it.
        // No per-frame DB read (2.9.40).
        let vis = clamp_points(self.chart_view.visible);
        if self.last_single_visible != vis {
            if self.last_single_visible != 0 {
                self.db.set_setting("single_visible", &vis.to_string());
            }
            self.last_single_visible = vis;
        }
        // 2.9.41: Dock position is recorded in the DB
        // (dock_x/dock_y, see pin_dock).
        // Recomputed by the search edits during UI build below.
        self.text_input_focused = false;
        // ---- Window animation frame (2.9.30 lag fix): while
        // the rect lerps, draw only a lightweight shell (title
        // bar + mode toggle row + clock) instead of the full
        // Wall/Dock. Redrawing 24 charts into a wgpu surface
        // that is being recreated every resize frame was the
        // visible stutter; the shell keeps the toggle coherent.
        if self.win_anim.is_some() {
            self.ui_title_bar(ctx, &pal, self.mini);
            let zh = self.settings.lang == Lang::Zh;
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(pal.bg).inner_margin(egui::Margin::same(10)))
                .show(ctx, |ui| {
                    let avail = ui.available_size();
                    let (rect, _) = ui.allocate_exact_size(avail, egui::Sense::hover());
                    let painter = ui.painter_at(rect);
                    // Bottom toggle row, same look as Dock/sidebar.
                    let row_h = 36.0;
                    let row = egui::Rect::from_min_size(
                        egui::Pos2::new(rect.left(), rect.bottom() - row_h),
                        Vec2::new(
                            if self.mini { 172.0 } else { rect.width().min(196.0) },
                            row_h,
                        ),
                    );
                    draw_mode_toggle(
                        &painter,
                        row,
                        if self.mini { "Dock" } else { "Dashboard" },
                        self.mini,
                        self.hold_toggle_progress(),
                        ctx.pixels_per_point(),
                        &pal,
                    );
                    if self.settings.show_clock {
                        painter.text(
                            egui::Pos2::new(rect.right(), rect.bottom() - 46.0),
                            egui::Align2::RIGHT_BOTTOM,
                            clock_text(self.settings.clock_tz_min),
                            egui::FontId::proportional(CLOCK_FONT_PT), pal.text);
                    }
                    let _ = zh;
                });
            ctx.request_repaint();
            self.record_frame(frame_start);
            return;
        }

        // ---- Mini mode (2.8): always-on-top small window, one
        // coin's price / 24h% / sparkline; M or button restores. ----
        if self.mini {
            self.ui_title_bar(ctx, &pal, true);
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(pal.bg)
                        // 2.9.40: slim margins hand the height
                        // back to the chart.
                        .inner_margin(egui::Margin { left: 8, right: 8, top: 8, bottom: 8 }),
                )
                .show(ctx, |ui| self.ui_mini(ui, &pal, &texts));
            self.ui_cheatsheet(ctx, &pal, &texts);
            self.record_frame(frame_start);
            self.screenshot_hook(ctx, live);
            return;
        }

        // App-style title bar (2.9.29), above the ticker.
        self.ui_title_bar(ctx, &pal, false);

        // ---- Ticker tape: full width, above sidebar + toolbar ----
        if self.settings.ticker_enabled {
            egui::TopBottomPanel::top("ticker")
                .exact_height(32.0)
                .show_separator_line(false)
                .frame(
                    egui::Frame::new()
                        .fill(pal.sidebar_bg)
                        .inner_margin(egui::Margin::same(0)),
                )
                .show(ctx, |ui| {
                    self.ui_ticker(ui, &pal, &texts);
                });
        }

        // ---- Left sidebar navigation (always expanded, fixed width;
        // collapse/rail mode removed at user request in 2.4.1) ----
        let sidebar_w = 196.0;
        let current_coin = self
            .markets
            .get(self.focus_idx)
            .or_else(|| self.markets.first())
            .map(|m| m.short_name().to_string())
            .unwrap_or_else(|| "—".to_string());
        egui::SidePanel::left("sidebar")
            .exact_width(sidebar_w)
            .resizable(false)
            // No default separator line: egui's panel separator/resize
            // handle rendered as a thick black strip in light theme on
            // Windows. The frame's own 1px themed border is the divider.
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(pal.sidebar_bg)
                    .inner_margin(egui::Margin { left: 12, right: 12, top: 12, bottom: 14 }),
            )
            .show(ctx, |ui| {
                self.sidebar_item_rects.clear();
                self.zone_rects[0] = Some(ui.max_rect());
                // Sidebar wheel cycles pages (2.9.13): hover the
                // sidebar and scroll — Wall -> List -> Single ->
                // Settings in drag order, Mini skipped, same
                // logic as Tab. Wheel down = next, up = previous.
                if !self.mini {
                    let hovered = ui.ctx().input(|i| i.pointer.hover_pos())
                        .map(|pos| ui.max_rect().contains(pos)).unwrap_or(false);
                    let raw_y = ui.ctx().input(|i| i.raw_scroll_delta.y);
                    if hovered && raw_y != 0.0 {
                        if self.toolbar_wheel.0 != 30 {
                            self.toolbar_wheel = (30, 0.0);
                        }
                        self.toolbar_wheel.1 += -raw_y;
                        let steps = (self.toolbar_wheel.1 / 40.0).trunc() as i32;
                        if steps != 0 {
                            self.toolbar_wheel.1 -= steps as f32 * 40.0;
                            let dir = if steps > 0 { 1 } else { -1 };
                            for _ in 0..steps.abs() {
                                let cur = match self.view {
                                    View::Wall => TabPage::Wall,
                                    View::List => TabPage::List,
                                    View::Focus => TabPage::Single,
                                    View::Settings => TabPage::Settings,
                                };
                                let next = tab_step_page(
                                    &self.settings.sidebar_order, cur, dir);
                                self.focus_zone = None;
                                self.switch_view(match next {
                                    TabPage::Wall => View::Wall,
                                    TabPage::List => View::List,
                                    TabPage::Single => View::Focus,
                                    TabPage::Settings => View::Settings,
                                });
                            }
                        }
                    }
                }
                // Header: app name + LIVE/STALE dot
                ui.horizontal(|ui| {
                    {
                        ui.label(
                            RichText::new("Hyperliquid").strong().color(pal.accent).size(17.0),
                        );
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                        ui.painter().circle_filled(
                            rect.center(),
                            4.5,
                            if live { pal.up } else { pal.down },
                        );
                        ui.label(
                            RichText::new(if live {
                                if self.settings.lang == Lang::Zh { "即時" } else { "LIVE" }
                            } else { texts.stale })
                                .color(if live { pal.up } else { pal.down })
                                .size(11.0)
                                .strong(),
                        );
                    }
                });
                ui.label(
                    RichText::new("T E R M I N A L").color(pal.muted).size(11.0).strong(),
                );
                ui.add_space(10.0);

                // Drag-reorderable entries: modes group,
                // then tools group; Settings is pinned below,
                // above language/theme, and never drags.
                let order = self.settings.sidebar_order.clone();
                // 2.9.13: Mini is an independent button below the
                // modes, not part of the drag-reorder group and
                // never in the Tab page cycle.
                let modes: Vec<(usize, SidebarItem)> = order.iter().copied().enumerate()
                    .filter(|(_, i)| *i != SidebarItem::Mini).collect();
                let mut drag_move: Option<(usize, usize)> = None;
                let mut drag_end = false;
                for (pos, (idx, item)) in modes.iter().enumerate() {
                    let (idx, item) = (*idx, item);
                    if pos > 0 {
                        ui.add_space(4.0);
                    }
                    let (icon, label, sub, active): (&str, &str, Option<String>, bool) = match item {
                        SidebarItem::Wall => ("▦", texts.wall, None, self.view == View::Wall),
                        SidebarItem::List => ("☰", texts.list_mode, None, self.view == View::List),
                        SidebarItem::Single => ("📈", texts.single_chart, Some(current_coin.clone()), self.view == View::Focus),
                        SidebarItem::Mini => ("▣", texts.mini_mode, None, false),
                    };
                    let (c, r, dragged, stopped, pointer) =
                        nav_item(ui, icon, label, sub.as_deref(), active, &pal, false);
                    self.sidebar_item_rects.push(r);
                    if dragged {
                        self.sidebar_drag = Some(idx);
                        if let Some(pos) = pointer {
                            // Target = item whose centre the
                            // pointer has passed (previous frame
                            // rects; settings rect excluded).
                            let rects = &self.sidebar_item_rects;
                            let mut target = idx;
                            for (j, rr) in rects.iter().take(3).enumerate() {
                                if pos.y > rr.center().y {
                                    target = modes[j].0;
                                }
                            }
                            if target != idx {
                                drag_move = Some((idx, target));
                            }
                        }
                    }
                    if stopped {
                        drag_end = true;
                    }
                    if c && self.sidebar_drag.is_none() {
                        match item {
                            SidebarItem::Wall => self.switch_view(View::Wall),
                            SidebarItem::List => self.switch_view(View::List),
                            SidebarItem::Single => self.switch_view(View::Focus),
                            SidebarItem::Mini => self.toggle_mini(ctx),
                        }
                    }
                }
                if let Some((from, to)) = drag_move {
                    move_sidebar_item(&mut self.settings.sidebar_order, from, to);
                    self.sidebar_drag = Some(to);
                    if self.sidebar_sel == from {
                        self.sidebar_sel = to;
                    }
                }
                if drag_end {
                    self.sidebar_drag = None;
                    self.settings.save(&self.db);
                }


                // Bottom: language + theme quick toggles, version
                // Settings pinned to the bottom (2.9.1): the last
                // function button, above language/theme, fixed.
                let bottom_h = 288.0; // +version/update button (2.9.19)
                ui.add_space((ui.available_height() - bottom_h).max(8.0));
                ui.separator();
                ui.add_space(6.0);
                // DB predictive-prefetch progress (2.9.4): lives
                // in the sidebar bottom-left, real done/total —
                // queued work means the bar is below 100%, and
                // when idle it settles to a quiet "DB ready".
                {
                    let pending = self.history_queue.len()
                        + self.candle_queue.len();
                    let zh = self.settings.lang == Lang::Zh;
                    if pending > 0 || self.prefetch_total > self.prefetch_done {
                        let frac = prefetch_frac(
                            self.prefetch_done, self.prefetch_total, pending);
                        ui.label(RichText::new(format!(
                            "{} {:.0}% · {} {}",
                            if zh { "DB 預載" } else { "DB prefetch" },
                            frac * 100.0, pending,
                            if zh { "排隊" } else { "queued" },
                        )).color(pal.muted).size(11.0));
                        ui.add(egui::ProgressBar::new(frac)
                            .desired_width(ui.available_width())
                            .desired_height(6.0));
                    } else if self.prefetch_total > 0 {
                        ui.label(RichText::new(
                            if zh { "DB 就緒" } else { "DB ready" },
                        ).color(pal.muted).size(11.0));
                        ui.add(egui::ProgressBar::new(1.0)
                            .desired_width(ui.available_width())
                            .desired_height(6.0));
                    } else {
                        ui.label(RichText::new(
                            if zh { "DB 預載…" } else { "DB prefetch…" },
                        ).color(pal.muted).size(11.0));
                        ui.add(egui::ProgressBar::new(0.0)
                            .desired_width(ui.available_width())
                            .desired_height(6.0));
                    }
                    ui.add_space(4.0);
                }
                let (c, r, _, _, _) = nav_item(
                    ui, "⚙", texts.settings, None,
                    self.view == View::Settings, &pal, false,
                );
                self.sidebar_item_rects.push(r);
                if c {
                    self.switch_view(View::Settings);
                }
                let bottom_h = 210.0; // +version/update button (2.9.19)
                ui.add_space((ui.available_height() - bottom_h).max(8.0));
                ui.separator();
                    // Button widths derived from available width with slim
                    // padding: fixed widths + default padding overflowed
                    // the 190px sidebar, the frame grew past the panel
                    // clip rect and left a black strip beside the sidebar.
                    ui.style_mut().spacing.button_padding.x = 2.0;
                    let avail_w = ui.available_width();
                    // Mini toggle (2.9.17): bottom-left above the
                    // language row, same rounded full-width menu
                    // style as language/theme; Space syncs state.
                    {
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(avail_w, 36.0), egui::Sense::click());
                        self.sidebar_item_rects.push(rect);
                        self.sidebar_toggle_rect = Some(rect);
                        let painter = ui.painter_at(rect);
                        // 2.9.40: same quiet toggle language as
                        // the Dock bottom row (no solid slab).
                        draw_mode_toggle(
                            &painter,
                            rect,
                            if self.mini { "Dock" } else { "Dashboard" },
                            self.mini,
                            self.hold_toggle_progress(),
                            ctx.pixels_per_point(),
                            &pal,
                        );
                        let resp = resp.on_hover_text(if self.settings.lang == Lang::Zh { "長按去 Dock" } else { "Hold to Dock" });
                        // Mouse hold-to-toggle (2.9.23): press
                        // and hold the row 400ms; a click alone
                        // does nothing.
                        if resp.is_pointer_button_down_on() {
                            if self.hold_toggle_source == 0 {
                                self.hold_toggle_at = Some(Instant::now());
                                self.hold_toggle_source = 2;
                                self.hold_toggle_fired = false;
                            }
                            if self.hold_toggle_source == 2 {
                                ctx.request_repaint();
                                if !self.hold_toggle_fired
                                    && self.hold_toggle_progress() >= 1.0
                                {
                                    self.hold_toggle_fired = true;
                                    self.toggle_mini(ctx);
                                }
                            }
                        } else if self.hold_toggle_source == 2 {
                            self.hold_toggle_at = None;
                            self.hold_toggle_source = 0;
                            self.hold_toggle_fired = false;
                        }
                    }
                    ui.add_space(8.0);
                    let lang_w = (avail_w - 8.0) / 2.0;
                    ui.horizontal(|ui| {
                        for (lang, label) in [(Lang::Zh, "中文"), (Lang::En, "EN")] {
                            if ui
                                .add(
                                    egui::Button::new(label)
                                        .selected(self.settings.lang == lang)
                                        .min_size(Vec2::new(lang_w, 28.0)),
                                )
                                .clicked()
                                && self.settings.lang != lang
                            {
                                self.settings.lang = lang;
                                if let Some(d) = self.settings_draft.as_mut() {
                                    d.lang = lang; // preview only (2.9.27)
                                } else {
                                    self.settings.save(&self.db);
                                }
                            }
                        }
                    });
                    // Theme: sun / moon / monitor icon + small label
                    // (painter-drawn icons, no font glyph dependency).
                    // Theme buttons stretch across the full sidebar
                    // width (2.9.9), aligned with the language row
                    // above: three equal buttons + two 8px gaps.
                    let theme_w = (avail_w - 16.0) / 3.0;
                    ui.horizontal(|ui| {
                        for (mode, label) in [
                            (ThemeMode::Light, texts.light),
                            (ThemeMode::Dark, texts.dark),
                            (ThemeMode::System, texts.system),
                        ] {
                            if theme_icon_button(
                                ui,
                                mode,
                                label,
                                self.settings.theme == mode,
                                &pal,
                                theme_w,
                            ) && self.settings.theme != mode
                            {
                                self.settings.theme = mode;
                                if let Some(d) = self.settings_draft.as_mut() {
                                    d.theme = mode; // preview only (2.9.27)
                                } else {
                                    self.settings.save(&self.db);
                                }
                                theme::apply(ctx, theme::resolve_dark(self.settings.theme), self.settings.accent_hue);
                            }
                        }
                    });
                // Version button (2.9.19): press to check for an
                // update, press again to download, press to
                // restart into it — Tailscale-style.
                {
                    let zh = self.settings.lang == Lang::Zh;
                    let cur = env!("CARGO_PKG_VERSION");
                    enum Act { None, Check, Download, Restart }
                    // 2.9.38: short face labels that fit the
                    // 172px sidebar (148px of text); full wording
                    // in the tooltip. The old long labels were
                    // clipped at the button edge ("Restart to
                    // update to v2.9." with the rest cut off).
                    let (vstate, act, hot) = match &self.update_state {
                        UpdateState::Idle =>
                            (VersionButtonState::Idle, Act::Check, false),
                        UpdateState::Checking =>
                            (VersionButtonState::Checking, Act::None, false),
                        UpdateState::UpToDate =>
                            (VersionButtonState::UpToDate, Act::Check, false),
                        UpdateState::Available(rel) =>
                            (VersionButtonState::Available(&rel.version),
                             Act::Download, true),
                        UpdateState::Downloading(rel, done, total) => {
                            let pct = if *total > 0 {
                                *done as f64 / *total as f64 * 100.0
                            } else { 0.0 };
                            (VersionButtonState::Downloading(&rel.version, pct),
                             Act::None, true)
                        }
                        UpdateState::ReadyToRestart(v, _) =>
                            (VersionButtonState::ReadyToRestart(v),
                             Act::Restart, true),
                        UpdateState::ZipDownloaded(_) =>
                            (VersionButtonState::ZipDownloaded, Act::Check, false),
                        UpdateState::Failed(_) =>
                            (VersionButtonState::Failed, Act::Check, false),
                    };
                    let label = update::version_button_label(zh, cur, vstate);
                    let tooltip = update::version_button_tooltip(zh, cur, vstate);
                    // 2.9.30: custom row (30px, 12px side
                    // padding, 12.5pt) -- the old 22px button
                    // with 2px padding glued the text to the
                    // edges and the sidebar bottom.
                    ui.add_space(8.0);
                    // 2.9.38 fit: measure the real glyph width
                    // against the text area (button minus 12px
                    // padding each side), shrink 12.5 -> 10pt
                    // until it fits, and wrap to two lines
                    // (still inside the 30px row) as the last
                    // resort. No state truncates at the edge.
                    let text_color = if hot { pal.accent } else { pal.muted };
                    let max_text_w = (avail_w - 24.0).max(40.0);
                    let measure = |ui: &egui::Ui, t: &str, size: f32| {
                        ui.fonts(|f| {
                            f.layout_no_wrap(
                                t.to_string(),
                                egui::FontId::proportional(size),
                                text_color,
                            )
                            .size()
                            .x
                        })
                    };
                    let mut font_size = 12.5f32;
                    while font_size > 10.0
                        && measure(ui, &label, font_size) > max_text_w
                    {
                        font_size -= 0.5;
                    }
                    let lines: Vec<String> =
                        if measure(ui, &label, font_size) <= max_text_w {
                            vec![label.clone()]
                        } else {
                            // Split at the space nearest the middle.
                            let mid = label.len() / 2;
                            let split = label
                                .char_indices()
                                .filter(|(_, c)| *c == ' ')
                                .min_by_key(|(i, _)| i.abs_diff(mid))
                                .map(|(i, _)| i);
                            match split {
                                Some(i) => vec![
                                    label[..i].to_string(),
                                    label[i + 1..].to_string(),
                                ],
                                None => vec![label.clone()],
                            }
                        };
                    while font_size > 8.5
                        && lines.iter().any(|l| measure(ui, l, font_size) > max_text_w)
                    {
                        font_size -= 0.5;
                    }
                    let (vrect, resp) = ui.allocate_exact_size(
                        Vec2::new(avail_w, 30.0), egui::Sense::click());
                    self.version_rect = Some(vrect);
                    let vp = ui.painter_at(vrect);
                    if resp.hovered() || resp.is_pointer_button_down_on() {
                        vp.rect_filled(vrect, 8.0, pal.hover_bg);
                    }
                    vp.rect_stroke(vrect, 8.0,
                        egui::Stroke::new(1.0_f32, pal.border),
                        egui::StrokeKind::Inside);
                    // Checking: accent light dot laps the border
                    // (2.9.34), one lap per random 2.0-3.7s, with
                    // a short fading trail behind it. 2.9.38:
                    // the dot rides the ROUNDED border (radius
                    // 8 arcs, constant arc-length speed) instead
                    // of the sharp square perimeter, so it
                    // glides around corners without cutting
                    // across or snapping direction; the trail
                    // is spaced in arc length (5px) so it stays
                    // even through the corners too.
                    if matches!(self.update_state, UpdateState::Checking) {
                        if let Some(start) = self.check_anim_start {
                            ui.ctx().request_repaint();
                            // Baseline curve (2.9.40): the lap
                            // eases out like the mode transition;
                            // lap duration stays random 2.0-3.7s.
                            let frac = ease_out_cubic(
                                (start.elapsed().as_secs_f32()
                                    / self.check_anim_dur.max(0.1))
                                .fract(),
                            );
                            let (bw, bh) = (vrect.width(), vrect.height());
                            let per = rounded_rect_perimeter(bw, bh, 8.0);
                            let head = frac * per;
                            for k in 0..18 {
                                let (px, py) = rounded_rect_border_point(
                                    bw, bh, 8.0, head - k as f32 * 5.0,
                                );
                                let pos = egui::Pos2::new(
                                    vrect.left() + px,
                                    vrect.top() + py,
                                );
                                let a = pal.accent;
                                let fade = 1.0 - k as f32 / 18.0;
                                let alpha = (255.0 * fade * fade) as u8;
                                vp.circle_filled(
                                    pos,
                                    if k == 0 { 3.2 } else { 2.2 },
                                    egui::Color32::from_rgba_unmultiplied(
                                        a.r(), a.g(), a.b(), alpha,
                                    ),
                                );
                            }
                        }
                    }
                    if lines.len() == 1 {
                        vp.text(
                            egui::Pos2::new(vrect.left() + 12.0, vrect.center().y),
                            egui::Align2::LEFT_CENTER,
                            &lines[0],
                            egui::FontId::proportional(font_size),
                            text_color);
                    } else {
                        for (i, line) in lines.iter().enumerate() {
                            vp.text(
                                egui::Pos2::new(
                                    vrect.left() + 12.0,
                                    vrect.center().y
                                        + (i as f32 - (lines.len() - 1) as f32 / 2.0)
                                            * (font_size + 2.5),
                                ),
                                egui::Align2::LEFT_CENTER,
                                line,
                                egui::FontId::proportional(font_size),
                                text_color);
                        }
                    }
                    // Full wording on hover (2.9.38); the failure
                    // detail rides along instead of replacing it.
                    let resp = if let UpdateState::Failed(e) = &self.update_state {
                        resp.on_hover_text(format!("{tooltip}\n{e}"))
                    } else {
                        resp.on_hover_text(tooltip)
                    };
                    if resp.clicked() {
                        match act {
                            Act::Check => self.start_update_check(),
                            Act::Download => {
                                if let UpdateState::Available(rel) =
                                    std::mem::replace(&mut self.update_state,
                                                      UpdateState::Idle) {
                                    self.start_update_download(rel);
                                }
                            }
                            Act::Restart => {
                                if let UpdateState::ReadyToRestart(_, path) =
                                    &self.update_state {
                                    match update::install_and_restart(path) {
                                        Ok(()) => std::process::exit(0),
                                        Err(e) => {
                                            self.update_state =
                                                UpdateState::Failed(e);
                                        }
                                    }
                                }
                            }
                            Act::None => {}
                        }
                    }
                }
            });

        // ---- Exchange-style header (2.6): all market info back on
        // top — coin selector, price, 24h stats, TF, points/grid.
        // Hidden on Settings (ticker tape stays above it). ----
        if self.view != View::Settings {
            egui::TopBottomPanel::top("header")
                .show_separator_line(false)
                .frame(
                    egui::Frame::new()
                        .fill(pal.sidebar_bg)
                        .inner_margin(egui::Margin { left: 10, right: 10, top: 6, bottom: 10 }),
                )
                .show(ctx, |ui| {
                    self.ui_header(ui, &pal, &texts, live);
                });
        }

        // ---- Bottom shortcut hints (2.9.2) + status bar ----
        // One small line with the current mode's keys (settings
        // can hide it), above frame time / transient messages.
        let hint_h = if self.settings.show_shortcut_hints { 22.0 } else { 0.0 };
        egui::TopBottomPanel::bottom("statusbar")
            .exact_height(46.0 + hint_h)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(pal.sidebar_bg)
                    .inner_margin(egui::Margin { left: 12, right: 12, top: 8, bottom: 12 }),
            )
            .show(ctx, |ui| {
                if self.settings.show_shortcut_hints {
                    let zh = self.settings.lang == Lang::Zh;
                    let hint = if self.focus_zone == Some(FocusZone::Sidebar) {
                        if zh { "側欄 ↑↓ · Enter · Tab／Esc 返" }
                        else { "Sidebar Up/Down · Enter · Tab/Esc back" }
                    } else if self.picker_open.is_some() {
                        if zh { "↑↓ 揀幣 · Enter · Esc 閂" }
                        else { "Up/Down · Enter · Esc close" }
                    } else {
                        match self.view {
                            View::Wall => if zh {
                                "方向揀格 · Enter · T TF · G 格數 · +/− 折點 · Tab 切頁"
                            } else {
                                "Arrows · Enter · T TF · G grid · +/- points · Tab page"
                            },
                            View::Focus => if zh {
                                "←→ 換幣 · 滾輪縮放 · T TF · Tab 切頁"
                            } else {
                                "Left/Right coin · wheel zoom · T TF · Tab page"
                            },
                            View::List => if zh {
                                "↑↓ 揀行 · Enter · +/− 折點 · Tab 切頁 · L 多圖牆"
                            } else {
                                "Up/Down · Enter · +/- points · Tab page · L Wall"
                            },
                            View::Settings => if zh {
                                "Tab 切頁 · F1-F4 模式 · Esc Esc 多圖牆"
                            } else {
                                "Tab page · F1-F4 modes · Esc Esc Wall"
                            },
                        }
                    };
                    let hint = match self.pending_letter {
                        Some((c, _, _)) => format!(
                            "{hint}    ·    {} … {}",
                            c.to_ascii_uppercase(),
                            if zh { "再打一字搜尋" } else { "one more letter searches" }
                        ),
                        None => hint.to_string(),
                    };
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(&hint).color(pal.muted).size(11.0),
                            )
                            .truncate(),
                        )
                        .on_hover_text(&hint);
                    });
                }
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(168.0, 16.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{} {:.1}/{:.0} ms \u{00b7} {}",
                                    texts.frame,
                                    self.frame_ms_ema,
                                    self.frame_ms_peak,
                                    if RENDERER_GLOW.load(std::sync::atomic::Ordering::Relaxed) {
                                        "glow"
                                    } else {
                                        "wgpu"
                                    }
                                ))
                                .color(pal.muted)
                                .size(11.0),
                            );
                        },
                    );
                    if !live {
                        let age = self
                            .last_meta_ok
                            .map(|t| t.elapsed().as_secs())
                            .unwrap_or(0);
                        let retry = self
                            .next_retry_at
                            .map(|t| {
                                t.saturating_duration_since(Instant::now()).as_secs()
                            })
                            .unwrap_or(0);
                        ui.label(
                            RichText::new(format!(
                                "● {} {}s · ×{} · {}s",
                                texts.stale,
                                age,
                                self.meta_fail_count,
                                retry
                            ))
                            .color(pal.down)
                            .size(11.0)
                            .strong(),
                        );
                    }
                    if let Some(t) = self.saved_at {
                        if t.elapsed() < Duration::from_secs(3) {
                            ui.label(
                                RichText::new(format!("✓ {}", texts.saved))
                                    .color(pal.up)
                                    .size(11.0),
                            );
                        }
                    }
                    if !self.status_msg.is_empty() {
                        // Single line, ellipsised: a long message must
                        // never wrap and overlap the frame-time label
                        // or spill over the content above. Width is
                        // capped so it never runs under the clock.
                        let reserve = if self.settings.show_clock { CLOCK_FONT_PT * 7.5 + 16.0 } else { 0.0 };
                        let cap = (ui.available_width() - reserve).max(40.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(cap, 16.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&self.status_msg)
                                            .color(pal.muted)
                                            .size(11.0),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(&self.status_msg);
                            },
                        );
                    }
                    // Bottom-right clock (2.9.26), Max mode: right
                    // end of the status row.
                    if self.settings.show_clock {
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                ui.label(
                                    RichText::new(clock_text(self.settings.clock_tz_min))
                                        .color(pal.text)
                                        .size(CLOCK_FONT_PT)
                                        .strong(),
                                );
                            },
                        );
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(pal.bg)
                    .inner_margin(egui::Margin::same(10)),
            )
            .show(ctx, |ui| {
                self.zone_rects[4] = Some(ui.max_rect());
                match self.view {
                    View::Wall => self.ui_wall(ui, &pal, &texts),
                    View::Focus => self.ui_focus(ui, &pal, &texts, live),
                    View::List => self.ui_list(ui, &pal, &texts),
                    View::Settings => self.ui_settings(ui, ctx, &texts),
                }
            });
        self.draw_focus_frame(ctx, &pal, &texts);
        self.ui_header_menu(ctx, &pal, &texts);
        // Coin picker dropdown (1/2/3 or header market buttons)
        if self.picker_open.is_some() {
            self.ui_picker(ctx, &pal, &texts);
        }
        self.ui_cheatsheet(ctx, &pal, &texts);
        self.ui_resize_handles(ctx);
        self.record_frame(frame_start);

        self.screenshot_hook(ctx, live);
    }
}

impl App {
    /// Side (tilt) wheel over a header zone: hover highlights the
    /// zone, horizontal scroll (Shift+wheel fallback) returns
    /// notch steps (+ = tilt right / next). Only the hovered zone
    /// reacts; vertical wheel behaviour is untouched.
    fn zone_side_wheel(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
        zone: u8,
        pal: &theme::Palette,
    ) -> i32 {
        // Remember the zone rect for the RPG focus frame:
        // 1 Market, 2 TF, 3/4 Points/Grid (union of both).
        // Zone 6 (auto-scroll P button, 2.9.18) is wheel-only and
        // must not overwrite the points/grid focus rect.
        if zone != 6 {
            let zi = match zone {
                1 | 5 | 11..=14 => 1,
                2 => 2,
                21..=25 => 4,
                _ => 3,
            };
            self.zone_rects[zi] = Some(match self.zone_rects[zi] {
                Some(prev) if zone == 4 => prev.union(rect),
                _ => rect,
            });
        }
        let hovered = ui
            .ctx()
            .input(|i| i.pointer.hover_pos())
            .map(|pos| rect.contains(pos))
            .unwrap_or(false);
        if !hovered {
            return 0;
        }
        // Subtle hint only while hovering this zone (2.8.1): a
        // thin translucent inset outline, not a heavy frame
        // sitting over the toolbar content.
        let c = pal.muted;
        // Pixel-snapped grey frame exactly on the zone rect: this is
        // the current side-wheel control zone, edges aligned
        // with the buttons, no offset or blur (2.9.3).
        let ppp = ui.ctx().pixels_per_point().max(0.5);
        let snap = |v: f32| (v * ppp).round() / ppp;
        let frame = Rect::from_min_max(
            Pos2::new(snap(rect.left()), snap(rect.top())),
            Pos2::new(snap(rect.right()), snap(rect.bottom())),
        );
        // Frame outer edge == button rect outer edge (2.9.11):
        // no shrink, so corners coincide with the button's own
        // radius-8 border instead of a second offset ring.
        ui.painter().rect_stroke(
            frame,
            8.0,
            egui::Stroke::new(
                1.5_f32,
                egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 190),
            ),
            egui::StrokeKind::Inside,
        );
        let (raw_x, raw_y, shift) = ui.ctx().input(|i| {
            (
                i.raw_scroll_delta.x,
                i.raw_scroll_delta.y,
                i.modifiers.shift,
            )
        });
        // Hover + wheel controls the zone (2.9.4): side (tilt)
        // wheel, Shift+wheel, and now plain vertical wheel all
        // drive the hovered zone. Direction is unified:
        // tilt right / wheel down = next (+1 step), tilt left /
        // wheel up = previous (-1), same as T/G forward.
        let dx = if raw_x != 0.0 {
            raw_x
        } else if shift {
            raw_y
        } else {
            0.0
        };
        // Convert to signed "next" pixels: tilt right is
        // negative raw x; wheel down is negative raw y in egui.
        let next_px = if dx != 0.0 {
            -dx
        } else if zone == 3 && self.view != View::Focus {
            raw_y // points zone: raw sign kept; reversed x10 applied below, same as Wall wheel (2.9.7)
        } else {
            -raw_y
        };
        if next_px == 0.0 {
            return 0;
        }
        if self.toolbar_wheel.0 != zone {
            self.toolbar_wheel = (zone, 0.0);
        }
        self.toolbar_wheel.1 += next_px;
        let mut steps = (self.toolbar_wheel.1 / 40.0).trunc() as i32;
        if steps != 0 {
            self.toolbar_wheel.1 -= steps as f32 * 40.0;
        }
        // Points zone syncs with the Wall wheel (2.9.7): reversed
        // direction, 10 points per notch. Single (Focus) shown
        // candles keep the old ±1 direction/step untouched.
        if zone == 3 && self.view != View::Focus {
            steps = -steps * 10;
        }
        steps
    }

    /// Apply side-wheel steps for a header zone:
    /// 1 market, 2 TF, 3 points/shown, 4 grid, 5 coin,
    /// 6 auto-scroll (P) on/off.
    fn apply_zone_steps(&mut self, zone: u8, steps: i32) {
        if steps == 0 {
            return;
        }
        match zone {
            1 => {
                let idx = (self.scope.index() as i32 + steps).clamp(0, 2) as usize;
                let scope = Scope::ALL[idx];
                if scope != self.scope {
                    self.scope = scope;
                    self.top48_scope = scope;
                    self.pinned_focus_coin = None;
                    if self.picker_open.is_some() {
                        self.picker_open = Some(scope);
                        self.picker_sel = 0;
                        self.picker_query.clear();
                    }
                    self.on_scope_or_tf_changed();
                }
            }
            2 => {
                let dir = if steps > 0 { 1 } else { -1 };
                for _ in 0..steps.abs() {
                    let tf = cycle_tf(&self.tf, dir);
                    self.set_tf(tf);
                }
            }
            3 => {
                if self.view == View::Focus {
                    self.chart_view.visible =
                        clamp_points((self.chart_view.visible as i32 + steps).max(0) as usize);
                    self.chart_view.offset = 0;
                } else {
                    let pts =
                        clamp_points((self.settings.points as i32 + steps).max(0) as usize);
                    self.set_points(pts);
                }
            }
            4 => {
                let mut mode = self.effective_grid();
                mode = mode.stepped(steps);
                self.settings.grid_mode = mode;
                self.settings.save(&self.db);
                self.grid_page = 0;
                self.page_started = Instant::now();
            }
            5 => {
                // Coin button wheel (2.9.22): loop through the
                // FULL ranking of the 1/2/3 filter; Wall cells
                // stay Top 24, beyond-24 focus is pinned.
                self.step_focus_full_rank(steps);
            }
            6 => {
                // P button wheel (2.9.18): up = on, down = off.
                if let Some(on) = auto_scroll_wheel_on(steps) {
                    if self.settings.wall_auto_scroll_on(self.effective_grid()) != on {
                        self.settings.wall_auto_scroll = Some(on);
                        self.settings.save(&self.db);
                        self.page_started = Instant::now();
                    }
                }
            }
            _ => {}
        }
    }

    /// Exchange-style top header (2.6): row 1 = coin selector
    /// (click opens the market's Top-48 picker), big price, 24h %,
    /// 24h high/low, 24h volume, window %, LIVE/STALE, updated;
    /// row 2 = market picker buttons (1 HL / 2 Crypto / 3 xyz —
    /// click opens that market's list, same as the digit keys),
    /// TF group with ‹ ›, points ▲▼ (Wall) or shown-candle count
    /// (K-Line), grid mode (Wall) / pause-resume (K-Line).

    /// Toggle a header dropdown list (2.9.24): click opens a
    /// list to pick from instead of cycling away with no way
    /// back; clicking the same button again closes it.
    fn toggle_header_menu(&mut self, kind: u8, anchor: Rect) {
        if self.header_menu == Some(kind) {
            self.header_menu = None;
        } else {
            self.header_menu = Some(kind);
            self.header_menu_anchor = Some(anchor);
            self.panel_opened_at = Instant::now();
        }
    }

    /// Header dropdown list (2.9.24): options under the button,
    /// current one marked; click picks + closes, click outside
    /// or Esc closes. Hover wheel on the button is unchanged.
    fn ui_header_menu(&mut self, ctx: &egui::Context, pal: &theme::Palette, texts: &i18n::T) {
        let Some(kind) = self.header_menu else { return };
        let Some(anchor) = self.header_menu_anchor else { return };
        let zh = self.settings.lang == Lang::Zh;
        // (label, selected, action id)
        let mut options: Vec<(String, bool, i32)> = Vec::new();
        match kind {
            1 => {
                let cur = self.market_state();
                for i in 0..3 {
                    options.push((format!("{} {}", Scope::ALL[i].hotkey_digit(), Scope::ALL[i].label()), cur == i, i as i32));
                }
                // Market is three tiers only (2.9.34):
                // HL / Crypto / xyz; watchlist stays on key 4.
            }
            2 => {
                for (i, tf) in TIMEFRAMES.iter().enumerate() {
                    options.push((tf.to_string(), *tf == self.tf, i as i32));
                }
            }
            3 => {
                let cur = if self.view == View::Focus { clamp_points(self.chart_view.visible) } else { self.settings.points };
                for v in [60usize, 90, 120, 180] {
                    options.push((v.to_string(), cur == v, v as i32));
                }
                if ![60usize, 90, 120, 180].contains(&cur) {
                    options.push((format!("{} ({})", cur, if zh { "自定" } else { "custom" }), true, cur as i32));
                }
            }
            4 => {
                for (i, g) in [GridMode::Wall24, GridMode::Single1, GridMode::Grid2x2, GridMode::Grid2x4].iter().enumerate() {
                    options.push((format!("{} {}", if zh { "格數" } else { "Grid" }, g.label()), self.effective_grid() == *g, i as i32));
                }
            }
            25 => {
                let modes: Vec<SortMode> = SortMode::ALL.iter().copied()
                    .filter(|m| *m != SortMode::Custom || self.list_watch_tab).collect();
                for (i, m) in modes.iter().enumerate() {
                    let arrow = if m.is_ascending() { " \u{25b2}" } else if *m == SortMode::Custom { "" } else { " \u{25bc}" };
                    let base = match m {
                        SortMode::Volume | SortMode::VolumeAsc => texts.volume24.to_string(),
                        SortMode::ChangeDesc | SortMode::ChangeAsc => "24h%".to_string(),
                        SortMode::Price | SortMode::PriceAsc => texts.price.to_string(),
                        SortMode::Name | SortMode::NameDesc => texts.coin.to_string(),
                        SortMode::Funding | SortMode::FundingAsc => texts.funding.to_string(),
                        SortMode::Custom => texts.sort_custom.to_string(),
                    };
                    options.push((format!("{base}{arrow}"), self.settings.sort_mode == *m, i as i32));
                }
            }
            _ => { self.header_menu = None; return; }
        }
        let width = anchor.width().max(150.0);
        let mut picked: Option<i32> = None;
        let area = egui::Area::new(egui::Id::new("header_menu"))
            .fixed_pos(egui::pos2(anchor.left(), anchor.bottom() + 4.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(pal.cell_bg)
                    .stroke(egui::Stroke::new(1.0_f32, pal.border))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ui.style_mut().spacing.button_padding.x = 10.0;
                        ui.set_width(width - 12.0);
                        for (label, selected, id) in &options {
                            let text = if *selected { format!("\u{2713} {label}") } else { format!("   {label}") };
                            let resp = ui.add(
                                egui::Button::new(RichText::new(text).size(13.5)
                                    .color(if *selected { pal.accent } else { pal.text }))
                                    .min_size(Vec2::new(width - 12.0, 32.0)),
                            );
                            if resp.clicked() {
                                picked = Some(*id);
                            }
                        }
                    });
            });
        if let Some(id) = picked {
            self.header_menu = None;
            match kind {
                1 => self.set_market_state(id as usize),
                2 => { let tf = TIMEFRAMES[id as usize]; self.set_tf(tf); }
                3 => {
                    if self.view == View::Focus {
                        self.chart_view.visible = clamp_points(id as usize);
                        self.chart_view.offset = 0;
                    } else {
                        self.set_points(id as usize);
                    }
                }
                4 => {
                    self.settings.grid_mode = [GridMode::Wall24, GridMode::Single1, GridMode::Grid2x2, GridMode::Grid2x4][id as usize];
                    self.settings.save(&self.db);
                    self.grid_page = 0;
                    self.page_started = Instant::now();
                }
                25 => {
                    let modes: Vec<SortMode> = SortMode::ALL.iter().copied()
                        .filter(|m| *m != SortMode::Custom || self.list_watch_tab).collect();
                    if let Some(m) = modes.get(id as usize) {
                        self.set_sort_mode(*m);
                    }
                }
                _ => {}
            }
            return;
        }
        // Click outside closes (opening click ignored briefly).
        if self.panel_opened_at.elapsed() > Duration::from_millis(250) {
            let outside = ctx.input(|i| {
                i.pointer.button_pressed(egui::PointerButton::Primary)
                    && i.pointer.interact_pos()
                        .map(|pos| !area.response.rect.contains(pos) && !anchor.contains(pos))
                        .unwrap_or(false)
            });
            if outside {
                self.header_menu = None;
            }
        }
    }

    fn ui_header(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, texts: &i18n::T, live: bool) {
        let current = self
            .markets
            .get(self.focus_idx)
            .or_else(|| self.markets.first())
            .cloned();
        // Narrow window: header collapses to 3 boxes filling the
        // width — [coin/market picker] [‹ TF ›] [points/grid or
        // shown/pause] — no overlap, no clipped text. Breakpoint
        // aligns with the auto-grid downgrade (capacity <= 8).
        if ui.available_width() * ui.ctx().pixels_per_point() < 980.0 {
            let box_w = (ui.available_width() - 28.0) / 3.0;
            ui.horizontal(|ui| {
                // Box 1: coin / market selector + price/24h%
                let label = match &current {
                    Some(m) => format!(
                        "#{} {} · {} ▼\n{} 24h {}",
                        self.focus_rank_label(),
                        m.coin,
                        self.scope.label(),
                        fmt_price(m.price),
                        fmt_pct(m.change_24h_pct())
                    ),
                    None => format!("— · {} ▼", self.scope.label()),
                };
                let resp = ui
                    .add(
                        egui::Button::new(RichText::new(label).strong().size(13.0))
                            .min_size(Vec2::new(box_w, 38.0)),
                    )
                    .on_hover_text(if self.settings.lang == Lang::Zh {
                        "撳開選幣列表／滾輪全排名循環轉幣"
                    } else {
                        "Click: coin list / wheel: loop full ranking"
                    });
                let steps = self.zone_side_wheel(ui, resp.rect, 5, pal);
                self.apply_zone_steps(5, steps);
                if resp.clicked() {
                    let scope = self.scope;
                    self.toggle_picker(scope);
                }
                // Box 2: TF selector ‹ current ›
                let box2 = egui::Frame::new()
                    .fill(pal.hover_bg)
                    .stroke(egui::Stroke::new(1.0_f32, pal.muted))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_min_size(Vec2::new(box_w - 6.0, 38.0));
                        ui.horizontal_centered(|ui| {
                        let btn_w = ((box_w - 70.0) / 2.0).max(30.0);
                        if ui
                            .add(egui::Button::new("‹").min_size(Vec2::new(btn_w, 38.0)))
                            .clicked()
                        {
                            let tf = cycle_tf(&self.tf, -1);
                            self.set_tf(tf);
                        }
                        let tf_resp = ui.add(
                            egui::Button::new(RichText::new(&self.tf).strong().size(16.0).color(pal.accent))
                                .min_size(Vec2::new(62.0, 38.0)),
                        );
                        if self.header_menu == Some(2) { self.header_menu_anchor = Some(tf_resp.rect); }
                        if tf_resp.clicked() {
                            self.toggle_header_menu(2, tf_resp.rect);
                        }
                        if ui
                            .add(egui::Button::new("›").min_size(Vec2::new(btn_w, 38.0)))
                            .clicked()
                        {
                            let tf = cycle_tf(&self.tf, 1);
                            self.set_tf(tf);
                        }
                        });
                    });
                let steps = self.zone_side_wheel(ui, box2.response.rect, 2, pal);
                self.apply_zone_steps(2, steps);
                // Box 3: points + grid (Wall) / shown + pause (K-Line)
                let box3 = egui::Frame::new()
                    .fill(pal.hover_bg)
                    .stroke(egui::Stroke::new(1.0_f32, pal.muted))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_min_size(Vec2::new(box_w - 6.0, 38.0));
                        ui.horizontal_centered(|ui| {
                        if self.view == View::Focus {
                            let shown = clamp_points(self.chart_view.visible);
                            if ui
                                .add(egui::Button::new("−").min_size(Vec2::new(34.0, 38.0)))
                                .clicked()
                            {
                                self.chart_view.visible =
                                    clamp_points(shown.saturating_sub(1));
                                self.chart_view.offset = 0;
                            }
                            ui.label(
                                RichText::new(format!("{shown}"))
                                    .strong()
                                    .size(15.0)
                                    .color(pal.text),
                            );
                            if ui
                                .add(egui::Button::new("+").min_size(Vec2::new(34.0, 38.0)))
                                .clicked()
                            {
                                self.chart_view.visible = clamp_points(shown + 1);
                                self.chart_view.offset = 0;
                            }
                        } else {
                            if ui
                                .add(egui::Button::new("▲").min_size(Vec2::new(34.0, 38.0)))
                                .clicked()
                            {
                                let pts = cycle_points(self.settings.points, 1);
                                self.set_points(pts);
                            }
                            let pts_resp = ui.add(
                                egui::Button::new(RichText::new(format!("{}", self.settings.points)).strong().size(15.0).color(pal.text))
                                    .min_size(Vec2::new(48.0, 38.0)),
                            );
                            if self.header_menu == Some(3) { self.header_menu_anchor = Some(pts_resp.rect); }
                            if pts_resp.clicked() {
                                self.toggle_header_menu(3, pts_resp.rect);
                            }
                            if ui
                                .add(egui::Button::new("▼").min_size(Vec2::new(34.0, 38.0)))
                                .clicked()
                            {
                                let pts = cycle_points(self.settings.points, -1);
                                self.set_points(pts);
                            }
                            if self.view == View::Wall {
                                let g_resp = quiet_button(ui, self.effective_grid().label(),
                                        self.effective_grid() != GridMode::Wall24,
                                        Vec2::new(58.0, 38.0), pal)
                                    .on_hover_text(format!("{} {} (G)", texts.grid_mode, self.effective_grid().cells()));
                                if self.header_menu == Some(4) { self.header_menu_anchor = Some(g_resp.rect); }
                                if g_resp.clicked() {
                                    self.toggle_header_menu(4, g_resp.rect);
                                }
                            }
                            let on = self.settings.wall_auto_scroll_on(self.effective_grid());
                            let resp = quiet_button(ui, if on { "⏸" } else { "▶" }, on,
                                    Vec2::new(40.0, 38.0), pal)
                                .on_hover_text(if self.settings.lang == Lang::Zh {
                                    "自動滾動 (P)／滾輪上開下關" } else { "Auto scroll (P) / wheel up on, down off" });
                            // P button wheel (2.9.18): hover + wheel
                            // switches auto-scroll on/off.
                            let steps = self.zone_side_wheel(ui, resp.rect, 6, pal);
                            if steps != 0 {
                                self.apply_zone_steps(6, steps);
                            } else if resp.clicked() {
                                self.settings.wall_auto_scroll = Some(!on);
                                self.settings.save(&self.db);
                                self.page_started = Instant::now();
                            }
                        }
                        });
                    });
                let steps = self.zone_side_wheel(ui, box3.response.rect, 3, pal);
                self.apply_zone_steps(3, steps);
            });
            return;
        }
        // ---- Row 1: coin + price + 24h stats ----
        ui.horizontal(|ui| {
            let coin_label = match &current {
                Some(m) => format!(
                    "#{} {} · {} ▼",
                    self.focus_rank_label(),
                    m.coin,
                    self.scope.label()
                ),
                None => format!("— · {} ▼", self.scope.label()),
            };
            let resp = ui
                .add(
                    egui::Button::new(RichText::new(coin_label).strong().size(15.0))
                        .min_size(Vec2::new(170.0, 32.0)),
                )
                .on_hover_text(if self.settings.lang == Lang::Zh {
                    "撳開選幣列表／滾輪全排名循環轉幣"
                } else {
                    "Click: coin list / wheel: loop full ranking"
                });
            // Coin button wheel (2.9.16): hover + wheel turns
            // to the next/prev coin by rank, header refreshes.
            let steps = self.zone_side_wheel(ui, resp.rect, 5, pal);
            self.apply_zone_steps(5, steps);
            if resp.clicked() {
                let scope = self.scope;
                self.toggle_picker(scope);
            }
            if let Some(m) = &current {
                self.request_daily(&m.coin.clone());
                // Watchlist star for the header coin (Single mode).
                let starred = self.settings.watchlist.iter().any(|c| c == &m.coin);
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(if starred { "★" } else { "☆" })
                                .size(17.0)
                                .color(if starred { pal.accent } else { pal.muted }),
                        )
                        .min_size(Vec2::new(34.0, 32.0)),
                    )
                    .on_hover_text(if starred {
                        texts.remove_watch
                    } else {
                        texts.add_watch
                    })
                    .clicked()
                {
                    let coin = m.coin.clone();
                    self.toggle_watch(&coin);
                }
                // Fixed-width slots: price digits / % sign never
                // push the stats sideways (2.9 loop audit).
                ui.allocate_ui_with_layout(
                    Vec2::new(128.0, 32.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.label(
                            RichText::new(fmt_price(m.price))
                                .size(21.0)
                                .strong()
                                .color(pal.text),
                        );
                    },
                );
                let ch24 = m.change_24h_pct();
                ui.allocate_ui_with_layout(
                    Vec2::new(104.0, 32.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.label(
                            RichText::new(format!("24h {}", fmt_pct(ch24)))
                                .size(14.0)
                                .strong()
                                .color(if ch24 >= 0.0 { pal.up } else { pal.down }),
                        );
                    },
                );
                ui.separator();
                let (dh, dl) = self.daily_hl.get(&m.coin).copied().unwrap_or((0.0, 0.0));
                // Fixed-width stat columns (2.9.42 tidy): label
                // and value share one left edge per column and
                // columns never shift as digits change; hairline
                // separators divide the sections.
                let stat = |ui: &mut egui::Ui, width: f32, label: &str, value: String| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(width, 32.0),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(RichText::new(label).color(pal.muted).size(11.0));
                            ui.label(RichText::new(value).color(pal.text).size(13.0));
                        },
                    );
                };
                // Secondary stats drop out as the header narrows
                // (2.8.1) instead of squeezing into each other.
                let header_w = ui.available_width();
                if header_w > 560.0 {
                stat(
                    ui,
                    148.0,
                    texts.high_low24,
                    if dh > 0.0 {
                        format!("{} / {}", fmt_price(dh), fmt_price(dl))
                    } else {
                        "—".into()
                    },
                );
                ui.separator();
                }
                stat(ui, 84.0, texts.volume24, fmt_usd(m.day_volume));
                // Window %: whole drawn window (count×TF), following
                // wall points on Wall, shown candles on K-Line.
                let series: Vec<Candle> = self
                    .focus_candles
                    .get(&m.coin)
                    .filter(|c| !c.is_empty())
                    .or_else(|| self.candles.get(&m.coin))
                    .cloned()
                    .unwrap_or_default();
                let (count, win_pct) = if self.view == View::Focus {
                    let (a, b) = chart::visible_range(series.len(), &self.chart_view);
                    (b - a, if b > a { window_change_pct(&series[a..b]) } else { None })
                } else {
                    let n = series.len().min(self.settings.points);
                    (
                        n,
                        if n > 0 {
                            window_change_pct(&series[series.len() - n..])
                        } else {
                            None
                        },
                    )
                };
                ui.separator();
                stat(
                    ui,
                    92.0,
                    &format!("{} {}×{}", texts.window, count, self.tf),
                    match win_pct {
                        Some(p) => fmt_pct(p),
                        None => "—".into(),
                    },
                );
                let fund_secs = secs_to_next_funding(now_ms());
                if header_w > 430.0 {
                ui.separator();
                stat(
                    ui,
                    124.0,
                    texts.funding,
                    format!(
                        "{:.4}% · {:02}:{:02}",
                        m.funding * 100.0,
                        fund_secs / 60,
                        fund_secs % 60
                    ),
                );
                }
                if header_w > 700.0 {
                ui.separator();
                stat(
                    ui,
                    148.0,
                    texts.open_interest,
                    format!(
                        "{} ({})",
                        fmt_usd(m.open_interest * m.price),
                        fmt_usd(m.open_interest)
                    ),
                );
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.last_meta_ok.is_some() {
                    let now = chrono::Local::now().format("%H:%M:%S");
                    let countdown = self
                        .last_meta_at
                        .map(|t| {
                            self.settings
                                .refresh_secs
                                .saturating_sub(t.elapsed().as_secs())
                        })
                        .unwrap_or(0);
                    ui.label(
                        RichText::new(format!(
                            "{} {} · {} {}s",
                            texts.updated, now, texts.next_refresh, countdown
                        ))
                        .color(pal.muted)
                        .size(12.0),
                    );
                }
                ui.label(
                    RichText::new(if live {
                        if self.settings.lang == Lang::Zh { "● 即時" } else { "● LIVE" }
                    } else { texts.stale })
                        .color(if live { pal.up } else { pal.down })
                        .strong()
                        .size(12.0),
                );
                if self.meta_in_flight {
                    ui.spinner();
                }
            });
        });
        ui.add_space(4.0);
        // ---- Row 2: universal one-button-per-function header
        // (2.9.8). Each function shows ONE button whose face is
        // the current value; click rotates to the next, hover +
        // wheel (plain/side/Shift) rotates either way. The hover
        // frame is drawn on the button's own rect, so frame and
        // wheel zone always align exactly. Same format on Wall,
        // List and Single; 1/2/3/4, T and G keys unchanged. ----
        ui.horizontal(|ui| {
            let zh = self.settings.lang == Lang::Zh;
            // Market: one button, face = current market.
            let mstate = self.market_state();
            let mlabel = match mstate {
                3 => format!("{} 4 {}", if zh { "市場" } else { "Market" }, texts.watchlist),
                i => format!(
                    "{} {} {}",
                    if zh { "市場" } else { "Market" },
                    Scope::ALL[i].hotkey_digit(),
                    Scope::ALL[i].label()
                ),
            };
            let resp = ui
                .add(
                    egui::Button::new(RichText::new(mlabel).strong().size(13.5))
                        .min_size(Vec2::new(128.0, 28.0)),
                )
                .on_hover_text(if zh {
                    "撳開列表揀市場／滾輪轉市場（1/2/3/4）"
                } else {
                    "Click: pick market / wheel: market (1/2/3/4)"
                });
            if self.header_menu == Some(1) { self.header_menu_anchor = Some(resp.rect); }
            let steps = self.zone_side_wheel(ui, resp.rect, 11, pal);
            if steps != 0 {
                self.cycle_market_state(steps);
            } else if resp.clicked() {
                self.toggle_header_menu(1, resp.rect);
            }
            ui.separator();
            // TF: one button, face = current timeframe.
            let resp = ui
                .add(
                    egui::Button::new(
                        RichText::new(format!("TF {}", self.tf)).strong().size(13.5),
                    )
                    .min_size(Vec2::new(92.0, 28.0)),
                )
                .on_hover_text(if zh {
                    "撳開列表揀 TF／滾輪轉 TF（T）"
                } else {
                    "Click: pick timeframe / wheel: timeframe (T)"
                });
            if self.header_menu == Some(2) { self.header_menu_anchor = Some(resp.rect); }
            let steps = self.zone_side_wheel(ui, resp.rect, 2, pal);
            if steps != 0 {
                self.apply_zone_steps(2, steps);
            } else if resp.clicked() {
                self.toggle_header_menu(2, resp.rect);
            }
            ui.separator();
            if self.view == View::Focus {
                // Shown candles: one button, face = count.
                let shown = clamp_points(self.chart_view.visible);
                let resp = ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!("{} {}", texts.candle, shown))
                                .strong()
                                .size(13.5),
                        )
                        .min_size(Vec2::new(104.0, 28.0)),
                    )
                    .on_hover_text(if zh {
                        "撳開列表揀蠟燭數／滾輪 ±1 支"
                    } else {
                        "Click: pick candles / wheel: +-1 candle"
                    });
                if self.header_menu == Some(3) { self.header_menu_anchor = Some(resp.rect); }
                let steps = self.zone_side_wheel(ui, resp.rect, 3, pal);
                if steps != 0 {
                    self.apply_zone_steps(3, steps);
                } else if resp.clicked() {
                    self.toggle_header_menu(3, resp.rect);
                }
            } else {
                // Points: one button, face = current points.
                // Wheel keeps Wall direction (up -10 / down +10).
                let resp = ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!(
                                "{} {}",
                                if zh { "折點" } else { "Points" },
                                self.settings.points
                            ))
                            .strong()
                            .size(13.5),
                        )
                        .min_size(Vec2::new(104.0, 28.0)),
                    )
                    .on_hover_text(if zh {
                        "撳開列表揀折點／滾輪上−10下+10"
                    } else {
                        "Click: pick points / wheel up-10 down+10"
                    });
                if self.header_menu == Some(3) { self.header_menu_anchor = Some(resp.rect); }
                let steps = self.zone_side_wheel(ui, resp.rect, 3, pal);
                if steps != 0 {
                    self.apply_zone_steps(3, steps);
                } else if resp.clicked() {
                    self.toggle_header_menu(3, resp.rect);
                }
                if self.view == View::Wall {
                    ui.separator();
                    // Grid: one button, face = current grid.
                    let glabel = if self.effective_grid() != self.settings.grid_mode {
                        format!(
                            "{} {} ·{}",
                            if zh { "格數" } else { "Grid" },
                            self.effective_grid().label(),
                            texts.auto
                        )
                    } else {
                        format!(
                            "{} {}",
                            if zh { "格數" } else { "Grid" },
                            self.effective_grid().label()
                        )
                    };
                    let resp = ui
                        .add(
                            egui::Button::new(RichText::new(glabel).strong().size(13.5))
                                .min_size(Vec2::new(104.0, 28.0)),
                        )
                        .on_hover_text(format!("{} {} (G)", texts.grid_mode, self.effective_grid().cells()));
                    if self.header_menu == Some(4) { self.header_menu_anchor = Some(resp.rect); }
                    let steps = self.zone_side_wheel(ui, resp.rect, 4, pal);
                    if steps != 0 {
                        self.apply_zone_steps(4, steps);
                    } else if resp.clicked() {
                        self.toggle_header_menu(4, resp.rect);
                    }
                    // Auto-scroll toggle (2.9.13): default on for
                    // grid 1/4/8, off for 24; manual choice saved.
                    let on = self.settings.wall_auto_scroll_on(self.effective_grid());
                    let label = format!("{} {}", if on { "⏸" } else { "▶" },
                        if zh { "自動滾動" } else { "Auto scroll" });
                    let resp = ui.add(egui::Button::new(RichText::new(label).strong().size(13.5))
                            .selected(on).min_size(Vec2::new(104.0, 28.0)))
                        .on_hover_text(if zh { "隨時間自動滾動分頁 (P)／滾輪上開下關" } else { "Auto-scroll pages over time (P) / wheel up on, down off" });
                    // P button wheel (2.9.18): hover + wheel
                    // switches auto-scroll on/off.
                    let steps = self.zone_side_wheel(ui, resp.rect, 6, pal);
                    if steps != 0 {
                        self.apply_zone_steps(6, steps);
                    } else if resp.clicked() {
                        self.settings.wall_auto_scroll = Some(!on);
                        self.settings.save(&self.db);
                        self.page_started = Instant::now();
                    }
                }
            }
        });
    }

    fn screenshot_hook(&mut self, ctx: &egui::Context, live: bool) {
            // Optional screenshot hook for preview generation (HLTERMINAL_SCREENSHOT=path.ppm)
            if let Some(path) = self.screenshot_path.clone() {
                let wall_ready = self.markets.len() >= WALL_COUNT
                    && self.markets.iter().take(WALL_COUNT).all(|m| self.candles.contains_key(&m.coin));
                let focus_ready = self.view != View::Focus
                    || self.markets.get(self.focus_idx)
                        .map(|m| self.focus_candles.get(&m.coin).map(|c| c.len()).unwrap_or(0) >= 100)
                        .unwrap_or(false);
                let ticker_ready = if self.view == View::List || self.picker_open.is_some() {
                    self.top48_lists.iter().all(|l| l.len() >= 48)
                } else {
                    !self.settings.ticker_enabled || self.ticker.len() > 24
                };
                // Dock preview: wall/ticker readiness never
                // completes in mini mode (only the showing coin
                // is fetched), so gate on live + frames instead.
                let ready = if self.mini {
                    live && !self.markets.is_empty() && self.frames > 90
                } else {
                    live && wall_ready && focus_ready && ticker_ready && self.frames > 30
                };
                if ready && !self.screenshot_sent {
                    self.screenshot_sent = true;
                    ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::UserData::default()));
                }
                let shot = ctx.input(|i| {
                    i.events.iter().find_map(|e| match e {
                        egui::Event::Screenshot { image, .. } => Some(image.clone()),
                        _ => None,
                    })
                });
                if let Some(image) = shot {
                    let mut ppm = format!("P6\n{} {}\n255\n", image.width(), image.height()).into_bytes();
                    for px in &image.pixels {
                        ppm.extend_from_slice(&[px.r(), px.g(), px.b()]);
                    }
                    let _ = std::fs::write(&path, ppm);
                    eprintln!("HyperliquidTerminal frame_ms_ema={:.2} frames={}", self.frame_ms_ema, self.frames);
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
    }

    /// Primary-monitor work area in egui points (2.9.14).
    /// egui only reports the CURRENT monitor's size, with no
    /// origin and no primary flag, so on Windows this asks Win32
    /// directly: SPI_GETWORKAREA returns the primary monitor's
    /// work area (taskbar excluded) in virtual-screen physical
    /// pixels, where the primary monitor's origin is always
    /// (0,0) even with secondaries to its left/above. Physical
    /// pixels are divided by pixels_per_point to get the points
    /// ViewportCommand::OuterPosition expects (exact when the
    /// window is on a monitor with the same scale as primary;
    /// a different-scale secondary can be off by the scale
    /// ratio until the window lands on primary). Non-Windows
    /// fallback: egui monitor_size at origin (0,0).
    fn primary_work_area(ctx: &egui::Context) -> (f32, f32, f32, f32) {
        #[cfg(windows)]
        {
            #[repr(C)]
            struct WinRect { left: i32, top: i32, right: i32, bottom: i32 }
            #[link(name = "user32")]
            extern "system" {
                fn SystemParametersInfoW(action: u32, param: u32,
                    pv: *mut core::ffi::c_void, win_ini: u32) -> i32;
            }
            const SPI_GETWORKAREA: u32 = 0x0030;
            let mut r = WinRect { left: 0, top: 0, right: 0, bottom: 0 };
            let ok = unsafe {
                SystemParametersInfoW(SPI_GETWORKAREA, 0,
                    &mut r as *mut WinRect as *mut core::ffi::c_void, 0)
            };
            if ok != 0 && r.right > r.left && r.bottom > r.top {
                let ppp = ctx.pixels_per_point().max(0.5);
                return (r.left as f32 / ppp, r.top as f32 / ppp,
                        r.right as f32 / ppp, r.bottom as f32 / ppp);
            }
        }
        let size = ctx.input(|i| i.viewport().monitor_size)
            .unwrap_or(Vec2::new(1920.0, 1080.0));
        (0.0, 0.0, size.x, size.y)
    }

    /// Work area of the monitor the window is CURRENTLY on
    /// (2.9.23): mini/max stay on the screen they were pressed
    /// on (monitor 1, 2 or 3), replacing the fixed-primary rule.
    /// Windows: MonitorFromPoint(window centre) + GetMonitorInfo
    /// rcWork, physical px divided by pixels_per_point (exact on
    /// the current monitor; mixed-DPI neighbours can be off by
    /// the scale ratio). Fallback: primary work area.
    fn current_work_area(ctx: &egui::Context) -> (f32, f32, f32, f32) {
        #[cfg(windows)]
        {
            #[repr(C)]
            struct WinRect { left: i32, top: i32, right: i32, bottom: i32 }
            #[repr(C)]
            struct WinPoint { x: i32, y: i32 }
            #[repr(C)]
            struct MonitorInfo {
                cb_size: u32,
                rc_monitor: WinRect,
                rc_work: WinRect,
                dw_flags: u32,
            }
            #[link(name = "user32")]
            extern "system" {
                fn MonitorFromPoint(pt: WinPoint, flags: u32) -> *mut core::ffi::c_void;
                fn GetMonitorInfoW(mon: *mut core::ffi::c_void, info: *mut MonitorInfo) -> i32;
            }
            if let Some(outer) = ctx.input(|i| i.viewport().outer_rect) {
                let ppp = ctx.pixels_per_point().max(0.5);
                let centre = outer.center();
                let pt = WinPoint {
                    x: (centre.x * ppp) as i32,
                    y: (centre.y * ppp) as i32,
                };
                const MONITOR_DEFAULTTONEAREST: u32 = 2;
                let mon = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
                if !mon.is_null() {
                    let mut info = MonitorInfo {
                        cb_size: core::mem::size_of::<MonitorInfo>() as u32,
                        rc_monitor: WinRect { left: 0, top: 0, right: 0, bottom: 0 },
                        rc_work: WinRect { left: 0, top: 0, right: 0, bottom: 0 },
                        dw_flags: 0,
                    };
                    let ok = unsafe { GetMonitorInfoW(mon, &mut info) };
                    let r = &info.rc_work;
                    if ok != 0 && r.right > r.left && r.bottom > r.top {
                        return (
                            r.left as f32 / ppp,
                            r.top as f32 / ppp,
                            r.right as f32 / ppp,
                            r.bottom as f32 / ppp,
                        );
                    }
                }
            }
        }
        Self::primary_work_area(ctx)
    }

    /// Work area of the RIGHTMOST monitor (2.9.30): Dock
    /// always sits at its top-right and Dashboard maximizes
    /// there, whichever screen the toggle was pressed on.
    /// Windows: EnumDisplayMonitors + GetMonitorInfo rcWork
    /// for every monitor, pick the largest right edge
    /// (model::rightmost_work_area). Fallback: current.
    fn rightmost_work_area(ctx: &egui::Context) -> (f32, f32, f32, f32) {
        #[cfg(windows)]
        {
            #[repr(C)]
            struct WinRect { left: i32, top: i32, right: i32, bottom: i32 }
            #[repr(C)]
            struct MonitorInfo {
                cb_size: u32,
                rc_monitor: WinRect,
                rc_work: WinRect,
                dw_flags: u32,
            }
            struct Collect { areas: Vec<(f32, f32, f32, f32)>, ppp: f32 }
            unsafe extern "system" fn enum_cb(
                mon: *mut core::ffi::c_void,
                _hdc: *mut core::ffi::c_void,
                _rect: *mut WinRect,
                data: isize,
            ) -> i32 {
                #[link(name = "user32")]
                extern "system" {
                    fn GetMonitorInfoW(mon: *mut core::ffi::c_void, info: *mut MonitorInfo) -> i32;
                }
                let collect = &mut *(data as *mut Collect);
                let mut info = MonitorInfo {
                    cb_size: core::mem::size_of::<MonitorInfo>() as u32,
                    rc_monitor: WinRect { left: 0, top: 0, right: 0, bottom: 0 },
                    rc_work: WinRect { left: 0, top: 0, right: 0, bottom: 0 },
                    dw_flags: 0,
                };
                if GetMonitorInfoW(mon, &mut info) != 0 {
                    let r = &info.rc_work;
                    if r.right > r.left && r.bottom > r.top {
                        collect.areas.push((
                            r.left as f32 / collect.ppp,
                            r.top as f32 / collect.ppp,
                            r.right as f32 / collect.ppp,
                            r.bottom as f32 / collect.ppp,
                        ));
                    }
                }
                1
            }
            #[link(name = "user32")]
            extern "system" {
                fn EnumDisplayMonitors(
                    hdc: *mut core::ffi::c_void,
                    clip: *const WinRect,
                    cb: unsafe extern "system" fn(
                        *mut core::ffi::c_void,
                        *mut core::ffi::c_void,
                        *mut WinRect,
                        isize,
                    ) -> i32,
                    data: isize,
                ) -> i32;
            }
            let mut collect = Collect {
                areas: Vec::new(),
                ppp: ctx.pixels_per_point().max(0.5),
            };
            let ok = unsafe {
                EnumDisplayMonitors(
                    core::ptr::null_mut(),
                    core::ptr::null(),
                    enum_cb,
                    &mut collect as *mut Collect as isize,
                )
            };
            if ok != 0 {
                if let Some(area) = rightmost_work_area(&collect.areas) {
                    return area;
                }
            }
        }
        Self::current_work_area(ctx)
    }

    /// Rightmost monitor work area in PHYSICAL pixels plus that
    /// monitor's own scale factor (2.9.34): exact Dock landing
    /// on mixed-DPI setups needs the target monitor's DPI
    /// (GetDpiForMonitor, shcore), not the current window's.
    /// Fallback: current work area scaled back to physical.
    fn rightmost_monitor_phys(ctx: &egui::Context) -> ((f32, f32, f32, f32), f32) {
        let cur_ppp = ctx.pixels_per_point().max(0.5);
        #[cfg(windows)]
        {
            #[repr(C)]
            struct WinRect { left: i32, top: i32, right: i32, bottom: i32 }
            #[repr(C)]
            struct MonitorInfo {
                cb_size: u32,
                rc_monitor: WinRect,
                rc_work: WinRect,
                dw_flags: u32,
            }
            struct Collect { areas: Vec<((f32, f32, f32, f32), f32)> }
            unsafe extern "system" fn enum_cb(
                mon: *mut core::ffi::c_void,
                _hdc: *mut core::ffi::c_void,
                _rect: *mut WinRect,
                data: isize,
            ) -> i32 {
                #[link(name = "user32")]
                extern "system" {
                    fn GetMonitorInfoW(mon: *mut core::ffi::c_void, info: *mut MonitorInfo) -> i32;
                }
                #[link(name = "shcore")]
                extern "system" {
                    fn GetDpiForMonitor(
                        mon: *mut core::ffi::c_void,
                        dpi_type: i32,
                        dpi_x: *mut u32,
                        dpi_y: *mut u32,
                    ) -> i32;
                }
                let collect = &mut *(data as *mut Collect);
                let mut info = MonitorInfo {
                    cb_size: core::mem::size_of::<MonitorInfo>() as u32,
                    rc_monitor: WinRect { left: 0, top: 0, right: 0, bottom: 0 },
                    rc_work: WinRect { left: 0, top: 0, right: 0, bottom: 0 },
                    dw_flags: 0,
                };
                if GetMonitorInfoW(mon, &mut info) != 0 {
                    let r = &info.rc_work;
                    if r.right > r.left && r.bottom > r.top {
                        // MDT_EFFECTIVE_DPI = 0; 96 dpi = 100%.
                        let (mut dx, mut dy) = (0u32, 0u32);
                        let ppp = if GetDpiForMonitor(mon, 0, &mut dx, &mut dy) == 0 && dx > 0 {
                            (dx as f32 / 96.0).max(0.5)
                        } else {
                            1.0
                        };
                        collect.areas.push((
                            (r.left as f32, r.top as f32, r.right as f32, r.bottom as f32),
                            ppp,
                        ));
                    }
                }
                1
            }
            #[link(name = "user32")]
            extern "system" {
                fn EnumDisplayMonitors(
                    hdc: *mut core::ffi::c_void,
                    clip: *const WinRect,
                    cb: unsafe extern "system" fn(
                        *mut core::ffi::c_void,
                        *mut core::ffi::c_void,
                        *mut WinRect,
                        isize,
                    ) -> i32,
                    data: isize,
                ) -> i32;
            }
            let mut collect = Collect { areas: Vec::new() };
            let ok = unsafe {
                EnumDisplayMonitors(
                    core::ptr::null_mut(),
                    core::ptr::null(),
                    enum_cb,
                    &mut collect as *mut Collect as isize,
                )
            };
            if ok != 0 {
                let rects: Vec<(f32, f32, f32, f32)> =
                    collect.areas.iter().map(|a| a.0).collect();
                if let Some(area) = rightmost_work_area(&rects) {
                    let ppp = collect
                        .areas
                        .iter()
                        .find(|a| a.0 == area)
                        .map(|a| a.1)
                        .unwrap_or(cur_ppp);
                    return (area, ppp);
                }
            }
        }
        let work = Self::current_work_area(ctx);
        (
            (work.0 * cur_ppp, work.1 * cur_ppp, work.2 * cur_ppp, work.3 * cur_ppp),
            cur_ppp,
        )
    }

    /// Maximize on the rightmost monitor (2.9.30): move the
    /// window inside that work area first, then maximize a
    /// beat later (step_pending_maximize) so Windows picks
    /// the rightmost screen. Restore is immediate.
    fn request_maximize_rightmost(&mut self, ctx: &egui::Context, maximized: bool) {
        if maximized {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
            return;
        }
        let work = Self::rightmost_work_area(ctx);
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(work.0, work.1)));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(
            (work.2 - work.0).max(MIN_WINDOW_W),
            (work.3 - work.1).max(MIN_WINDOW_H),
        )));
        self.pending_maximize = Some(Instant::now());
        ctx.request_repaint();
    }

    fn step_pending_maximize(&mut self, ctx: &egui::Context) {
        if let Some(at) = self.pending_maximize {
            if self.win_anim.is_some() {
                return;
            }
            if at.elapsed() >= Duration::from_millis(80) {
                self.pending_maximize = None;
                ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
            } else {
                ctx.request_repaint();
            }
        }
    }

    /// Dock position (2.9.41): freely draggable, position
    /// recorded in the DB and restored on entry; no snap
    /// back. Only a never-moved Dock (no recorded position)
    /// defaults to the top-right of the rightmost monitor,
    /// with the exact physical-pixel landing (2.9.34).
    fn pin_dock(&mut self, ctx: &egui::Context) {
        if !self.mini || self.win_anim.is_some() {
            return;
        }
        // Keep the inner size exact.
        let inner = ctx.screen_rect().size();
        if (inner.x - DOCK_W).abs() > 1.0 || (inner.y - DOCK_H).abs() > 1.0 {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(DOCK_W, DOCK_H)));
        }
        if ctx.input(|i| i.pointer.primary_down()) {
            return; // dragging: leave it alone
        }
        let Some(outer) = ctx.input(|i| i.viewport().outer_rect) else { return };
        if self.dock_pos.is_some() {
            // Recorded position: persist wherever the user
            // leaves it (throttled, only when changed).
            self.record_dock_pos(outer.min.x, outer.min.y, false);
            return;
        }
        // No recorded position: default corner landing.
        let (work_phys, target_ppp) = Self::rightmost_monitor_phys(ctx);
        let cur_ppp = ctx.pixels_per_point().max(0.5);
        let (tx, ty) = dock_top_right_pos_exact(
            work_phys,
            outer.width(),
            target_ppp,
            cur_ppp,
        );
        if (outer.min.x - tx).abs() <= 0.75 && (outer.min.y - ty).abs() <= 0.75 {
            self.dock_landed = true;
        } else if self.dock_landed {
            // Was sitting at the corner, now elsewhere: the
            // user dragged it — record, don't snap back.
            self.record_dock_pos(outer.min.x, outer.min.y, true);
        } else {
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(tx, ty)));
        }
    }

    /// Persist the Dock outer position (dock_x/dock_y),
    /// at most once a second and only when it moved.
    fn record_dock_pos(&mut self, x: f32, y: f32, force: bool) {
        // dock_pos holds the last SAVED position, so a
        // throttled change stays pending until it writes.
        let changed = self
            .dock_pos
            .map(|(px, py)| (px - x).abs() > 1.0 || (py - y).abs() > 1.0)
            .unwrap_or(true);
        if !changed
            || (!force && self.dock_pos_saved_at.elapsed() < Duration::from_secs(1))
        {
            return;
        }
        self.dock_pos = Some((x, y));
        self.dock_pos_saved_at = Instant::now();
        self.db.set_setting("dock_x", &format!("{:.0}", x));
        self.db.set_setting("dock_y", &format!("{:.0}", y));
    }

    /// Hold-to-toggle progress 0..1 (2.9.23): Space held or
    /// mouse held on the toggle row for 400ms fires the switch;
    /// the row fills with this fraction while holding.
    /// Record CPU frame time (update() only; GPU present
    /// not included). Peak decays slowly so loading spikes
    /// stay visible in the status line.
    fn record_frame(&mut self, start: Instant) {
        let ms = start.elapsed().as_secs_f32() * 1000.0;
        self.frame_ms_ema = if self.frame_ms_ema == 0.0 {
            ms
        } else {
            self.frame_ms_ema * 0.9 + ms * 0.1
        };
        self.frame_ms_peak = (self.frame_ms_peak * 0.995).max(ms);
    }

    fn hold_toggle_progress(&self) -> f32 {
        match self.hold_toggle_at {
            Some(at) if !self.hold_toggle_fired => {
                (at.elapsed().as_secs_f32() / 0.4).clamp(0.0, 1.0)
            }
            _ => 0.0,
        }
    }

    /// Advance the mini/max shrink-grow animation (2.9.23):
    /// each frame send the interpolated outer position + inner
    /// size; on landing, mini gets always-on-top, max gets the
    /// size floor back and maximizes on the CURRENT monitor
    /// (the animation already moved it inside that work area).
    fn step_win_anim(&mut self, ctx: &egui::Context) {
        let Some(anim) = &mut self.win_anim else { return };
        let t = anim.started.elapsed().as_secs_f32() / ANIM_BASE_SECS;
        let (x, y, w, h) = lerp_rect(anim.from, anim.to, t);
        // Whole points only, and skip unchanged rects: each
        // InnerSize recreates the wgpu surface, sub-point
        // steps just thrash it (2.9.30 lag fix).
        let rect = (x.round(), y.round(), w.round().max(320.0), h.round().max(200.0));
        if anim.last_sent != Some(rect) {
            anim.last_sent = Some(rect);
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(rect.0, rect.1)));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(rect.2, rect.3)));
        }
        ctx.request_repaint();
        if t < 1.0 {
            return;
        }
        let to_mini = anim.to_mini;
        self.win_anim = None;
        // Small firework where the toggle landed (2.9.40).
        let screen = ctx.screen_rect();
        let centre = if to_mini {
            egui::Pos2::new(96.0, screen.bottom() - 26.0)
        } else {
            self.sidebar_toggle_rect
                .map(|r| r.center())
                .unwrap_or(egui::Pos2::new(98.0, screen.bottom() - 210.0))
        };
        self.firework = Some((Instant::now(), centre));
        if to_mini {
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop));
            self.applied_on_top = true;
        } else {
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::new(
                MIN_WINDOW_W,
                MIN_WINDOW_H,
            )));
            ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(
                if self.settings.always_on_top {
                    WindowLevel::AlwaysOnTop
                } else {
                    WindowLevel::Normal
                },
            ));
            self.applied_on_top = self.settings.always_on_top;
        }
    }

    /// Mini mode toggle (hold Space / hold toggle row / M key):
    /// animated shrink into the bottom-left toggle on the
    /// CURRENT monitor, animated grow back out to maximized on
    /// that same monitor (2.9.23). Content switches at once;
    /// the window rect lerps over 280ms (step_win_anim).
    fn toggle_mini(&mut self, ctx: &egui::Context) {
        if self.win_anim.is_some() {
            return; // one shrink/grow at a time
        }
        let work = Self::rightmost_work_area(ctx);
        let outer = ctx.input(|i| i.viewport().outer_rect);
        let inner = ctx.screen_rect().size();
        let from = match outer {
            Some(r) => (r.min.x, r.min.y, inner.x, inner.y),
            None => (work.0, work.1, inner.x, inner.y),
        };
        if self.mini {
            // Save the Dock position on the way out (2.9.41).
            if let Some(r) = outer {
                self.record_dock_pos(r.min.x, r.min.y, true);
            }
            self.dock_landed = false;
            self.mini = false;
            // Restore the exact task left behind (2.9.4): mini
            // coin cycling must not move the main task.
            if let Some(snap) = self.mini_snapshot.take() {
                let scope_tf_changed = snap.scope != self.scope || snap.tf != self.tf;
                self.view = snap.view;
                self.scope = snap.scope;
                self.top48_scope = snap.scope;
                self.tf = snap.tf;
                self.focus_idx = snap.focus_idx;
                self.pinned_focus_coin = snap.pinned_focus_coin;
                self.grid_page = snap.grid_page;
                self.wall_cursor = snap.wall_cursor;
                self.list_sel = snap.list_sel;
                self.wall_paused = snap.wall_paused;
                self.chart_view.visible = snap.chart_visible;
                self.chart_view.offset = snap.chart_offset;
                self.settings.points = snap.points;
                self.page_started = Instant::now();
                self.last_switch = Instant::now();
                if scope_tf_changed {
                    self.on_scope_or_tf_changed();
                    // on_scope_or_tf_changed resets grid page;
                    // put the snapshot page/cursor back.
                    self.grid_page = snap.grid_page;
                    self.wall_cursor = snap.wall_cursor;
                    self.focus_idx = snap.focus_idx;
                    self.apply_pinned_focus();
                }
            }
            // Grow out of the mini toggle to the current
            // monitor's work area, then maximize there
            // (step_win_anim finish). Floor lowered during the
            // animation so the small start size is allowed.
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::new(320.0, 200.0)));
            self.win_anim = Some(WinAnim {
                started: Instant::now(),
                from,
                to: (work.0, work.1, work.2 - work.0, work.3 - work.1),
                to_mini: false,
                last_sent: None,
            });
        } else {
            // Leaving a maximized window: un-maximize first so
            // the animation resize/position commands take
            // effect; the first animation frame re-pins the
            // captured rect so there is no restore jump.
            if ctx.input(|i| i.viewport().maximized).unwrap_or(false) {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
            }
            self.mini_snapshot = Some(MiniSnapshot {
                view: self.view,
                scope: self.scope,
                tf: self.tf.clone(),
                focus_idx: self.focus_idx,
                pinned_focus_coin: self.pinned_focus_coin.clone(),
                grid_page: self.grid_page,
                wall_cursor: self.wall_cursor,
                list_sel: self.list_sel,
                wall_paused: self.wall_paused,
                chart_visible: self.chart_view.visible,
                chart_offset: self.chart_view.offset,
                points: self.settings.points,
            });
            // Mini shows HL Top 48 only (2.9.25): a focus coin
            // outside the pool snaps to #1 on entry. The
            // snapshot above restores the old focus on exit.
            {
                let pool = self.mini_pool();
                let cur = self.pinned_focus_coin.clone()
                    .or_else(|| self.markets.get(self.focus_idx).map(|m| m.coin.clone()));
                if let (Some(first), Some(cur)) = (pool.first(), cur) {
                    if !pool.iter().any(|c| *c == cur) {
                        self.pinned_focus_coin = Some(first.clone());
                        self.apply_pinned_focus();
                    }
                }
            }
            self.mini = true;
            self.dock_landed = false;
            self.mini_cycle_at = Instant::now();
            self.mini_wheel_accum = 0.0;
            // Mini is exempt from the 980x640 floor.
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::new(320.0, 200.0)));
            // Dock landing (2.9.41): restore the recorded
            // position when the user has moved it before;
            // otherwise default to the top-right of the
            // rightmost monitor with the exact corner maths
            // (2.9.34: target-monitor DPI plus measured
            // invisible-border delta, flush 12pt, unclipped).
            let (mx, my) = match self.dock_pos {
                Some(pos) => pos,
                None => {
                    let (work_phys, target_ppp) = Self::rightmost_monitor_phys(ctx);
                    let border = outer
                        .map(|r| (r.width() - inner.x).clamp(0.0, 32.0))
                        .unwrap_or(0.0);
                    dock_top_right_pos_exact(
                        work_phys,
                        DOCK_W + border,
                        target_ppp,
                        ctx.pixels_per_point().max(0.5),
                    )
                }
            };
            self.win_anim = Some(WinAnim {
                started: Instant::now(),
                from,
                to: (mx, my, DOCK_W, DOCK_H),
                to_mini: true,
                last_sent: None,
            });
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop));
            self.applied_on_top = true;
        }
        ctx.request_repaint();
    }


    /// App-style window chrome (2.9.29): the OS decorations
    /// are off (ViewportBuilder::with_decorations(false)) and
    /// the app draws its own title bar in both Dashboard and
    /// Dock — accent logo, name + mode, drag to move,
    /// double-click toggles maximize (Dashboard), and
    /// minimize / maximize-restore (Dock: expand) / close
    /// buttons in the app palette. Limitations vs native
    /// chrome: no Win11 snap-layout flyout on the maximize
    /// button, window corners are square, resize is via the
    /// app's own edge handles (ui_resize_handles).
    fn ui_title_bar(&mut self, ctx: &egui::Context, pal: &theme::Palette, dock: bool) {
        let zh = self.settings.lang == Lang::Zh;
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        // 2.9.40: Dock title bar slimmed to 28px so the
        // chart becomes the main event again.
        let ts = if dock { 0.9 } else { 1.0 };
        let height = if dock { 28.0 } else { 38.0 };
        let mut action = 0u8; // 1 min, 2 max/expand, 3 close
        egui::TopBottomPanel::top(if dock { "title-dock" } else { "title-dash" })
            .exact_height(height)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(pal.sidebar_bg).inner_margin(egui::Margin::same(0)))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let painter = ui.painter_at(rect);
                painter.line_segment(
                    [egui::Pos2::new(rect.left(), rect.bottom() - 0.5),
                     egui::Pos2::new(rect.right(), rect.bottom() - 0.5)],
                    egui::Stroke::new(1.0_f32, pal.border),
                );
                let btn_w = if dock { 40.0 } else { 46.0 };
                let drag_rect = egui::Rect::from_min_max(
                    rect.min,
                    egui::Pos2::new(rect.right() - btn_w * 3.0, rect.bottom()),
                );
                let drag = ui.interact(drag_rect, egui::Id::new("title-drag"), egui::Sense::click_and_drag());
                if drag.dragged() && !maximized {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if drag.double_clicked() && !dock {
                    action = 4;
                }
                // Logo + name + mode.
                let logo = egui::Rect::from_center_size(
                    egui::Pos2::new(rect.left() + 18.0 * ts, rect.center().y),
                    Vec2::splat(if dock { 12.0 } else { 14.0 }),
                );
                painter.rect_filled(logo, 4.0, pal.accent);
                painter.text(
                    egui::Pos2::new(rect.left() + 32.0 * ts, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    "Hyperliquid Terminal",
                    egui::FontId::proportional(if dock { 12.5 } else { 13.0 }),
                    pal.text,
                );
                let name_w = if dock { 124.0 } else { 132.0 };
                painter.text(
                    egui::Pos2::new(rect.left() + 32.0 * ts + name_w, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    if dock { "· Dock" } else { "· Dashboard" },
                    egui::FontId::proportional(if dock { 11.5 } else { 12.0 }),
                    pal.muted,
                );
                // Window buttons, right-aligned, app palette.
                let tips: [&str; 3] = if zh {
                    ["最小化", if dock { "返 Dashboard" } else if maximized { "還原" } else { "最大化" }, "關閉"]
                } else {
                    ["Minimize", if dock { "Back to Dashboard" } else if maximized { "Restore" } else { "Maximize" }, "Close"]
                };
                for i in 0..3u8 {
                    let br = egui::Rect::from_min_size(
                        egui::Pos2::new(rect.right() - btn_w * (3 - i) as f32, rect.top()),
                        Vec2::new(btn_w, height),
                    );
                    let resp = ui
                        .interact(br, egui::Id::new(("title-btn", i)), egui::Sense::click())
                        .on_hover_text(tips[i as usize]);
                    if resp.hovered() {
                        painter.rect_filled(br, 0.0, if i == 2 { pal.down } else { pal.hover_bg });
                    }
                    let c = br.center();
                    let fg = if i == 2 && resp.hovered() { egui::Color32::WHITE } else { pal.text };
                    let stroke = egui::Stroke::new(1.4_f32, fg);
                    match i {
                        0 => {
                            painter.line_segment(
                                [egui::Pos2::new(c.x - 5.0 * ts, c.y + 3.0 * ts), egui::Pos2::new(c.x + 5.0 * ts, c.y + 3.0 * ts)],
                                stroke,
                            );
                        }
                        1 if dock => {
                            // Expand arrows (Dock -> Dashboard).
                            painter.line_segment([egui::Pos2::new(c.x - 4.0 * ts, c.y + 4.0 * ts), egui::Pos2::new(c.x + 4.0 * ts, c.y - 4.0 * ts)], stroke);
                            painter.line_segment([egui::Pos2::new(c.x - 1.0 * ts, c.y - 4.0 * ts), egui::Pos2::new(c.x + 4.0 * ts, c.y - 4.0 * ts)], stroke);
                            painter.line_segment([egui::Pos2::new(c.x + 4.0 * ts, c.y - 4.0 * ts), egui::Pos2::new(c.x + 4.0 * ts, c.y + 1.0 * ts)], stroke);
                        }
                        1 if maximized => {
                            // Restore: two overlapping squares.
                            let back = egui::Rect::from_min_size(egui::Pos2::new(c.x - 2.0, c.y - 5.0), Vec2::splat(8.0));
                            let front = egui::Rect::from_min_size(egui::Pos2::new(c.x - 5.0, c.y - 2.0), Vec2::splat(8.0));
                            painter.rect_stroke(back, 1.0, stroke, egui::StrokeKind::Inside);
                            painter.rect_filled(front, 1.0, pal.sidebar_bg);
                            painter.rect_stroke(front, 1.0, stroke, egui::StrokeKind::Inside);
                        }
                        1 => {
                            let sq = egui::Rect::from_center_size(c, Vec2::splat(10.0 * ts));
                            painter.rect_stroke(sq, 1.0, stroke, egui::StrokeKind::Inside);
                        }
                        _ => {
                            painter.line_segment([egui::Pos2::new(c.x - 5.0 * ts, c.y - 5.0 * ts), egui::Pos2::new(c.x + 5.0 * ts, c.y + 5.0 * ts)], stroke);
                            painter.line_segment([egui::Pos2::new(c.x + 5.0 * ts, c.y - 5.0 * ts), egui::Pos2::new(c.x - 5.0 * ts, c.y + 5.0 * ts)], stroke);
                        }
                    }
                    if resp.clicked() {
                        action = i + 1;
                    }
                }
            });
        match action {
            1 => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
            2 if dock => self.toggle_mini(ctx),
            2 | 4 => self.request_maximize_rightmost(ctx, maximized),
            3 => ctx.send_viewport_cmd(ViewportCommand::Close),
            _ => {}
        }
    }

    /// Edge/corner resize for the undecorated Dashboard
    /// window (2.9.29): hovering within 6px of an edge shows
    /// the resize cursor; pressing there hands the drag to
    /// the OS via BeginResize. Dock is fixed-size, maximized
    /// does not resize.
    fn ui_resize_handles(&self, ctx: &egui::Context) {
        if self.mini || ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            return;
        }
        let rect = ctx.screen_rect();
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return };
        let e = 6.0;
        let (l, r, t, b) = (
            pos.x - rect.left() <= e,
            rect.right() - pos.x <= e,
            pos.y - rect.top() <= e,
            rect.bottom() - pos.y <= e,
        );
        use egui::ResizeDirection as D;
        let dir = match (l, r, t, b) {
            (true, _, true, _) => Some((D::NorthWest, egui::CursorIcon::ResizeNorthWest)),
            (_, true, true, _) => Some((D::NorthEast, egui::CursorIcon::ResizeNorthEast)),
            (true, _, _, true) => Some((D::SouthWest, egui::CursorIcon::ResizeSouthWest)),
            (_, true, _, true) => Some((D::SouthEast, egui::CursorIcon::ResizeSouthEast)),
            (true, _, _, _) => Some((D::West, egui::CursorIcon::ResizeWest)),
            (_, true, _, _) => Some((D::East, egui::CursorIcon::ResizeEast)),
            (_, _, true, _) => Some((D::North, egui::CursorIcon::ResizeNorth)),
            (_, _, _, true) => Some((D::South, egui::CursorIcon::ResizeSouth)),
            _ => None,
        };
        if let Some((dir, cursor)) = dir {
            ctx.set_cursor_icon(cursor);
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
            }
        }
    }

    fn ui_mini(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, texts: &i18n::T) {
        // 2.9.25: 10s auto carousel over HL Top 48; wheel
        // switches coin manually and resets the timer.
        // 2.9.32 Dock: chart extends full width to the left;
        // the ranking is a thin ticker strip above the bottom
        // row (-1, showing, +1, +2, +3 — showing always lit
        // in slot two; 2.9.36 the showing button glows
        // left-to-right with progress). Bottom toggle/hint/clock
        // unchanged.
        // 2.9.43 layout (660x515, overall 1.28:1): title
        // 28 + one-line info bar (window % moved up here)
        // + full-width 16:9 chart + five ticker cells flat
        // in one horizontal single-line strip + bottom row.
        // Every size below is final points, chart first.
        if self.mini_cycle_at.elapsed() >= Duration::from_secs(10) {
            self.mini_cycle_coin(1, true); // auto carousel wraps
            self.mini_cycle_at = Instant::now();
        }
        let (raw_x, raw_y) = ui.ctx().input(|i| (i.raw_scroll_delta.x, i.raw_scroll_delta.y));
        // 2.9.39: Market / TF / Points buttons live at the
        // Dock top-right and only show on hover over that
        // corner; hidden otherwise so the Dock stays clean.
        // Hovering them: wheel drives the hovered button
        // (handled below), not the coin carousel.
        // HLTERMINAL_DOCK_HOVER=1 forces them visible for
        // preview screenshots.
        let ctrl_w = 76.0 + 5.0 + 56.0 + 5.0 + 58.0;
        let hover_zone = {
            let full = ui.max_rect();
            Rect::from_min_size(
                egui::Pos2::new(full.right() - ctrl_w, full.top()),
                Vec2::new(ctrl_w, 26.0),
            )
        };
        let show_controls = env_override("DOCK_HOVER").as_deref() == Some("1")
            || ui.ctx().input(|i| i.pointer.hover_pos())
                .map(|pos| hover_zone.contains(pos))
                .unwrap_or(false);
        let delta = if show_controls {
            0.0
        } else if raw_y != 0.0 {
            raw_y
        } else {
            raw_x
        };
        if delta != 0.0 {
            self.mini_wheel_accum += delta;
            // One coin per wheel notch (~40px), remainder kept.
            while self.mini_wheel_accum >= 40.0 {
                self.mini_cycle_coin(-1, false); // wheel: rank ends stop
                self.mini_wheel_accum -= 40.0;
                self.mini_cycle_at = Instant::now();
            }
            while self.mini_wheel_accum <= -40.0 {
                self.mini_cycle_coin(1, false);
                self.mini_wheel_accum += 40.0;
                self.mini_cycle_at = Instant::now();
            }
        }
        ui.ctx().request_repaint_after(Duration::from_millis(250));
        let coin = self
            .pinned_focus_coin
            .clone()
            .or_else(|| self.markets.get(self.focus_idx).map(|m| m.coin.clone()))
            .unwrap_or_else(|| "BTC".into());
        let item = self.all_markets.iter().find(|t| t.market.coin == coin).cloned();
        // Five-slot ticker window (2.9.32): (rank, coin,
        // 24h %) for -1, showing, +1..+3; slot two = chart.
        // Pool rows follow the Dock market (2.9.34): rank is
        // the rank inside that market's Top 48.
        let pool_rows: Vec<(usize, String, f64)> = self.dock_pool_rows();
        let cur_idx = pool_rows.iter().position(|r| r.1 == coin).unwrap_or(0);
        let window = dock_window_indices(cur_idx, pool_rows.len());
        // Geometry: main area over a 34px bottom row. Toggle
        // is short (148px, 2.9.31) — hint and clock share the
        // rest of the row instead of one full-width toggle.
        let full = ui.max_rect();
        let toggle_rect = Rect::from_min_size(
            egui::Pos2::new(full.left(), full.bottom() - 34.0),
            Vec2::new(172.0, 34.0),
        );
        let drag = ui.interact(full, ui.id().with("mini_drag"), egui::Sense::drag());
        if drag.drag_started() {
            let on_toggle = ui
                .ctx()
                .input(|i| i.pointer.press_origin())
                .map(|pos| toggle_rect.contains(pos) || hover_zone.contains(pos))
                .unwrap_or(false);
            if !on_toggle {
                ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
            }
        }
        // Geometry (2.9.43): overall 1.28:1 (660x515).
        // One-line info bar (incl. window %), full-width
        // 16:9 chart under it (644x362 at design size),
        // five ticker cells flat in one horizontal strip
        // (30px, single line), bottom row 34px. Height
        // reverse-derived: 28 title + 16 margins + 27 info
        // + 6 + 362 chart + 6 + 30 ticker + 6 + 34 bottom
        // = 515.
        let info_h = 27.0;
        let chart_w = full.width().max(160.0);
        let chart_h = chart_w * 9.0 / 16.0;
        let chart_x = full.left();
        let chart_y = full.top() + info_h + 6.0;
        // ---- Showing coin, price, chart ----
        let right = full;
        let painter = ui.painter_at(right);
        let rank = pool_rows.get(cur_idx).map(|r| r.0)
            .or_else(|| item.as_ref().map(|t| t.rank));
        let title = match rank {
            Some(r) if r > 0 => format!("#{} {}", r, coin),
            _ => coin.clone(),
        };
        // One-line top info bar (2.9.41): #rank coin, price
        // and 24h% share a single row on the left; the hover
        // Market/TF/Points buttons keep the top-right and
        // never cover the info. Chart starts right below.
        let info_y = right.top() + 13.5;
        let title_w = ui.fonts(|f| {
            f.layout_no_wrap(title.clone(), egui::FontId::proportional(15.0), pal.text)
                .size().x
        });
        painter.text(
            egui::Pos2::new(right.left(), info_y),
            egui::Align2::LEFT_CENTER, title,
            egui::FontId::proportional(15.0), pal.text);
        // Market / TF / Points buttons, Dock top-right
        // (2.9.39): hidden until hover over the top-right
        // corner. Market (2.9.34) click cycles
        // HL -> Crypto -> xyz, hover wheel steps (ends stop);
        // carousel/ticker pool follows the chosen market.
        // TF click cycles wrapping (like T), wheel steps
        // clamped. Points click jumps tiers 60/90/180
        // wrapping, wheel +-10 clamped (Wall direction:
        // up -10, down +10).
        if show_controls {
            let zh = self.settings.lang == Lang::Zh;
            let btn = |ui: &mut egui::Ui, rect: Rect, id: &str, label: String, tip: &str| {
                let resp = ui.interact(rect, ui.id().with(id), egui::Sense::click());
                let bp = ui.painter_at(rect);
                bp.rect_filled(rect, 8.0, pal.cell_bg);
                bp.rect_stroke(
                    rect,
                    8.0,
                    egui::Stroke::new(
                        1.0_f32,
                        if resp.hovered() { pal.accent } else { pal.border },
                    ),
                    egui::StrokeKind::Inside,
                );
                bp.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(11.5),
                    pal.text,
                );
                resp.on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(tip.to_string())
            };
            // Centred on the one-line info bar (2.9.41).
            let y = right.top() + 3.0;
            let pt_rect = Rect::from_min_size(
                egui::Pos2::new(right.right() - 58.0, y),
                Vec2::new(58.0, 21.0),
            );
            let tf_rect = Rect::from_min_size(
                egui::Pos2::new(pt_rect.left() - 5.0 - 56.0, y),
                Vec2::new(56.0, 21.0),
            );
            let mkt_rect = Rect::from_min_size(
                egui::Pos2::new(tf_rect.left() - 5.0 - 76.0, y),
                Vec2::new(76.0, 21.0),
            );
            let mkt_resp = btn(
                ui,
                mkt_rect,
                "dock_market",
                format!("{} \u{25bc}", self.dock_scope.label()),
                if zh { "市場 · 撳／滾輪" } else { "Market · click / wheel" },
            );
            let tf_resp = btn(
                ui,
                tf_rect,
                "dock_tf",
                format!("{} \u{25bc}", self.tf),
                if zh { "TF · 撳／滾輪" } else { "TF · click / wheel" },
            );
            let pt_resp = btn(
                ui,
                pt_rect,
                "dock_points",
                format!("{} \u{25bc}", self.settings.points),
                if zh { "折點 · 撳／滾輪" } else { "Points · click / wheel" },
            );
            let mut dock_scope_step: Option<i32> = None;
            if mkt_resp.clicked() {
                dock_scope_step = Some(1); // click cycles the three
            } else if mkt_resp.hovered() && raw_y != 0.0 {
                dock_scope_step = Some(if raw_y > 0.0 { -1 } else { 1 });
            }
            if let Some(step) = dock_scope_step {
                let cur = self.dock_scope.index() as i32;
                let next = if step > 0 && mkt_resp.clicked() {
                    (cur + 1).rem_euclid(3)
                } else {
                    (cur + step).clamp(0, 2)
                };
                if next != cur {
                    self.dock_scope = Scope::ALL[next as usize];
                    self.db.set_setting("dock_scope", self.dock_scope.key());
                    // Jump to the new market's #1 if the showing
                    // coin is not in its Top 48; reset the timer.
                    let pool = self.mini_pool();
                    if !pool.iter().any(|c| *c == coin) {
                        if let Some(first) = pool.first() {
                            self.pinned_focus_coin = Some(first.clone());
                            self.apply_pinned_focus();
                        }
                    }
                    self.mini_cycle_at = Instant::now();
                }
            }
            if tf_resp.clicked() {
                let tf = cycle_tf_wrap(&self.tf, 1);
                self.set_tf(tf);
            } else if tf_resp.hovered() && raw_y != 0.0 {
                let tf = cycle_tf(&self.tf, if raw_y > 0.0 { -1 } else { 1 });
                self.set_tf(tf);
            }
            if pt_resp.clicked() {
                let next = cycle_points(self.settings.points, 1);
                let next = if next == self.settings.points { 60 } else { next };
                self.set_points(next);
            } else if pt_resp.hovered() && raw_y != 0.0 {
                let dir = if raw_y > 0.0 { -10 } else { 10 };
                let pts = clamp_points(
                    (self.settings.points as i32 + dir).max(0) as usize,
                );
                self.wheel_set_points(pts);
            }
        }
        if let Some(item) = &item {
            let m = &item.market;
            let ch = m.change_24h_pct();
            let price = fmt_price(m.price);
            let price_x = right.left() + title_w + 14.0;
            let price_w = ui.fonts(|f| {
                f.layout_no_wrap(price.clone(), egui::FontId::proportional(18.0), pal.text)
                    .size().x
            });
            painter.text(
                egui::Pos2::new(price_x, info_y),
                egui::Align2::LEFT_CENTER, price,
                egui::FontId::proportional(18.0), pal.text);
            let ch_text = format!("24h {}", fmt_pct(ch));
            let ch_w = ui.fonts(|f| {
                f.layout_no_wrap(ch_text.clone(), egui::FontId::proportional(12.5), pal.text)
                    .size().x
            });
            painter.text(
                egui::Pos2::new(price_x + price_w + 12.0, info_y),
                egui::Align2::LEFT_CENTER, ch_text,
                egui::FontId::proportional(12.5),
                if ch >= 0.0 { pal.up } else { pal.down });
            // Window % moved up into the info bar (2.9.43
            // pin 1->2): points x TF label + main %, after
            // 24h%, same line.
            if let Some(wpct) = self.candles.get(&coin)
                .filter(|c| c.len() >= 2)
                .and_then(|cs| window_change_pct(cs))
            {
                let label = format!("{}\u{00d7}{}", self.settings.points, self.tf);
                let wx = price_x + price_w + 12.0 + ch_w + 14.0;
                let label_w = ui.fonts(|f| {
                    f.layout_no_wrap(label.clone(), egui::FontId::proportional(12.5), pal.muted)
                        .size().x
                });
                painter.text(
                    egui::Pos2::new(wx, info_y),
                    egui::Align2::LEFT_CENTER, label,
                    egui::FontId::proportional(12.5), pal.muted);
                painter.text(
                    egui::Pos2::new(wx + label_w + 6.0, info_y),
                    egui::Align2::LEFT_CENTER, fmt_pct(wpct),
                    egui::FontId::proportional(12.5),
                    if wpct >= 0.0 { pal.up } else { pal.down });
            }
            if self.candles.get(&coin).map(|c| c.len()).unwrap_or(0)
                < self.settings.points
            {
                // Missing or short (e.g. Points just raised
                // from the Dock hover button): top up from
                // DB, then queue the rest.
                let cs = self.db.load_candles(&coin, &self.tf.clone(), self.settings.points);
                if cs.len()
                    > self.candles.get(&coin).map(|c| c.len()).unwrap_or(0)
                {
                    self.candles.insert(coin.clone(), cs);
                }
                self.queue_candles(&coin, self.settings.points, false);
            }
            let chart_rect = Rect::from_min_size(
                egui::Pos2::new(chart_x, chart_y),
                Vec2::new(chart_w, chart_h),
            );
            painter.rect_filled(chart_rect, 8.0, pal.cell_bg);
            painter.rect_stroke(chart_rect, 8.0,
                egui::Stroke::new(1.0_f32, pal.border),
                egui::StrokeKind::Inside);
            if let Some(cs) = self.candles.get(&coin).filter(|c| c.len() >= 2) {
                chart::draw_mini(ui, chart_rect.shrink(4.0), cs, true, pal);
            }
        } else {
            painter.text(
                egui::Pos2::new(right.left() + title_w + 14.0, info_y),
                egui::Align2::LEFT_CENTER, texts.loading,
                egui::FontId::proportional(12.5), pal.muted);
        }
        // ---- Ticker strip under the chart (2.9.43) ----
        // Five cells flat in one horizontal row, single
        // line each: -1, showing, +1, +2, +3 left to
        // right; showing always slot two. 2.9.36:
        // progress is the original left-to-right glow.
        let strip = Rect::from_min_size(
            egui::Pos2::new(full.left(), chart_y + chart_h + 6.0),
            Vec2::new(full.width(), 30.0),
        );
        let frac = (self.mini_cycle_at.elapsed().as_secs_f32() / 10.0).clamp(0.0, 1.0);
        let mut clicked_coin: Option<String> = None;
        if !window.is_empty() {
            // Flat horizontal cells (2.9.43): 30px tall,
            // 6px gaps, five cells spanning the full
            // content width, edges aligned with the chart
            // frame; single-line label auto-fits below so
            // long names never truncate.
            let gap = 6.0;
            let cell_w = (strip.width() - gap * (window.len() as f32 - 1.0))
                / window.len() as f32;
            let cell_h = strip.height();
            for (slot, &idx) in window.iter().enumerate() {
                let (rank, row_coin, pct) = &pool_rows[idx];
                let is_cur = slot == 1 && *row_coin == coin;
                let rect = Rect::from_min_size(
                    egui::Pos2::new(strip.left() + slot as f32 * (cell_w + gap), strip.top()),
                    Vec2::new(cell_w, cell_h),
                );
                let resp = ui.interact(rect, ui.id().with(("dock_row", slot)), egui::Sense::click());
                if resp.clicked() && !is_cur {
                    clicked_coin = Some(row_coin.clone());
                }
                if is_cur {
                    // Button glow (2.9.36): soft halo around the
                    // showing button; the progress itself is the
                    // left-to-right light fill drawn inside the
                    // button below. Layered accent strokes on
                    // the unclipped painter so the halo shows
                    // around the button.
                    let a = pal.accent;
                    let glow = ui.painter();
                    let strength = 0.55 + 0.45 * ease_out_cubic(frac);
                    for (expand, alpha, width) in
                        [(3.5_f32, 36.0_f32, 3.0_f32), (2.0, 72.0, 2.5), (0.75, 130.0, 2.0)]
                    {
                        let expand = expand + 1.5 * ease_out_cubic(frac);
                        glow.rect_stroke(
                            rect.expand(expand),
                            8.0 + expand,
                            egui::Stroke::new(
                                width,
                                egui::Color32::from_rgba_unmultiplied(
                                    a.r(),
                                    a.g(),
                                    a.b(),
                                    (alpha * strength) as u8,
                                ),
                            ),
                            egui::StrokeKind::Middle,
                        );
                    }
                }
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, 8.0, if is_cur { pal.active_bg } else { pal.cell_bg });
                if is_cur {
                    // Left-to-right glowing progress (2.9.36):
                    // light fills the button from the left edge
                    // across, width = 10s progress, with a
                    // bright leading edge — the original sweep,
                    // not just halo strength. Faint tint marks
                    // the unfilled remainder.
                    let a = pal.accent;
                    painter.rect_filled(
                        rect,
                        8.0,
                        egui::Color32::from_rgba_unmultiplied(
                            a.r(), a.g(), a.b(), 14,
                        ),
                    );
                    let fill_w = (rect.width() * frac).max(10.0).min(rect.width());
                    let mut sweep = rect;
                    sweep.set_width(fill_w);
                    // Soft body of the light, then a brighter
                    // core inset from top/bottom.
                    painter.rect_filled(
                        sweep,
                        8.0,
                        egui::Color32::from_rgba_unmultiplied(
                            a.r(), a.g(), a.b(), 58,
                        ),
                    );
                    let core = Rect::from_min_max(
                        egui::Pos2::new(sweep.left() + 1.0, sweep.top() + 3.0),
                        egui::Pos2::new(sweep.right(), sweep.bottom() - 3.0),
                    );
                    painter.rect_filled(
                        core,
                        5.0,
                        egui::Color32::from_rgba_unmultiplied(
                            a.r(), a.g(), a.b(), 46,
                        ),
                    );
                    // Bright leading edge with soft falloff.
                    let edge_x = sweep.right() - 1.5;
                    for (width, alpha) in
                        [(11.0_f32, 26.0_f32), (7.0, 54.0), (3.0, 225.0)]
                    {
                        painter.line_segment(
                            [
                                egui::Pos2::new(edge_x, rect.top() + 4.0),
                                egui::Pos2::new(edge_x, rect.bottom() - 4.0),
                            ],
                            egui::Stroke::new(
                                width,
                                egui::Color32::from_rgba_unmultiplied(
                                    a.r(), a.g(), a.b(), alpha as u8,
                                ),
                            ),
                        );
                    }
                }
                painter.rect_stroke(rect, 8.0,
                    egui::Stroke::new(if is_cur { 2.0_f32 } else { 1.0_f32 },
                        if is_cur { pal.accent } else { pal.border }),
                    egui::StrokeKind::Inside);
                // Single-line flat ticker cell (2.9.43):
                // "#N coin 24h%" on one line, centred as a
                // group, coin label auto-fit so long names
                // (e.g. #3 xyz:XYZ100) never truncate; the
                // % keeps its semantic colour.
                let label = format!("#{} {}", rank, row_coin);
                let pct_text = fmt_pct(*pct);
                let pct_pt = 11.5;
                let pct_w = ui.fonts(|f| {
                    f.layout_no_wrap(pct_text.clone(), egui::FontId::proportional(pct_pt), pal.text)
                        .size().x
                });
                let avail_w = (rect.width() - 12.0 - pct_w - 6.0).max(10.0);
                let mut font_pt = if is_cur { 12.5 } else { 12.0 };
                loop {
                    let lw = ui.fonts(|f| {
                        f.layout_no_wrap(label.clone(), egui::FontId::proportional(font_pt), pal.text)
                            .size().x
                    });
                    if lw <= avail_w || font_pt <= 9.0 {
                        break;
                    }
                    font_pt *= (avail_w / lw).clamp(0.82, 0.98);
                }
                let label_w = ui.fonts(|f| {
                    f.layout_no_wrap(label.clone(), egui::FontId::proportional(font_pt), pal.text)
                        .size().x
                });
                let gx = rect.center().x - (label_w + 6.0 + pct_w) / 2.0;
                painter.text(
                    egui::Pos2::new(gx, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    label,
                    egui::FontId::proportional(font_pt),
                    if is_cur { pal.text } else { pal.muted });
                painter.text(
                    egui::Pos2::new(gx + label_w + 6.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    pct_text,
                    egui::FontId::proportional(pct_pt),
                    if *pct >= 0.0 { pal.up } else { pal.down });
            }
        }
        if let Some(c) = clicked_coin {
            self.pinned_focus_coin = Some(c);
            self.apply_pinned_focus();
            self.mini_cycle_at = Instant::now();
        }
        // ---- Bottom row: toggle, hold hint, clock ----
        let rect = Rect::from_min_size(
            egui::Pos2::new(full.left(), full.bottom() - 34.0),
            Vec2::new(full.width(), 34.0));
        let toggle = Rect::from_min_size(rect.min, Vec2::new(172.0, 34.0));
        let resp = ui.interact(toggle, ui.id().with("dock_toggle"), egui::Sense::click());
        let painter = ui.painter_at(rect);
        let hold_frac = self.hold_toggle_progress();
        draw_mode_toggle(
            &painter,
            toggle,
            "Dock",
            true,
            hold_frac,
            ui.ctx().pixels_per_point(),
            pal,
        );
        // Hold hint: press icon + short destination text,
        // centred between toggle and clock.
        let clock_w = if self.settings.show_clock { 76.0 } else { 0.0 };
        let hint_rect = Rect::from_min_max(
            egui::Pos2::new(toggle.right() + 8.0, rect.top()),
            egui::Pos2::new(rect.right() - clock_w, rect.bottom()),
        );
        if hint_rect.width() > 120.0 {
            let hint = if self.settings.lang == Lang::Zh {
                "長按空格 \u{2192} Dashboard"
            } else {
                "Hold Space \u{2192} Dashboard"
            };
            let hint_w = ui.fonts(|f| {
                f.layout_no_wrap(hint.to_string(), egui::FontId::proportional(11.5), pal.muted)
                    .size().x
            });
            let group_w = 18.0 + 7.0 + hint_w;
            let gx = hint_rect.center().x - group_w / 2.0;
            draw_hold_icon(
                &painter,
                egui::Pos2::new(gx + 9.0, rect.center().y),
                8.0,
                hold_frac,
                pal,
            );
            painter.text(
                egui::Pos2::new(gx + 25.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                hint,
                egui::FontId::proportional(11.5), pal.muted);
        }
        if self.settings.show_clock {
            painter.text(
                egui::Pos2::new(rect.right(), rect.center().y),
                egui::Align2::RIGHT_CENTER,
                clock_text(self.settings.clock_tz_min),
                egui::FontId::proportional(16.0), pal.text);
        }
        let resp = resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(if self.settings.lang == Lang::Zh { "長按空格去 Dashboard" } else { "Hold Space to Dashboard" });
        if resp.is_pointer_button_down_on() {
            if self.hold_toggle_source == 0 {
                self.hold_toggle_at = Some(Instant::now());
                self.hold_toggle_source = 2;
                self.hold_toggle_fired = false;
            }
            if self.hold_toggle_source == 2 {
                ui.ctx().request_repaint();
                if !self.hold_toggle_fired && self.hold_toggle_progress() >= 1.0 {
                    self.hold_toggle_fired = true;
                    let ctx = ui.ctx().clone();
                    self.toggle_mini(&ctx);
                }
            }
        } else if self.hold_toggle_source == 2 {
            self.hold_toggle_at = None;
            self.hold_toggle_source = 0;
            self.hold_toggle_fired = false;
        }
    }

    /// Dock pool rows (2.9.34): Top 48 of the chosen Dock
    /// market (HL combined / Crypto dex / xyz dex) by 24h
    /// volume, rank inside that market. Falls back to the
    /// current ranking before the first full payload.
    fn dock_pool_rows(&self) -> Vec<(usize, String, f64)> {
        if !self.all_markets.is_empty() {
            self.all_markets
                .iter()
                .filter(|t| self.dock_scope == Scope::Hl || t.source == self.dock_scope)
                .take(MINI_POOL)
                .enumerate()
                .map(|(i, t)| (i + 1, t.market.coin.clone(), t.market.change_24h_pct()))
                .collect()
        } else {
            self.markets.iter().take(MINI_POOL).enumerate()
                .map(|(i, m)| (i + 1, m.coin.clone(), m.change_24h_pct()))
                .collect()
        }
    }

    /// Mini pool: the Dock market's Top 48 coins (2.9.34;
    /// HL only before that), never the watchlist.
    fn mini_pool(&self) -> Vec<String> {
        self.dock_pool_rows().into_iter().map(|r| r.1).collect()
    }

    fn mini_cycle_coin(&mut self, dir: i32, wrap: bool) {
        let pool = self.mini_pool();
        let cur = self
            .pinned_focus_coin
            .clone()
            .or_else(|| self.markets.get(self.focus_idx).map(|m| m.coin.clone()))
            .unwrap_or_default();
        let idx = pool.iter().position(|c| *c == cur);
        let Some(ni) = mini_next_idx(idx, pool.len(), dir, wrap) else { return };
        self.pinned_focus_coin = Some(pool[ni].clone());
        self.apply_pinned_focus();
    }

    /// RPG focus cursor (2.9): breathing accent outline + zone
    /// label chip around the focused zone; sidebar item / wall
    /// cell cursors get their own outline. Outline = focus,
    /// filled background = active page — never confused.
    fn draw_focus_frame(&self, ctx: &egui::Context, pal: &theme::Palette, texts: &i18n::T) {
        let Some(zone) = self.focus_zone else { return };
        if self.mini {
            return;
        }
        let t = ctx.input(|i| i.time) as f32;
        let alpha = (170.0 + 70.0 * (t * 3.2).sin()) as u8;
        let c = pal.accent;
        let stroke = egui::Stroke::new(
            2.0_f32,
            egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha),
        );
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("focus_frame"),
        ));
        let zi = FocusZone::ALL.iter().position(|z| *z == zone).unwrap_or(0);
        if let Some(rect) = self.zone_rects[zi] {
            let r = rect;
            painter.rect_stroke(r, 8.0, stroke, egui::StrokeKind::Inside);
            // Zone label chip, top-left corner.
            let label = if self.settings.lang == Lang::Zh {
                zone.label_zh()
            } else {
                zone.label_en()
            };
            // Chip straddles the top border like a tab, so it
            // never covers zone content.
            let chip_w = 18.0 + label.chars().count() as f32 * 13.0;
            // Sidebar chip centres on the top border so it does
            // not cover the logo / LIVE mark (2.9.3 hunt).
            let chip_x = if zone == FocusZone::Sidebar {
                r.center().x - chip_w / 2.0
            } else {
                r.left() + 8.0
            };
            let chip = Rect::from_min_size(
                Pos2::new(chip_x, r.top() - 9.0),
                Vec2::new(chip_w, 18.0),
            );
            painter.rect_filled(chip, 8.0, pal.accent);
            painter.text(
                chip.center(),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(12.0),
                egui::Color32::WHITE,
            );
            let _ = texts;
        }
        if zone == FocusZone::Sidebar {
            if let Some(r) = self.sidebar_item_rects.get(self.sidebar_sel) {
                painter.rect_stroke(
                    *r,
                    8.0,
                    egui::Stroke::new(2.0_f32, pal.accent),
                    egui::StrokeKind::Inside,
                );
            }
        }
        ctx.request_repaint_after(Duration::from_millis(50));
    }

    /// Cheatsheet overlay: shown while Tab is held
    /// (>=400ms), hides on release. Non-interactive, never
    /// traps the UI; Esc also clears it via panel precedence
    /// (it simply follows the Tab key state).
    fn ui_cheatsheet(&self, ctx: &egui::Context, pal: &theme::Palette, texts: &i18n::T) {
        if !self.cheatsheet {
            return;
        }
        let zh = self.settings.lang == Lang::Zh;
        let rows: [(&str, &str, &str); 15] = [
            ("↑↓←→", "多圖牆揀格", "Wall: select cell"),
            ("Enter", "入單圖", "Open Single"),
            ("T / Shift+T", "TF 轉換 / 反向（兩端停）", "TF step / back (ends stop)"),
            ("G / Shift+G", "格數轉換 / 反向（兩端停）", "Grid step / back (ends stop)"),
            ("1/2/3/4", "牆直接切市場/自選；列表轉清單；單圖開選幣", "Wall switch / List tabs / Single picker"),
            ("打字母", "搜尋；功能鍵連打第二字搜尋", "Search; 2nd letter searches"),
            ("L / P", "多圖牆↔列表 / 自動滾動", "Wall/List / auto scroll"),
            ("Space / M", "Dock／Dashboard", "Dock / Dashboard"),
            ("Tab / Shift+Tab", "直接切側欄頁面／反向", "Cycle sidebar pages / back"),
            ("長按 Esc", "入設定頁", "Hold: Settings"),
            ("F1–F4", "多圖牆/列表/單圖/設定", "Wall/List/Single/Settings"),
            ("+ / −", "折點 ±10（60–180）", "Points +/-10 (60-180)"),
            ("滾輪", "多圖牆折點上−10下+10 / 單圖縮放", "Wall points up-10/down+10 / zoom"),
            ("滾輪/側滾輪", "停留分區控制；單圖側鍵切幣", "Hover zone wheel; Single side-button coin"),
            ("Esc / Esc Esc", "退一層 / 返多圖牆", "Back / Wall"),
        ];
        egui::Area::new(egui::Id::new("cheatsheet"))
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(pal.cell_bg)
                    .inner_margin(egui::Margin::same(16))
                    .stroke(egui::Stroke::new(1.5_f32, pal.border))
                    .corner_radius(8.0)
                    .show(ui, |ui| {
                        ui.set_width(500.0);
                        ui.label(RichText::new(texts.shortcuts).strong().color(pal.accent).size(16.0));
                        ui.add_space(6.0);
                        for pair in rows.chunks(2) {
                            ui.horizontal(|ui| {
                                for (key, z, e) in pair {
                                    ui.allocate_ui(Vec2::new(246.0, 24.0), |ui| {
                                        ui.horizontal(|ui| {
                                            let (rect, _) = ui.allocate_exact_size(
                                                Vec2::new(86.0, 22.0), egui::Sense::hover());
                                            let painter = ui.painter_at(rect);
                                            painter.rect(rect, 8.0,
                                                pal.hover_bg,
                                                egui::Stroke::new(1.0_f32, pal.border),
                                                egui::StrokeKind::Inside);
                                            painter.text(rect.center(), egui::Align2::CENTER_CENTER,
                                                key, egui::FontId::proportional(12.0), pal.text);
                                            ui.label(RichText::new(if zh { *z } else { *e })
                                                .color(pal.text).size(12.5));
                                        });
                                    });
                                }
                            });
                        }
                        ui.add_space(4.0);
                        ui.label(RichText::new(if zh { "鬆開 Tab 消失" } else { "Release Tab to hide" })
                            .color(pal.muted).size(11.0));
                    });
            });
    }

    /// Exchange-style coin picker dropdown: one market's Top 48,
    /// typing searches the FULL universe across both dexes (2.7).
    /// Click a row (or ↑/↓ + Enter) to open its Single K-Line;
    /// ☆ toggles the watchlist without closing. Opened by 1/2/3
    /// keys or the header market buttons; Esc or ✕ closes it.
    fn ui_picker(&mut self, ctx: &egui::Context, pal: &theme::Palette, texts: &i18n::T) {
        let Some(scope) = self.picker_open else { return };
        let (items, total) = self.picker_visible_items();
        if !items.is_empty() && self.picker_sel >= items.len() {
            self.picker_sel = items.len() - 1;
        }
        let searching = !self.picker_query.trim().is_empty();
        let mut action: Option<RowAction> = None;
        let mut close = false;
        let title = if self.picker_watch {
            format!("4 {}", texts.watchlist)
        } else {
            format!("{} {} · {}", scope.hotkey_digit(), scope.label(), items.len())
        };
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .movable(false)
            .anchor(egui::Align2::LEFT_TOP, Vec2::new(206.0, 118.0))
            // Clamped inside the window (2.8.1): at the 980x640
            // minimum the old fixed 640x540 spilled off the bottom.
            .fixed_size({
                let screen = ctx.screen_rect().size();
                Vec2::new(
                    640.0f32.min((screen.x - 216.0).max(420.0)),
                    540.0f32.min((screen.y - 130.0).max(320.0)),
                )
            })
            .frame(
                egui::Frame::new()
                    .fill(pal.cell_bg)
                    .inner_margin(egui::Margin::same(10))
                    .stroke(egui::Stroke::new(1.0_f32, pal.border))
                    .corner_radius(8.0),
            )
            .show(ctx, |ui| {
                self.picker_rect = Some(ui.max_rect().expand(12.0));
                ui.horizontal(|ui| {
                    let edit = ui.add_sized(
                        Vec2::new(320.0, 36.0),
                        egui::TextEdit::singleline(&mut self.picker_query)
                            .hint_text(texts.search_all)
                            .font(egui::FontId::proportional(15.0))
                            .margin(egui::Margin::symmetric(10, 9)),
                    );
                    self.text_input_focused = true;
                    if !edit.has_focus() {
                        // Always: type-to-search opens with letters
                        // already in the box and the next letters
                        // must keep typing into it (2.9.2).
                        edit.request_focus();
                    }
                    if edit.changed() {
                        self.picker_sel = 0;
                        self.picker_scroll_to_sel = true;
                    }
                    if !self.picker_query.is_empty()
                        && ui.add_sized(Vec2::new(36.0, 36.0), egui::Button::new("×")).clicked()
                    {
                        self.picker_query.clear();
                    }
                    ui.label(
                        RichText::new(format!("{} / {}", items.len(), total))
                        .color(pal.muted)
                        .size(12.0),
                    );
                    ui.label(
                        RichText::new("↑↓ · Enter · 1/2/3/4")
                            .color(pal.muted)
                            .size(11.0),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add_sized(Vec2::new(64.0, 36.0), egui::Button::new("× Esc")).clicked() {
                            close = true;
                        }
                    });
                });
                ui.add_space(6.0);
                if self.all_markets.is_empty() && items.is_empty() {
                    ui.label(texts.loading);
                    return;
                }
                let sel = self.picker_sel;
                let scroll = self.picker_scroll_to_sel;
                action = picker_rows(
                    ui,
                    pal,
                    texts,
                    &items,
                    None,
                    Some(sel),
                    scroll,
                    &self.settings.watchlist.clone(),
                    self.settings.sort_mode,
                    &self.candles,
                    self.settings.points,
                    &self.tf.clone(),
                    false,
                );
                self.picker_scroll_to_sel = false;
            });
        if close {
            self.picker_open = None;
            self.picker_query.clear();
        }
        self.handle_row_action(action, scope);
    }

    /// Top ticker tape: 3 markets combined (Crypto + xyz = HL pool),
    /// top 48 by 24h volume, coin / price / 24h % red-green, source
    /// marked by dot colour + xyz: prefix. Smooth scroll, hover
    /// pauses, click opens that coin's K-line Single Chart.
    fn ui_ticker(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, texts: &i18n::T) {
        let rect = ui.max_rect();
        let resp = ui.allocate_rect(rect, egui::Sense::click());
        self.ticker_hovered = resp.hovered();
        if self.ticker.is_empty() {
            ui.painter_at(rect).text(
                rect.left_center() + Vec2::new(12.0, 0.0),
                egui::Align2::LEFT_CENTER,
                texts.loading,
                egui::FontId::proportional(12.0),
                pal.muted,
            );
            return;
        }
        const ITEM_W: f32 = 232.0;
        let total_w = self.ticker.len() as f32 * ITEM_W;
        // Side (tilt) wheel over the tape scrolls it manually;
        // Shift+wheel is the fallback for mice without tilt.
        // Horizontal events belong to the ticker only — vertical
        // wheel over the Wall still fine-tunes points. Auto-scroll
        // is paused while hovered, resumes on leave.
        if self.ticker_hovered && total_w > rect.width() {
            let (raw_x, raw_y, shift) = ui.ctx().input(|i| {
                (
                    i.raw_scroll_delta.x,
                    i.raw_scroll_delta.y,
                    i.modifiers.shift,
                )
            });
            // Hover + plain wheel scrolls the tape too (2.9.4),
            // same direction as side wheel: down/right = forward.
            let dx = if raw_x != 0.0 {
                raw_x
            } else if shift {
                raw_y
            } else {
                raw_y
            };
            if dx != 0.0 {
                self.ticker_offset =
                    (self.ticker_offset - dx).rem_euclid(total_w);
            }
        }
        if !self.ticker_hovered && total_w > rect.width() {
            let dt = ui.ctx().input(|i| i.stable_dt).min(0.05);
            self.ticker_offset =
                (self.ticker_offset + self.settings.ticker_speed as f32 * dt) % total_w;
        }
        // click -> jump to that coin
        if resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let rel = pos.x - rect.left() + self.ticker_offset;
                let idx = ((rel / ITEM_W).floor() as usize) % self.ticker.len();
                let coin = self.ticker[idx].market.coin.clone();
                // Straight into the K-line (candle) chart, pinned
                // even when the coin ranks below the Top 24.
                self.open_coin_candle(coin);
            }
        }
        let painter = ui.painter_at(rect);
        let cy = rect.center().y;
        for copy in 0..2 {
            for (i, item) in self.ticker.iter().enumerate() {
                let x = rect.left() - self.ticker_offset
                    + copy as f32 * total_w
                    + i as f32 * ITEM_W;
                if x + ITEM_W < rect.left() || x > rect.right() {
                    continue;
                }
                let m = &item.market;
                let ch = m.change_24h_pct();
                let ch_col = if ch >= 0.0 { pal.up } else { pal.down };
                // source dot: accent = Crypto, orange = xyz
                let dot_col = if item.source == Scope::Xyz {
                    egui::Color32::from_rgb(240, 160, 60)
                } else {
                    pal.accent
                };
                // Each item is its own capsule cell: rounded border,
                // filled background, gap between neighbours — not a
                // continuous string of text.
                let cell = Rect::from_min_size(
                    Pos2::new(x + 4.0, rect.top() + 4.0),
                    Vec2::new(ITEM_W - 8.0, rect.height() - 8.0),
                );
                let hovered_cell = resp
                    .hover_pos()
                    .map(|pos| cell.contains(pos))
                    .unwrap_or(false);
                painter.rect(
                    cell,
                    8.0,
                    if hovered_cell { pal.hover_bg } else { pal.cell_bg },
                    egui::Stroke::new(
                        1.0_f32,
                        if hovered_cell { pal.accent } else { pal.border },
                    ),
                    egui::StrokeKind::Inside,
                );
                painter.circle_filled(Pos2::new(x + 16.0, cy), 3.5, dot_col);
                // full coin id keeps the xyz: prefix as source mark
                painter.text(
                    Pos2::new(x + 26.0, cy),
                    egui::Align2::LEFT_CENTER,
                    &m.coin,
                    egui::FontId::proportional(13.0),
                    pal.text,
                );
                painter.text(
                    Pos2::new(x + 162.0, cy),
                    egui::Align2::RIGHT_CENTER,
                    fmt_price(m.price),
                    egui::FontId::proportional(12.0),
                    pal.muted,
                );
                painter.text(
                    Pos2::new(x + ITEM_W - 14.0, cy),
                    egui::Align2::RIGHT_CENTER,
                    fmt_pct(ch),
                    egui::FontId::proportional(13.0),
                    ch_col,
                );
            }
        }
        if self.ticker_hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }

    fn ui_wall(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, texts: &i18n::T) {
        // Mouse wheel over the wall adjusts points (2.9.7):
        // REVERSED direction, 10 points per notch — wheel up
        // = -10, wheel down = +10, clamped 60..=180. Raw delta:
        // one Windows notch = 40 raw px in egui. Only over the wall
        // area — sidebar/ticker wheel does nothing, Single Chart
        // wheel is inert, Settings/Top48 lists scroll normally.
        let avail_rect0 = ui.available_rect_before_wrap();
        let pointer_over_wall = ui
            .ctx()
            .input(|i| i.pointer.hover_pos())
            .map(|p| avail_rect0.contains(p))
            .unwrap_or(false);
        if pointer_over_wall {
            let raw_y = ui.ctx().input(|i| i.raw_scroll_delta.y);
            if raw_y != 0.0 {
                self.wheel_accum_px += raw_y;
                let (points, remainder) =
                    wall_wheel_points(self.settings.points, self.wheel_accum_px);
                self.wheel_accum_px = remainder;
                self.wheel_set_points(points);
            }
        }
        let avail_rect = ui.available_rect_before_wrap();
        let avail = avail_rect.size();
        // Grid mode: manual preference (G / header button)
        // capped by what fits the window — shrinking auto-switches
        // 24 -> 8 (2x4) -> 4 (2x2) -> 1, enlarging restores, with
        // hysteresis at the breakpoints (see model::grid_capacity).
        let ppp = ui.ctx().pixels_per_point();
        let capacity = grid_capacity(
            self.grid_capacity_mode,
            avail.x * ppp,
            avail.y * ppp,
        );
        if capacity != self.grid_capacity_mode {
            self.grid_capacity_mode = capacity;
            self.grid_page = 0;
            self.page_started = Instant::now();
        }
        let mode = self.effective_grid();
        let pool = self.markets.len().min(WALL_COUNT);
        let pages = mode.page_count(pool.max(1));
        if self.grid_page >= pages {
            self.grid_page = 0;
        }
        let range = mode.page_range(self.grid_page, pool);
        let (cols, rows) = match mode {
            GridMode::Wall24 => {
                // 6x4 wide, 4x6 narrow — both fill exactly, no tail.
                // 2.9.13: columns always auto by window width.
                let cols = if avail.x >= 1150.0 { 6 } else { 4 };
                (cols, (WALL_COUNT + cols - 1) / cols)
            }
            other => other.cols_rows(),
        };
        self.wall_cols = cols;
        let gap = 8.0;
        // Bottom note strip (2.9.8): fixed reserved height BELOW
        // the grid. Before, only 18px was reserved but the note
        // was drawn in the bottom 24px, so its text overlapped
        // the last row of cells. Grid now ends a full gap above
        // the strip; strip = 20px text line + 4px countdown bar.
        let note_h = 24.0;
        let grid_h = (avail.y - note_h - gap).max(60.0);
        let cell_w = (avail.x - gap * (cols as f32 - 1.0)) / cols as f32;
        let cell_h = (grid_h - gap * (rows as f32 - 1.0)) / rows as f32;
        let origin = avail_rect.min;
        // Hover refreshes the header (2.9.16): the cell under
        // the mouse becomes the header coin (name / price /
        // 24h% / high-low / volume / window% / funding / OI all
        // read focus_idx in ui_header) and the keyboard cursor
        // follows it. Moving off the wall keeps the last coin.
        // The header panel already drew this frame, so request
        // an immediate repaint — next frame shows the new coin.
        if self.picker_open.is_none() {
            if let Some(p) = ui.ctx().input(|i| i.pointer.hover_pos()) {
                if let Some(i) = wall_cell_at(
                    p.x, p.y, origin.x, origin.y, cell_w, cell_h, gap,
                    cols, rows, range.start, pool,
                ) {
                    if i != self.focus_idx || self.pinned_focus_coin.is_some() {
                        self.focus_idx = i;
                        self.wall_cursor = i;
                        self.pinned_focus_coin = None;
                        ui.ctx().request_repaint();
                    } else if self.wall_cursor != i {
                        self.wall_cursor = i;
                    }
                }
            }
        }
        let mut clicked: Option<usize> = None;
        let mut copy_coin: Option<String> = None;
        for slot in 0..mode.cells() {
            let i = range.start + slot;
            let (r, c) = (slot / cols, slot % cols);
            let rect = Rect::from_min_size(
                Pos2::new(
                    origin.x + c as f32 * (cell_w + gap),
                    origin.y + r as f32 * (cell_h + gap),
                ),
                Vec2::new(cell_w, cell_h),
            );
            if let Some(m) = self.markets.get(i).cloned() {
                let empty: Vec<Candle> = Vec::new();
                let cs = self.candles.get(&m.coin).unwrap_or(&empty);
                // trim to configured points for display + window %
                let slice: &[Candle] = if cs.len() > self.settings.points {
                    &cs[cs.len() - self.settings.points..]
                } else {
                    cs
                };
                let starred = self.settings.watchlist.iter().any(|c| c == &m.coin);
                match wall::draw_cell(
                    ui,
                    rect,
                    i + 1,
                    &m,
                    slice,
                    &self.tf.clone(),
                    self.settings.points,
                    self.settings.show_volume,
                    self.settings.clock_tz_min,
                    starred,
                    pal,
                    texts,
                ) {
                    wall::CellAction::Open => clicked = Some(i),
                    wall::CellAction::CopyCoin => copy_coin = Some(m.coin.clone()),
                    wall::CellAction::ToggleWatch => {
                        let coin = m.coin.clone();
                        self.toggle_watch(&coin);
                    }
                    wall::CellAction::OpenHl => open_hl_page(&m.coin),
                    wall::CellAction::Pin => {
                        let coin = m.coin.clone();
                        self.open_coin_candle(coin);
                    }
                    wall::CellAction::None => {}
                }
            } else {
                let painter = ui.painter_at(rect);
                painter.rect(
                    rect,
                    8.0,
                    pal.cell_bg,
                    egui::Stroke::new(1.0_f32, pal.border),
                    egui::StrokeKind::Inside,
                );
                // loading skeleton: pulsing placeholder bars
                let t = ui.input(|i| i.time) as f32;
                let alpha = (90.0 + 60.0 * (t * 2.4).sin()) as u8;
                let skel = egui::Color32::from_rgba_unmultiplied(
                    pal.muted.r(), pal.muted.g(), pal.muted.b(), alpha,
                );
                let inner = rect.shrink(10.0);
                for (j, wfrac) in [0.45f32, 0.65, 0.85].iter().enumerate() {
                    let y = inner.top() + 6.0 + j as f32 * 18.0;
                    painter.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(inner.left(), y),
                            Vec2::new(inner.width() * wfrac, 10.0),
                        ),
                        4.0,
                        skel,
                    );
                }
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    texts.loading,
                    egui::FontId::proportional(13.0),
                    pal.muted,
                );
            }
        }
        // Note clipped to its own strip (2.8.1): long text must
        // not run under the page indicator on narrow walls.
        let note_w = if mode != GridMode::Wall24 {
            (avail.x - 170.0).max(80.0)
        } else {
            avail.x
        };
        let note_rect = Rect::from_min_size(
            Pos2::new(origin.x, origin.y + avail.y - note_h),
            Vec2::new(note_w, 20.0),
        );
        // Ellipsise to the strip width: painter text never wraps
        // or truncates by itself, so measure and cut (2.9.8).
        let note_font = egui::FontId::proportional(11.0);
        let mut note_text = texts.rank_note.to_string();
        let measure = |ui: &egui::Ui, t: &str| {
            ui.fonts(|f| {
                f.layout_no_wrap(t.to_string(), note_font.clone(), pal.muted)
                    .size()
                    .x
            })
        };
        if measure(ui, &note_text) > note_w {
            while !note_text.is_empty()
                && measure(ui, &format!("{note_text}…")) > note_w
            {
                note_text.pop();
            }
            note_text.push('…');
        }
        ui.painter_at(note_rect).text(
            Pos2::new(origin.x, origin.y + avail.y - note_h + 10.0),
            egui::Align2::LEFT_CENTER,
            &note_text,
            note_font,
            pal.muted,
        );
        if mode != GridMode::Wall24 {
            // Page indicator + 10s countdown bar (Space pauses).
            let label = format!(
                "{} {} {}/{} {}",
                mode.label(),
                texts.page,
                self.grid_page + 1,
                pages,
                if self.wall_paused { "⏸" } else { "" }
            );
            ui.painter().text(
                Pos2::new(origin.x + avail.x, origin.y + avail.y - note_h + 10.0),
                egui::Align2::RIGHT_CENTER,
                &label,
                egui::FontId::proportional(11.0),
                pal.text,
            );
            // Countdown bar only while auto scroll runs
            // (2.9.23): stopped = no bar at all.
            if self.settings.wall_auto_scroll_on(mode) && !self.wall_paused {
                let frac = (self.page_started.elapsed().as_secs_f32() / 10.0)
                    .clamp(0.0, 1.0);
                let bar = Rect::from_min_size(
                    Pos2::new(origin.x, origin.y + avail.y - 4.0),
                    Vec2::new(avail.x * frac, 3.0),
                );
                ui.painter().rect_filled(bar, 1.5, pal.accent);
            }
        }
        // RPG cell cursor (2.9.2): always on the Wall, arrows
        // move it, Enter opens that cell's Single chart.
        {
            if let Some(slot) = self.wall_cursor.checked_sub(range.start) {
                if slot < mode.cells() {
                    let (r, c) = (slot / cols, slot % cols);
                    let rect = Rect::from_min_size(
                        Pos2::new(
                            origin.x + c as f32 * (cell_w + gap),
                            origin.y + r as f32 * (cell_h + gap),
                        ),
                        Vec2::new(cell_w, cell_h),
                    );
                    ui.painter().rect_stroke(
                        rect,
                        8.0,
                        egui::Stroke::new(2.5_f32, pal.accent),
                        egui::StrokeKind::Inside,
                    );
                }
            }
        }
        if let Some(coin) = copy_coin {
            ui.ctx().copy_text(coin);
        }
        if let Some(i) = clicked {
            self.wall_cursor = i;
            self.pinned_focus_coin = None;
            self.focus_idx = i;
            self.switch_view(View::Focus);
            self.chart_view.offset = 0; // keep user candle count (2.9.3)
        }
    }

    /// List mode (sidebar #2, 2.7): three market Top-48 tabs plus
    /// a watchlist tab, full-market search, clickable sort headers,
    /// star toggles, sparkline + window % per row. Clicking a row
    /// opens that coin's Single K-Line; wall scope follows.
    fn ui_list(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, texts: &i18n::T) {
        ui.horizontal(|ui| {
            ui.heading(texts.list_mode);
            ui.add(
                egui::Label::new(
                    RichText::new(texts.top48_hint).color(pal.muted).size(12.0),
                )
                .truncate(),
            );
        });
        ui.add_space(6.0);
        let searching = !self.top48_query.trim().is_empty();
        // Filter leftmost, one button (2.9.8): face = current
        // sort, click / hover wheel rotates. Market is the
        // universal header button; no duplicate tab row here.
        ui.horizontal_wrapped(|ui| {
            let zh = self.settings.lang == Lang::Zh;
            // Sort button face mirrors the header state incl.
            // direction arrow (2.9.10), so header clicks and the
            // button never disagree.
            let sort_arrow = if self.settings.sort_mode.is_ascending() {
                " \u{25b2}"
            } else {
                " \u{25bc}"
            };
            let sort_label = match self.settings.sort_mode {
                SortMode::Volume | SortMode::VolumeAsc => {
                    format!("{}{}", texts.volume24, sort_arrow)
                }
                SortMode::ChangeDesc | SortMode::ChangeAsc => {
                    format!("24h%{}", sort_arrow)
                }
                SortMode::Price | SortMode::PriceAsc => {
                    format!("{}{}", texts.price, sort_arrow)
                }
                SortMode::Name | SortMode::NameDesc => {
                    format!("{}{}", texts.coin, sort_arrow)
                }
                SortMode::Funding | SortMode::FundingAsc => {
                    format!("{}{}", texts.funding, sort_arrow)
                }
                SortMode::Custom => texts.sort_custom.to_string(),
            };
            // Sort + search share one height (2.9.38): the
            // Sort button was 28px beside a ~36px search box,
            // tops/bottoms visibly out of line.
            const SORT_SEARCH_H: f32 = 36.0;
            let resp = ui
                .add_sized(
                    Vec2::new(150.0, SORT_SEARCH_H),
                    egui::Button::new(
                        RichText::new(format!(
                            "{} {}",
                            if zh { "排序" } else { "Sort" },
                            sort_label
                        ))
                        .strong()
                        .size(13.5),
                    ),
                )
                .on_hover_text(if zh {
                    "撳開列表揀排序／滾輪轉排序"
                } else {
                    "Click: pick sort / wheel: sort"
                });
            if self.header_menu == Some(25) { self.header_menu_anchor = Some(resp.rect); }
            let steps = self.zone_side_wheel(ui, resp.rect, 25, pal);
            if steps == 0 && resp.clicked() {
                self.toggle_header_menu(25, resp.rect);
            }
            let rotate = steps;
            if rotate != 0 {
                let modes: Vec<SortMode> = SortMode::ALL
                    .iter()
                    .copied()
                    .filter(|m| *m != SortMode::Custom || self.list_watch_tab)
                    .collect();
                let cur = modes
                    .iter()
                    .position(|m| *m == self.settings.sort_mode)
                    .unwrap_or(0) as i32;
                let next = modes[(cur + rotate).clamp(0, modes.len() as i32 - 1) as usize]; // 2.9.17 ends stop
                self.set_sort_mode(next);
            }
            ui.separator();
            let list_edit = ui.add_sized(
                Vec2::new(280.0, SORT_SEARCH_H),
                egui::TextEdit::singleline(&mut self.top48_query)
                    .hint_text(texts.search_all)
                    .font(egui::FontId::proportional(15.0))
                    .margin(egui::Margin::symmetric(10, 9)),
            );
            if list_edit.has_focus() {
                self.text_input_focused = true;
            }
            if !self.top48_query.is_empty()
                && ui.add_sized(Vec2::new(36.0, SORT_SEARCH_H), egui::Button::new("×")).clicked()
            {
                self.top48_query.clear();
            }
        });
        ui.add_space(8.0);
        let scope = if self.list_watch_tab {
            None
        } else {
            Some(self.top48_scope)
        };
        let (items, total) = self.list_rows(scope, &self.top48_query.clone());
        if searching {
            ui.label(
                RichText::new(format!("{} / {}", items.len(), total))
                    .color(pal.muted)
                    .size(12.0),
            );
        }
        if self.list_watch_tab && !searching && self.settings.watchlist.is_empty() {
            ui.add_space(24.0);
            ui.label(RichText::new(texts.watchlist_empty).color(pal.muted).size(14.0));
            return;
        }
        if items.is_empty() && self.all_markets.is_empty() {
            ui.label(texts.loading);
            return;
        }
        // Sparkline candles for visible rows: DB cache first, then
        // queue the short ones (deduped, 8-concurrent pump).
        // Sparkline candles on demand (2.9.3): only the first
        // screen + around the selection, queue capped so the
        // full-market list never floods the HL rate limit;
        // background pump + 429 backoff in api.rs do the rest.
        let sel = self.list_sel;
        for (idx, item) in items.iter().enumerate() {
            if idx >= 24 && idx.abs_diff(sel) > 24 {
                continue;
            }
            if self.candle_queue.len() > 32 {
                break;
            }
            let coin = &item.market.coin;
            if !self.candles.contains_key(coin) {
                let cs = self.db.load_candles(coin, &self.tf.clone(), self.settings.points);
                if !cs.is_empty() {
                    self.candles.insert(coin.clone(), cs);
                }
            }
            let have = self.candles.get(coin).map(|c| c.len()).unwrap_or(0);
            if have < self.settings.points {
                self.queue_candles(coin, self.settings.points, false);
            }
        }
        let current_coin = self
            .pinned_focus_coin
            .clone()
            .or_else(|| self.markets.get(self.focus_idx).map(|m| m.coin.clone()));
        let reorder = self.list_watch_tab
            && !searching
            && self.settings.sort_mode == SortMode::Custom;
        let action = picker_rows(
            ui,
            pal,
            texts,
            &items,
            current_coin.as_deref(),
            Some(self.list_sel),
            self.list_scroll_to_sel,
            &self.settings.watchlist.clone(),
            self.settings.sort_mode,
            &self.candles,
            self.settings.points,
            &self.tf.clone(),
            reorder,
        );
        self.list_scroll_to_sel = false;
        let pick_scope = if self.list_watch_tab {
            Scope::Hl // watchlist/search picks: HL contains both dexes
        } else {
            self.top48_scope
        };
        self.handle_row_action(action, pick_scope);
    }

    /// K-Line page (sidebar #3, mini exchange): pure candles +
    /// red/green volume. Wheel over the chart changes the shown
    /// candle count 60..=180 (±1 per notch; Wall wheel differs since 2.9.7
    /// points); header −/+/reset and Up/Down tiers do the same.
    /// No line mode, no prev/next buttons (2.6); pause/resume for
    /// the Dock Loop lives in the header.
    fn ui_focus(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, texts: &i18n::T, _live: bool) {
        if self.markets.is_empty() {
            ui.label(texts.loading);
            return;
        }
        self.focus_idx = self.focus_idx.min(self.markets.len() - 1);
        let m = self.markets[self.focus_idx].clone();
        // Pure candle: always fetch the 300-candle long window on
        // demand (shown count is 60..180 of it) + 1d high/low.
        self.ensure_focus_candles(&m.coin.clone());
        self.request_daily(&m.coin);
        let empty: Vec<Candle> = Vec::new();
        let cs_all: Vec<Candle> = self
            .focus_candles
            .get(&m.coin)
            .filter(|c| !c.is_empty())
            .or_else(|| self.candles.get(&m.coin))
            .unwrap_or(&empty)
            .clone();
        let cs: &[Candle] = &cs_all;
        // Shown count is always clamped 60..=180.
        self.chart_view.visible = clamp_points(self.chart_view.visible);
        // Wheel over the chart area: ±1 shown candle per notch.
        let avail_rect = ui.available_rect_before_wrap();
        let pointer_over = ui
            .ctx()
            .input(|i| i.pointer.hover_pos())
            .map(|p| avail_rect.contains(p))
            .unwrap_or(false);
        if pointer_over {
            let raw_y = ui.ctx().input(|i| i.raw_scroll_delta.y);
            if raw_y != 0.0 {
                // Chart convention (2.9): wheel UP zooms in
                // (fewer shown candles), DOWN zooms out (more).
                // Wall points keep their own direction (up = +1
                // point, user-specified) — the two are defined
                // separately on purpose, see shortcuts panel.
                self.focus_wheel_accum_px += raw_y;
                let (shown, remainder) =
                    wheel_points(self.chart_view.visible, -self.focus_wheel_accum_px);
                self.focus_wheel_accum_px = -remainder;
                if shown != self.chart_view.visible {
                    self.chart_view.visible = shown;
                    self.chart_view.offset = 0;
                }
            }
        }
        let (vis_start, vis_end) = chart::visible_range(cs.len(), &self.chart_view);
        let vis_count = vis_end - vis_start;
        // Crosshair OHLCV readout (one line, reserved height).
        if let Some(idx) = self.hovered {
            if let Some(c) = cs.get(idx) {
                let when = chrono::DateTime::from_timestamp_millis(c.ts)
                    .map(|d| d.with_timezone(&chrono::Local).format("%m-%d %H:%M").to_string())
                    .unwrap_or_default();
                ui.label(
                    RichText::new(format!(
                        "{}  O {}  H {}  L {}  C {}  Vol {:.2}   ·   {} {} {}×{}",
                        when,
                        fmt_price(c.open),
                        fmt_price(c.high),
                        fmt_price(c.low),
                        fmt_price(c.close),
                        c.volume,
                        texts.showing,
                        vis_count,
                        vis_count,
                        self.tf
                    ))
                    .color(pal.muted)
                    .size(12.0),
                );
            } else {
                ui.label(RichText::new(" ").size(12.0));
            }
        } else {
            ui.label(
                RichText::new(format!(
                    "{} {} {}×{} · {}",
                    texts.showing, vis_count, vis_count, self.tf, texts.single_chart
                ))
                .color(pal.muted)
                .size(12.0),
            );
        }

        let avail = ui.available_size();
        // Bottom stats row removed (2.9.38): Price / 24h Change
        // / Volume / High-Low / Funding / OI already live in
        // the header; the chart now fills the full height.
        let chart_rect = Rect::from_min_size(
            ui.min_rect().min + Vec2::new(0.0, ui.cursor().top() - ui.min_rect().top()),
            Vec2::new(avail.x, avail.y.max(120.0)),
        );
        let mut view = self.chart_view;
        self.hovered = chart::draw_focus(
            ui,
            chart_rect,
            cs,
            self.settings.show_volume,
            pal,
            &mut view,
        );
        // draw_focus may reset on double-click (back to 100 shown).
        view.visible = clamp_points(view.visible);
        self.chart_view = view;

    }

    fn ui_settings(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, texts: &i18n::T) {
        let db_path = self.db.path.display().to_string();
        let rows = self.db.candle_count();
        let db_size = self.db.file_size();
        let old_points = self.settings.points;
        let old_scope = self.settings.default_scope;
        let old_tf = self.settings.default_tf.clone();
        // Draft + live preview (2.9.27): edits preview on the
        // page immediately (visual fields), Hold to confirm
        // saves everything, leaving unconfirmed reverts.
        if self.settings_draft.is_none() {
            self.settings_draft = Some(self.settings.clone());
            self.settings_backup = Some(self.settings.clone());
        }
        let applied = self.settings_backup.clone().unwrap_or_else(|| self.settings.clone());
        let draft = self.settings_draft.as_mut().unwrap();
        let (edited, confirmed, action) =
            settings_ui::draw(ui, &applied, draft, texts, &db_path, rows, db_size);
        if edited {
            let draft_now = self.settings_draft.clone().unwrap();
            self.settings.apply_preview_fields(&draft_now);
        }
        if confirmed && applied.page_draft_dirty(self.settings_draft.as_ref().unwrap()) {
            let draft = self.settings_draft.clone().unwrap();
            let draft = &draft;
            self.settings.apply_page_draft(draft);
            self.settings.save(&self.db);
            self.saved_at = Some(Instant::now());
            theme::apply(ctx, theme::resolve_dark(self.settings.theme), self.settings.accent_hue);
            // font size eases toward its target in update()
            // points change applies immediately: slice from DB / refetch
            if self.settings.points != old_points {
                let pts = self.settings.points;
                self.settings.points = old_points;
                self.set_points(pts);
            }
            // default scope/tf also switch the current view right away
            if self.settings.default_scope != old_scope {
                self.scope = self.settings.default_scope;
                self.on_scope_or_tf_changed();
            }
            if self.settings.default_tf != old_tf {
                self.tf = self.settings.default_tf.clone();
                self.on_scope_or_tf_changed();
            }
            self.settings_backup = Some(self.settings.clone());
        }
        match action {
            SettingsAction::ClearData => {
                self.db.clear_market_data();
                self.candles.clear();
                self.focus_candles.clear();
                self.focus_fetched_at.clear();
                self.focus_attempt_at.clear();
                self.candle_fetched_at.clear();
                self.status_msg = texts.cleared.to_string();
                self.last_meta_at = None;
            }
            SettingsAction::ExportCsv => self.export_csv(),
            SettingsAction::Back => {
                // switch_view reverts the unconfirmed preview.
                let target = self.settings_return_view;
                self.switch_view(target);
            }
            SettingsAction::None => {}
        }
    }
}


/// Open the coin's Hyperliquid trade page in the default browser.
fn open_hl_page(coin: &str) {
    let url = format!("https://app.hyperliquid.xyz/trade/{coin}");
    #[cfg(windows)]
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", &url])
        .spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(&url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(&url).spawn();
}

fn main() -> eframe::Result<()> {
    install_panic_hook();
    startup_log(&format!("start v{} pid={}", env!("CARGO_PKG_VERSION"), std::process::id()));
    update::cleanup_old(); // leftover .old exe from a self-update
    // Layout memory (2.8): restore last window rect from DB,
    // clamped into a visible range; env SIZE still wins.
    let (mut win_pos, mut win_size) = (None, [1440.0f32, 900.0f32]);
    if env_override("SIZE").is_none() {
        let db_path = env_override("DB")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(default_db_path);
        if let Ok(db) = Db::open(db_path) {
            let getf = |k: &str| {
                db.get_setting(k)
                    .and_then(|v| v.parse::<f32>().ok())
            };
            if let (Some(x), Some(y), Some(w), Some(h)) = (
                getf("layout_x"),
                getf("layout_y"),
                getf("layout_w"),
                getf("layout_h"),
            ) {
                let (x, y, w, h) = clamp_window(x, y, w, h);
                win_pos = Some([x, y]);
                win_size = [w, h];
            }
        }
    }
    // Minimum window size (2.8.1): below 980x640 the sidebar +
    // header + columns overlap, so the main window refuses to
    // shrink further. Mini mode lowers the floor while active
    // (toggle_mini); env SIZE/MINI preview overrides keep the
    // small floor so screenshots can use any size.
    let dev_size = env_override("SIZE").and_then(|v| {
        let (w, h) = v.split_once('x')?;
        Some([w.parse().ok()?, h.parse().ok()?])
    });
    let min_size = if dev_size.is_some() || env_override("MINI").as_deref() == Some("1") {
        [320.0, 200.0]
    } else {
        [MIN_WINDOW_W, MIN_WINDOW_H]
    };
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Hyperliquid Terminal")
        .with_decorations(false)
        .with_inner_size(dev_size.unwrap_or(win_size))
        .with_min_inner_size(min_size);
    if let Some(pos) = win_pos {
        viewport = viewport.with_position(pos);
    }
    let options = eframe::NativeOptions {
        renderer: if env_override("RENDERER").as_deref() == Some("glow") {
            eframe::Renderer::Glow
        } else {
            eframe::Renderer::Wgpu
        },
        viewport,
        ..Default::default()
    };
    RENDERER_GLOW.store(
        env_override("RENDERER").as_deref() == Some("glow"),
        std::sync::atomic::Ordering::Relaxed,
    );
    startup_log("run_native wgpu...");
    let result = eframe::run_native(
        "Hyperliquid Terminal",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    );
    match &result {
        Ok(()) => startup_log("run_native exited ok"),
        Err(e) => {
            RENDERER_GLOW.store(true, std::sync::atomic::Ordering::Relaxed);
            startup_log(&format!("run_native wgpu FAILED: {e}; retrying with glow"))
        }
    }
    if result.is_err() && env_override("RENDERER").is_none() {
        // GPU/driver init failure must not be a silent no-start:
        // retry once on the OpenGL (glow) renderer.
        let mut viewport2 = egui::ViewportBuilder::default()
            .with_title("Hyperliquid Terminal")
        .with_decorations(false)
            .with_inner_size(dev_size.unwrap_or(win_size))
            .with_min_inner_size(min_size);
        if let Some(pos) = win_pos {
            viewport2 = viewport2.with_position(pos);
        }
        let options2 = eframe::NativeOptions {
            renderer: eframe::Renderer::Glow,
            viewport: viewport2,
            ..Default::default()
        };
        let result2 = eframe::run_native(
            "Hyperliquid Terminal",
            options2,
            Box::new(|cc| Ok(Box::new(App::new(cc)))),
        );
        match &result2 {
            Ok(()) => startup_log("run_native glow exited ok"),
            Err(e) => startup_log(&format!("run_native glow FAILED: {e}")),
        }
        return result2;
    }
    result
}
