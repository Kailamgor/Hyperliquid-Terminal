#![cfg_attr(windows, windows_subsystem = "windows")]

//! Hyperliquid Terminal 2.10.3 — Wall / List / Single modes,
//! watchlist, full-market search, sorting, funding/OI, mini mode,
//! layout memory, RPG keyboard loop. (Formerly HLWall.)
//! Pure Rust: egui + eframe (wgpu GPU renderer), rusqlite (bundled SQLite),
//! ureq -> Hyperliquid public read-only API. Single exe, no runtime install.

mod actions;
mod anim;
mod app_new;
mod data;
mod dock;
mod frame;
mod header;
mod list_ui;
mod overlays;
mod picker;
mod ripple_ui;
mod settings_page;
mod sidebar;
mod single_ui;
mod util;
mod wall_ui;
mod ws;
mod window;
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
    clamp_window, cycle_tf, hold_frac, HOLD_TOGGLE_SECS, ease_out_cubic, cycle_tf_wrap, dock_anchor_phys, dock_anchor_pos_exact, maximize_action, MaximizeAction, dock_window_indices, pick_dock_monitor, mini_next_idx, MINI_POOL, DOCK_W, DOCK_H, lerp_rect, prefetch_frac, effective_grid, fmt_pct, fmt_price, fmt_usd, esc_action, grid_capacity, list_columns, EscAction, FocusZone, Panel,
    MIN_WINDOW_H, MIN_WINDOW_W, sidebar_bottom_reserve, SIDEBAR_STATUS_ROW_H,
    classify_first_letter, classify_tab, move_sidebar_item, move_wall_cursor, move_watchlist, wall_selection_alpha, CheckingMotion,
    rank_delta, rank_label, rank_move, rank_move_emphasised, RankMove,
    rank_baseline_label, rank_baseline_pick, rank_trigger_active,
    rank_trigger_record, rank_trigger_serialize, wall_badge_triggered,
    RANK_HISTORY_KEEP_MS,
    wall_badge_selected, wall_page_clamp, wall_page_count, wall_page_range,
    wall_page_range_label, wall_page_step,
    resolve_pending_letter, search_markets, secs_to_next_funding, sort_items, tf_millis,
    LetterKeyOutcome, PendingLetterOutcome,
    sidebar_focus_allows, tab_cycle_page, tab_step_page, wheel_steps, dock_wheel_coin_steps,
    firework_fade, fx_clear_repaint_needed, TabPage, classify_esc,
    tooltip_suppressed, picker_hover_release, picker_top_y,
    EscGesture, SidebarItem, TabGesture,
    toggle_watchlist, window_change_pct, candle_priority, rate_429_penalty, fit_label, auto_scroll_wheel_on, Candle, GridMode, Market, Scope,
    candle_request_weight, candle_budget_refill_per_sec, incremental_fetch_points,
    history_fetch_points, merge_candles, VISIBLE_CANDLE_CONCURRENCY,
    VISIBLE_CANDLE_START_MS,
    TOTAL_CANDLE_CONCURRENCY, CANDLE_BUDGET_CAPACITY, CANDLE_BUDGET_INITIAL,
    CANDLE_BUDGET_DEFICIT_FLOOR,
    visible_dispatch_affordable,
    history_dispatch_affordable_reserve, db_slow_params,
    dispatch_start_allowance, wall_candle_rest_needed,
    history_fresh_window_ms_slow, prefetch_eta_secs_slow,
    candle_window_points, db_background_collects_tf, db_stores_candle_tf,
    bg_collects_rank_tf, bg_collect_sets, history_lane_band,
    DB_BACKGROUND_TF, DB_BACKGROUND_1M_TF, ONE_MINUTE_VISIBLE_POINTS,
    SortMode, TickerItem, TIMEFRAMES,
    apply_ctx_tick, live_rank_order, move_1m_pct, ws_data_stale, ws_db_flush_due,
    market_selector_counts, market_selector_index,
    funding_ranking, funding_payer, funding_rates, oi_notional,
    oi_session_change, push_oi_sample,
    ripple_amplitude_ranks, ripple_change_pct, ripple_direction,
    ripple_display_order, ripple_pool, ripple_raffle_pick,
    ripple_raffle_weight, ripple_ref_close, ripple_resonance, ripple_top_by_weight,
    ripple_volatility, click_intent, fmt_vol_share, vol_share_pct,
    ripple_effective_scope,
    ripple_ref_from_candles, ripple_alarm, ripple_alarm_select,
    ripple_spark_choice, ripple_spark_label, ripple_spark_with_live,
    ripple_minute_changes, ripple_per_bar_changes, ripple_top_tier,
    ripple_card_blocks, ripple_cell_layout, ripple_expanded_card_place,
    ripple_expand_decision, ripple_raffle_progress, ripple_alarm_pulse,
    ripple_event_orb_agitation, ripple_event_orb_center, ripple_event_orb_state,
    RIPPLE_BLOCK_DWELL_MS, OrbState,
    RippleSparkKind, RippleTopTier,
    wall_light_ripple, RippleAlarm, RippleAlarmGate, RippleAlarmKind,
    WallLightGate, RippleTier,
    ALARM_MAX_SOURCES, ALARM_RIPPLE_MS, WALL_LIGHT_MAX_SOURCES,
    WALL_LIGHT_RIPPLE_MS,
    RippleDir, RippleSort, Vol7, Vol7Kind,
    RIPPLE_HORIZONS_MIN,
};
use hyperliquid_terminal::settings::{
    CLOCK_FONT_PT, clamp_points, cycle_points, points_key_step, wall_wheel_points, wheel_points, AccentColor, FontSize, Lang, Settings, ThemeMode,
};
use settings_ui::SettingsAction;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(PartialEq, Clone, Copy)]
pub(crate) enum View {
    Wall,
    // Grid Ripple (2.10.51): tab 2, Wall-configured
    // volatility-opportunity grid (7-day-volume top 100
    // in scope, 5m/15m/1h/4h changes + amplitude ranks).
    Ripple,
    Focus,
    List,
    // Data + Smart Money pages removed 2.10.50
    // (Yip: 數據 聰明錢 移除). Stored layout "data" /
    // "smart" restores fall back to Wall.
    Settings,
}

pub(crate) const ANIM_BASE_SECS: f32 = 0.34;
pub(crate) static RENDERER_GLOW: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

use util::*;
use picker::{picker_rows, RowAction};
use sidebar::{draw_mode_toggle, nav_item, quiet_button, theme_icon_button};

pub(crate) struct App {
    pub(crate) db: Db,
    pub(crate) settings: Settings,
    pub(crate) view: View,
    pub(crate) scope: Scope,
    pub(crate) tf: String,
    pub(crate) markets: Vec<Market>,
    /// Wall batch per coin (settings.points candles).
    pub(crate) candles: HashMap<String, Vec<Candle>>,
    /// Single Chart long window per coin (300), fetched ONLY in candle
    /// mode — line mode reuses the wall batch and never fetches this.
    pub(crate) focus_candles: HashMap<String, Vec<Candle>>,
    /// WS candle push (2.10.12): generation + subscribed
    /// (coin, tf); bump gen to stop the old thread.
    pub(crate) ws_gen: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// (coin, tf) Single candle subscription.
    pub(crate) ws_sub: Option<(String, String)>,
    /// WS trunk (2.10.35): one always-on HL connection
    /// (allMids + activeAssetCtx for the Wall Top-24)
    /// feeding every render surface; control channel
    /// carries the desired ctx coin set when the Wall
    /// ranking changes. Render-first: ticks apply to the
    /// in-memory markets/candles immediately, DB writes
    /// batch behind (dirty last-candles flushed to the
    /// writer thread every 5s, markets snapshot 60s).
    pub(crate) ws_trunk_gen: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// Control channel carries (visible coins, TF): the
    /// trunk subscribes activeAssetCtx + candle for
    /// exactly that set (2.10.48), following page flips
    /// and TF switches, never the whole market.
    pub(crate) ws_trunk_ctl: Option<std::sync::mpsc::Sender<(Vec<String>, String)>>,
    pub(crate) ws_trunk_coins: Vec<String>,
    pub(crate) ws_trunk_tf: String,
    /// Coin -> last WS candle push instant (current TF
    /// only; cleared on TF switch). Drives the REST
    /// refresh skip: push covers the forming bar, REST
    /// only heals history gaps (2.10.48).
    pub(crate) ws_candle_at: HashMap<String, Instant>,
    pub(crate) ws_trunk_live: bool,
    pub(crate) ws_trunk_last_at: Option<Instant>,
    pub(crate) ws_price_hist: HashMap<String, std::collections::VecDeque<(i64, f64)>>,
    /// Dirty WS candles keyed by coin, tagged with
    /// their TF (2.10.48: a TF switch before the 5s
    /// flush must not file a bar under the new TF).
    pub(crate) ws_dirty_candles: HashMap<String, (String, Candle)>,
    pub(crate) ws_db_flush_at: Option<Instant>,
    pub(crate) ws_rerank_at: Option<Instant>,
    pub(crate) ws_markets_save_at: Option<Instant>,
    /// Single header funding + OI card (2.10.50):
    /// click-to-open detail (current coin first, then
    /// the funding ranking); OI session samples per
    /// coin from the meta trunk (zero extra fetch),
    /// capped, honest window label.
    pub(crate) funding_card_open: bool,
    pub(crate) funding_card_anchor: Option<Rect>,
    pub(crate) oi_samples: HashMap<String, std::collections::VecDeque<(i64, f64)>>,
    pub(crate) focus_fetched_at: HashMap<String, Instant>,
    pub(crate) focus_attempt_at: HashMap<String, Instant>,
    pub(crate) daily_hl: HashMap<String, (f64, f64)>,
    pub(crate) focus_idx: usize,
    pub(crate) chart_view: chart::ViewState,
    pub(crate) hovered: Option<usize>,
    // async data plumbing
    pub(crate) tx: Sender<Msg>,
    pub(crate) rx: Receiver<Msg>,
    pub(crate) gen: u64,
    pub(crate) meta_in_flight: bool,
    pub(crate) candle_in_flight: usize,
    /// Split in-flight counts (2.9.36): visible may fly
    /// 12-wide, background history 3-wide, 12 total.
    pub(crate) visible_in_flight: usize,
    pub(crate) history_in_flight: usize,
    /// Rate-limit pacing: last request start per lane, global
    /// 429 cooldown deadline + consecutive streak, and the
    /// weight token budget. Shared-IP guarantee (2.10.45,
    /// "排隊到16"): all REST lanes queue under 16
    /// weight/sec total, leaving 240/min for HL web/app
    /// on the same PC. Visible keeps priority + bounded
    /// overdraft then queues; history / 1m spend
    /// surplus above the reserve only.
    pub(crate) last_visible_start: Option<Instant>,
    pub(crate) last_history_start: Option<Instant>,
    pub(crate) rate_cooldown_until: Option<Instant>,
    pub(crate) rate_fail_streak: u32,
    pub(crate) rate_tokens: f64,
    pub(crate) rate_tokens_at: Instant,
    pub(crate) candle_queue: Vec<CandleReq>,
    pub(crate) candle_queued: HashSet<String>,
    pub(crate) candle_fetched_at: HashMap<String, Instant>,
    pub(crate) last_meta_at: Option<Instant>,
    pub(crate) last_meta_ok: Option<Instant>,
    pub(crate) last_switch: Instant,
    pub(crate) status_msg: String,
    pub(crate) applied_on_top: bool,
    pub(crate) frames: u64,
    pub(crate) frame_ms_ema: f32,
    pub(crate) frame_ms_peak: f32,
    pub(crate) last_single_visible: usize,
    pub(crate) poll_backlog: bool,
    /// Cold-start stage log latch (2.10.49): first
    /// moment the visible Wall page has candles for
    /// every cell (cache or REST), logged once.
    pub(crate) wall_complete_logged: bool,
    pub(crate) saved_at: Option<Instant>,
    /// Settings-page draft (2.9.17): staged edits, applied
    /// only on Hold to confirm; leaving the page discards it.
    pub(crate) settings_draft: Option<Settings>,
    /// Confirmed settings snapshot while the settings page is
    /// open (2.9.27 live preview): draft visual fields preview
    /// in `settings` immediately; leaving unconfirmed reverts
    /// from this backup, Hold to confirm saves + refreshes it.
    pub(crate) settings_backup: Option<Settings>,
    /// Page to return to from Settings via hold-Back (2.9.28):
    /// wherever Settings was entered from; Wall at startup.
    pub(crate) settings_return_view: View,
    /// Settings lock (2.10.1): leaving Settings requires the
    /// hold-Back button, which arms this one-shot exit; Tab,
    /// F-keys, Esc and sidebar buttons are sealed inside.
    pub(crate) settings_exit_armed: bool,
    /// Hold-Tab return popup in Settings (2.10.1): left
    /// 返回 is the default selection, right 留低 stays;
    /// Left/Right select, Enter confirms, Esc stays.
    pub(crate) settings_return_popup: bool,
    pub(crate) settings_return_sel_right: bool,
    /// Destination confirmed from the return popup (2.10.3):
    /// the page the leave attempt aimed at (sidebar item,
    /// Tab next page, F1-F3), or the entry page for Back /
    /// Tab / F5 / wheel attempts with no other target.
    pub(crate) settings_return_target: View,
    /// Same popup, Restore flavour (2.10.3): confirming
    /// discards the draft instead of leaving the page.
    pub(crate) settings_popup_restore: bool,
    /// 2.10.5 fx: sidebar shared-indicator animated Y
    /// (None until first frame), Dock price-flash state.
    pub(crate) fx_nav_y: Option<f32>,
    pub(crate) fx_price_coin: String,
    pub(crate) fx_price_val: f64,
    pub(crate) fx_price_flash_at: Option<Instant>,
    pub(crate) fx_price_flash_up: bool,
    /// Synchronised crosshair/pill time (2.10.8): hovering
    /// any chart (Wall cell, Dock 1/4/8, List sparkline,
    /// Single) sets this candle timestamp; every other
    /// chart draws its same-time dashed line + pill.
    pub(crate) pill_sync_ts: Option<i64>,
    /// Settings scroll smoothness (2.10.11): repaint at
    /// display rate until this instant after wheel input,
    /// so egui smooth-scroll deltas are not lumped into
    /// the 33ms ticker / 250ms idle repaint cadence.
    pub(crate) settings_scroll_until: Option<Instant>,
    /// Smooth rendering gate (2.10.20): after a user action
    /// the state/data apply immediately, but display-rate
    /// smooth rendering (ticker tape / settings scroll)
    /// only starts 300ms later, so rapid actions coalesce
    /// instead of fighting the animation repaint loop.
    /// None = smooth rendering already running.
    pub(crate) smooth_render_at: Option<Instant>,
    /// Last theme/accent pushed into egui visuals, so preview
    /// and revert both re-apply without explicit call sites.
    pub(crate) applied_visuals: Option<(bool, i64)>,
    pub(crate) applied_font_scale: f32,
    pub(crate) candle_in_flight_set: HashSet<String>,
    pub(crate) screenshot_path: Option<String>,
    pub(crate) screenshot_sent: bool,
    // ticker tape (top scrolling bar, 3 markets combined, top 48)
    pub(crate) ticker: Vec<TickerItem>,
    pub(crate) ticker_offset: f32,
    pub(crate) ticker_hovered: bool,
    /// Ticker signals (2.10.12): snapshots (ts_ms, coin ->
    /// (volume rank, price)) for ~1m rank-move / price-move.
    pub(crate) ticker_hist: std::collections::VecDeque<(i64, HashMap<String, (usize, f64)>)>,
    /// coin -> (rank delta vs ~1m ago, 1m price move %).
    /// Rank delta feeds the ticker tape / hover card and
    /// the List page "1m順位" column (2.10.38) -- its
    /// label says 1m and means it. The Wall corner bubble
    /// left this trunk in 2.10.43 (below): a "24h" label
    /// over a 1-minute delta only ever read flat. The
    /// move feeds the Wall 1m% text + anomaly glow frame
    /// and the ticker anomaly frame.
    pub(crate) ticker_signals: HashMap<String, (i32, f32)>,
    /// Wall bubble rank history (2.10.43): full-market
    /// combined-rank snapshots (ts_ms, coin -> rank),
    /// sampled every 5 minutes from the same meta payload
    /// (zero extra fetch), persisted in DB rank_history
    /// and kept 26h across restarts.
    pub(crate) rank_history: std::collections::VecDeque<(i64, HashMap<String, usize>)>,
    /// coin -> rank delta vs the long-window baseline
    /// (closest to 24h ago; oldest >=10m snapshot while
    /// history builds). Every rank, not just Top 48.
    pub(crate) rank_deltas: HashMap<String, i32>,
    /// True baseline age label for the bubble ("10m" ..
    /// "24h"); "24h" while no baseline exists yet.
    pub(crate) rank_baseline_label: String,
    /// Previous meta full-market ranks, for the bubble's
    /// 15-minute change trigger.
    pub(crate) rank_prev: HashMap<String, usize>,
    /// Wall rank-bubble 15-minute triggers (2.10.40):
    /// coin -> triggered-at ms, persisted in the settings
    /// kv ("wall_rank_trigger_15m") with throttled writes.
    pub(crate) rank_triggers: HashMap<String, i64>,
    pub(crate) rank_trigger_saved_at: Option<Instant>,
    /// Background SQLite writer: candle upserts (incl. 5000-row
    /// history) and every periodic UI write (layout,
    /// markets snapshot, rank snapshot/triggers, 2.10.49)
    /// never block the UI thread.
    pub(crate) db_writer: Sender<DbWrite>,
    /// Background DB maintenance (2.10.50): shared
    /// status/cap + command channel to the maintenance
    /// thread (prune + size-cap slim + clear). The UI
    /// never deletes/vacuums inline.
    pub(crate) db_maint: std::sync::Arc<DbMaintShared>,
    pub(crate) db_maint_tx: Sender<DbMaintCmd>,
    /// Last clear_done_seq the UI has applied (memory
    /// caches dropped + refetch kicked).
    pub(crate) db_clear_seen_seq: u64,
    /// Settings-page DB stats cache (2.10.50):
    /// candle_count() is a full index scan on a mature
    /// DB -- it used to run every settings frame.
    /// Refresh at most once a second.
    pub(crate) db_stats_cache: Option<(Instant, i64, u64)>,
    pub(crate) pending_focus_coin: Option<String>,
    // wall grid paging (G cycles 24 -> 1 -> 2x2 -> 2x4)
    pub(crate) grid_page: usize,
    /// What fits the current window (auto 24/8/4/1 with hysteresis);
    /// effective grid = min(manual preference, capacity).
    pub(crate) grid_capacity_mode: GridMode,
    pub(crate) page_started: Instant,
    pub(crate) wall_paused: bool,
    // background DB collection (tiered: 1m top-48, then 5m top-100, 2.10.47)
    /// Wall shows the watchlist pool instead of the Top-24
    /// ranking (Wall key 4, 2.9.7).
    pub(crate) wall_watch: bool,
    pub(crate) history_queue: Vec<CandleReq>,
    pub(crate) history_queued: HashSet<String>,
    // Top-48 picker + pinned focus coin (picked from Top48/ticker,
    // may sit outside the Top-24 ranking; survives meta refreshes)
    pub(crate) top48_query: String,
    pub(crate) top48_wanted: bool,
    /// Per-market Top-48 lists (HL/Crypto/xyz) for the coin picker.
    pub(crate) top48_lists: [Vec<TickerItem>; 3],
    /// Full universe (both dexes) for cross-market search (2.7),
    /// from the same meta payload — search never refetches.
    pub(crate) all_markets: Vec<TickerItem>,
    /// Which market the List page is showing.
    pub(crate) top48_scope: Scope,
    /// List page tab: false = market Top-48, true = watchlist.
    pub(crate) list_watch_tab: bool,
    /// Exchange-style coin picker dropdown (None = closed).
    pub(crate) picker_open: Option<Scope>,
    pub(crate) picker_watch: bool,
    pub(crate) picker_query: String,
    /// Highlighted row in the filtered picker list (Up/Down move,
    /// clamped at both ends; Enter opens it).
    pub(crate) picker_sel: usize,
    pub(crate) picker_scroll_to_sel: bool,
    /// K-Line wheel accumulator (shown candles ±1 per notch).
    pub(crate) focus_wheel_accum_px: f32,
    /// Side-wheel accumulator for header zones (zone id, raw px).
    pub(crate) toolbar_wheel: (u8, f32),
    pub(crate) pinned_focus_coin: Option<String>,
    // Wall wheel fine-tune: accumulated raw scroll px + debounced
    // candle fetch after the points value settles
    pub(crate) wheel_accum_px: f32,
    pub(crate) points_fetch_due: Option<Instant>,
    pub(crate) backfill_started: bool,
    /// Backfill waits until the first screen is fully loaded (+delay)
    /// so it never competes with visible data for bandwidth.
    pub(crate) backfill_due: Option<Instant>,
    // 2.8: mini mode, reconnect, layout
    pub(crate) mini: bool,
    pub(crate) meta_fail_count: u32,
    pub(crate) next_retry_at: Option<Instant>,
    pub(crate) layout_saved_at: Instant,
    pub(crate) last_layout: String,
    // 2.9 RPG focus loop: None = legacy keys only; Tab activates.
    pub(crate) focus_zone: Option<FocusZone>,
    pub(crate) sidebar_sel: usize,
    pub(crate) wall_cursor: usize,
    /// Last mouse input over the Wall / last key press
    /// (2.10.24): the Wall selection frame only shows
    /// while input is recent; still mouse + no keys =
    /// no frame. None = no such input yet this session.
    pub(crate) wall_mouse_input_at: Option<Instant>,
    pub(crate) wall_key_input_at: Option<Instant>,
    pub(crate) wall_cols: usize,
    pub(crate) list_sel: usize,
    /// Coins on screen in List/picker this frame (2.10.12):
    /// pump priority band 1, so scrolled-to rows load first.
    pub(crate) list_visible_coins: Vec<String>,
    /// Last frame's zone rects (Sidebar/Market/TF/PointsGrid/Main)
    /// for the breathing focus frame.
    pub(crate) zone_rects: [Option<Rect>; 5],
    pub(crate) sidebar_item_rects: Vec<Rect>,
    /// When the current floating panel opened (click-outside
    /// close ignores the opening click itself).
    pub(crate) panel_opened_at: Instant,
    pub(crate) picker_rect: Option<Rect>,
    // 2.9.1 long-press Tab cheatsheet + sidebar drag reorder
    pub(crate) tab_down_at: Option<Instant>,
    pub(crate) tab_shift: bool,
    pub(crate) cheatsheet: bool,
    pub(crate) sidebar_drag: Option<usize>,
    pub(crate) last_esc_at: Option<Instant>,
    /// Long-press Esc (2.9.3): when Esc went down, and whether
    /// the long-press (open Settings) already fired this hold.
    pub(crate) esc_down_at: Option<Instant>,
    pub(crate) esc_long_fired: bool,
    /// A real text input (picker / list search) held egui focus
    /// last frame. Everything else is focus-locked (2.9.3) so
    /// egui's native Tab/arrow widget cycling cannot collide
    /// with the app shortcuts.
    pub(crate) text_input_focused: bool,
    /// Function letter waiting out the 280ms search window
    /// (2.9.2): (letter, shift held, pressed at).
    pub(crate) pending_letter: Option<(char, bool, Instant)>,
    pub(crate) list_scroll_to_sel: bool,
    // 2.9.4 DB predictive prefetch progress: real done/total of
    // history-queue work enqueued this session (never a fake
    // 100% while items are still queued).
    pub(crate) prefetch_total: usize,
    pub(crate) prefetch_done: usize,
    /// Coins awaiting daily high/low via the unified history
    /// queue (2.9.48; was a direct fetch bypassing budget/DB).
    pub(crate) daily_pending: HashSet<String>,
    pub(crate) last_prefetch_at: Option<Instant>,
    /// Last tiered off-screen collection scan (1m top-48 + 5m top-100)
    /// (2.10.47); re-scans at most every 5 minutes.
    pub(crate) last_1m_collect_at: Option<Instant>,
    pub(crate) mini_snapshot: Option<MiniSnapshot>,
    /// 2.9.15 mini carousel: last auto/manual coin switch.
    pub(crate) mini_cycle_at: Instant,
    pub(crate) mini_wheel_accum: f32,
    /// Dock market (2.9.34): HL/Crypto/xyz Top-48 pool the
    /// Dock carousel runs over; top-right button switches.
    pub(crate) dock_scope: Scope,
    /// Dock chart grid (2.10.7): 1 / 4 / 8 mini charts.
    pub(crate) dock_grid: usize,
    /// Dock carousel start/stop (2.10.7), default on.
    pub(crate) dock_carousel_on: bool,
    /// 2.9.23 mini/max shrink-grow window animation in flight.
    pub(crate) win_anim: Option<WinAnim>,
    /// Start-maximized pending its first frame (2.10.65):
    /// sends Maximized(true) in place, current monitor.
    pub(crate) startup_maximize: bool,
    /// Sidebar Mini/Max toggle row rect (window coords, last
    /// frame): the mini window aligns its own toggle row here.
    pub(crate) sidebar_toggle_rect: Option<Rect>,
    pub(crate) version_rect: Option<Rect>,
    /// Version hold-to-check (2.9.48).
    pub(crate) version_hold_at: Option<Instant>,
    pub(crate) version_hold_fired: bool,
    /// Hold release pop (2.10.62): when the hold fired /
    /// was let go early + the fraction at that moment,
    /// driving the spring-back pulse (no progress fill).
    pub(crate) version_hold_release: Option<(Instant, f32)>,
    /// 2.9.23 hold-to-toggle: when the current hold started,
    /// source (1 = Space key, 2 = mouse on toggle), and whether
    /// it already fired (one toggle per hold).
    pub(crate) hold_toggle_at: Option<Instant>,
    pub(crate) hold_toggle_source: u8,
    pub(crate) hold_toggle_fired: bool,
    pub(crate) hold_toggle_release: Option<(Instant, f32)>,
    pub(crate) update_state: UpdateState,
    /// Completion firework (2.9.40): started + centre point.
    pub(crate) firework: Option<(Instant, Rect)>,
    /// Checking wave minimum duration (2.10.0): random
    /// 2.0-3.0s per check; result held until it elapses.
    pub(crate) check_started: Option<Instant>,
    pub(crate) check_min_secs: f32,
    /// Checking motion (2.10.30 ramp; orb removed
    /// 2.10.62 -- it lives on the ripple event card):
    /// slow-to-fast agitation driving wave / flowing
    /// beam (integrated phases); reset per check.
    pub(crate) check_motion: CheckingMotion,
    pub(crate) pending_update: Option<Result<Release, String>>,
    /// True once this Dock entry has been corrected onto
    /// the anchor spot (2.9.44); reset on every toggle.
    pub(crate) dock_landed: bool,
    /// Landing correction attempts this Dock entry (2.10.2):
    /// pin_dock keeps correcting until size+position verify
    /// on the anchor, capped so an OS clamp cannot loop.
    pub(crate) dock_pin_tries: u8,
    /// 2.9.24 header dropdown list: kind (1 market, 2 TF,
    /// 3 points/candles, 4 grid, 25 sort) + anchor button rect.
    /// Click opens the list to pick from; hover wheel unchanged.
    pub(crate) header_menu: Option<u8>,
    pub(crate) header_menu_anchor: Option<Rect>,
    /// Measured universal-header panel bottom (2.10.30):
    /// the coin picker opens below it in the main area,
    /// never covering Market/TF. 0 before first frame.
    pub(crate) header_bottom_y: f32,
    /// Picker hover-release arming (2.10.30): true once
    /// the pointer has been inside the open picker;
    /// moving out then releases/closes it.
    pub(crate) picker_hover_armed: bool,
    /// Grid Ripple (2.10.51) page state: pool rows from
    /// the background DB job (7-day volume + horizon
    /// reference closes), display sort, 24-per-page
    /// paging like the Wall, keyboard cursor (pool
    /// index), and the 5s volatility-weighted raffle.
    pub(crate) ripple_rows: Vec<ripple_ui::RippleRow>,
    pub(crate) ripple_sort: RippleSort,
    pub(crate) ripple_page: usize,
    pub(crate) ripple_cursor: usize,
    pub(crate) ripple_cols: usize,
    pub(crate) ripple_raffle: Option<(String, Instant)>,
    pub(crate) ripple_loading: bool,
    pub(crate) ripple_loaded_key: String,
    pub(crate) ripple_refresh_at: Option<Instant>,
    pub(crate) ripple_rx: Option<Receiver<(String, Vec<ripple_ui::RippleRow>)>>,
    /// Grid Ripple alarms (2.10.53): cooldown gate, the
    /// rippling sources, the latest alert for the card,
    /// 1s evaluation throttle, and the unseen count for
    /// the sidebar badge when an alarm fires off-page.
    pub(crate) ripple_alarm_gate: RippleAlarmGate,
    pub(crate) ripple_alarms: Vec<ripple_ui::ActiveRippleAlarm>,
    pub(crate) ripple_last_alarm: Option<ripple_ui::ActiveRippleAlarm>,
    pub(crate) ripple_alarm_check_at: Option<Instant>,
    pub(crate) ripple_alarm_unseen: usize,
    /// Collapsed card blocks (2.10.61; header row
    /// 2.10.66): the event / detail / alarm cards shrink
    /// to three blocks at the header's right side and
    /// expand only while their block (or the expanded
    /// card) is hovered. The detail coin follows the
    /// last event -- hovering a new cell, or selecting
    /// a coin (click / arrows / card jump) -- so it
    /// never sits stale on an old coin while the mouse
    /// or the selection has moved on; before either,
    /// it falls back to the selected (cursor) coin.
    pub(crate) ripple_detail_coin: Option<String>,
    /// Coin under the pointer last frame (2.10.66):
    /// hover only re-points Detail when the hovered
    /// coin CHANGES, so a resting mouse does not fight
    /// a keyboard selection, and moving from a cell to
    /// the Detail block keeps the cell's coin.
    pub(crate) ripple_hover_coin: Option<String>,
    /// Header free-right rect the three blocks live in
    /// (2.10.66), measured by ui_header each frame
    /// (row 2 right side wide; own row narrow). None
    /// before the first header / off the Ripple page.
    pub(crate) ripple_blocks_anchor: Option<Rect>,
    /// Which card is expanded (0 event / 1 detail /
    /// 2 alarm) and its rect including the 6px hover
    /// bridge under the block row, as last drawn: the
    /// pointer travelling from block to card keeps it
    /// open, and the cell underneath never acts.
    pub(crate) ripple_expanded_card: Option<(u8, egui::Rect)>,
    /// Block hover dwell candidate (2.10.62): block
    /// kind + since when hovered; expands only after
    /// RIPPLE_BLOCK_DWELL_MS so sweeps never flash.
    pub(crate) ripple_block_candidate: Option<(u8, Instant)>,
    /// Expanded card entrance start (2.10.62): kind +
    /// when it expanded, for the 180ms fade/slide-in.
    /// Collapse is instant (no ghost card over data).
    pub(crate) ripple_card_open: Option<(u8, Instant)>,
    /// Event-block orb phase (2.10.63): integrated
    /// frame by frame (phase += speed * dt) while the
    /// blocks are visible, so pace changes between
    /// draws never make the orb jump; last-frame stamp
    /// for dt. Reset when the blocks hide.
    pub(crate) ripple_orb_phase: f32,
    pub(crate) ripple_orb_last: Option<Instant>,
    /// Wall 1m light ripples (2.10.53): cooldown gate +
    /// currently rippling cells. No alert card, ever.
    pub(crate) wall_light_gate: WallLightGate,
    pub(crate) wall_light_ripples: Vec<wall_ui::ActiveWallLight>,
}


pub(crate) fn load_cjk_font(ctx: &egui::Context) {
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


pub(crate) fn open_hl_page(coin: &str) {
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

pub(crate) fn main() -> eframe::Result<()> {
    let _ = process_start();
    install_panic_hook();
    startup_log(&format!("start v{} pid={}", env!("CARGO_PKG_VERSION"), std::process::id()));
    spawn_watchdog();
    update::cleanup_old(); // leftover .old exe from a self-update
    // Layout memory (2.8): restore last window rect from DB,
    // clamped into a visible range; env SIZE still wins.
    // Bounded (2.10.49): Db::open busy_timeout caps this
    // pre-window stage at ~2s even if a previous
    // instance still holds the write lock, and failure
    // just means the default rect -- never a hang.
    let (mut win_pos, mut win_size) = (None, [1440.0f32, 900.0f32]);
    // Scope guess for the cold-start meta prefetch
    // (2.10.49): same resolution App::new uses
    // (layout_scope, else default_scope, else HL).
    let mut scope_guess = Scope::Hl;
    let mut startup_db: Option<Db> = None;
    {
        let db_path = env_override("DB")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(default_db_path);
        match Db::open(db_path.clone()) {
            Ok(db) => {
            scope_guess = db
                .get_setting("layout_scope")
                .or_else(|| db.get_setting("default_scope"))
                .map(|v| Scope::from_key(&v))
                .unwrap_or(Scope::Hl);
            if env_override("SIZE").is_none() {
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
                // NaN guard (2.10.49): a corrupt layout
                // value parses as NaN and clamp passes it
                // through; a NaN viewport can wedge
                // window creation. Finite or default.
                if x.is_finite() && y.is_finite() && w.is_finite() && h.is_finite() {
                    win_pos = Some([x, y]);
                    win_size = [w, h];
                }
            }
            }
            startup_log(&format!(
                "layout stage done: pos={:?} size={:?} scope={}",
                win_pos, win_size, scope_guess.key()
            ));
            // Keep the connection for App::new (2.10.49):
            // closing it here checkpointed the WAL on
            // the pre-window UI thread and App::new paid
            // a second open.
            startup_db = Some(db);
            }
            Err(e) => startup_log(&format!(
                "layout db open FAILED ({e}) at {}; default rect",
                db_path.display()
            )),
        }
    }
    // Cold-start prefetch (2.10.49): first meta fetch +
    // WS trunk connect start NOW, overlapping wgpu init
    // in run_native instead of serialising behind it.
    // Same requests, same weight budget -- only earlier.
    // Offline previews skip it so shots stay frozen.
    let prefetch: std::sync::Arc<std::sync::Mutex<Option<StartupBundle>>> =
        std::sync::Arc::new(std::sync::Mutex::new(Some(StartupBundle {
            db: startup_db,
            prefetch: None,
        })));
    if env_override("SHOT_OFFLINE").as_deref() != Some("1") {
        let (tx, rx) = channel::<Msg>();
        let (ctl_tx, ctl_rx) = channel::<(Vec<String>, String)>();
        let trunk_gen = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(1));
        ws::spawn_trunk(tx.clone(), trunk_gen.clone(), 1, ctl_rx);
        {
            let txm = tx.clone();
            let scope = scope_guess;
            std::thread::spawn(move || {
                let result = api::fetch_ranking_and_ticker(scope, true);
                let _ = txm.send(Msg::Meta { gen: 1, scope, result });
            });
        }
        startup_log(&format!(
            "cold prefetch spawned: meta scope={} + ws trunk",
            scope_guess.key()
        ));
        if let Ok(mut slot) = prefetch.lock() {
            if let Some(bundle) = slot.as_mut() {
                bundle.prefetch = Some(Prefetch {
                    tx,
                    rx,
                    scope: scope_guess,
                    ws_trunk_ctl: ctl_tx,
                    ws_trunk_gen: trunk_gen,
                });
            }
        }
    }
    // Minimum window size (2.8.1): below 980x640 the sidebar +
    // header + columns overlap, so the main window refuses to
    // shrink further. Env SIZE preview override keeps the
    // small floor so screenshots can use any size. (Dock mode
    // removed 2.10.65: HLTERMINAL_MINI no longer does anything.)
    let dev_size = env_override("SIZE").and_then(|v| {
        let (w, h) = v.split_once('x')?;
        Some([w.parse().ok()?, h.parse().ok()?])
    });
    let min_size = if dev_size.is_some() {
        [320.0, 200.0]
    } else {
        [MIN_WINDOW_W, MIN_WINDOW_H]
    };
    // Window/taskbar icon (2.10.1): the exe resource icon
    // only covers Explorer/shortcuts; without with_icon the
    // running window fell back to egui's default "e" on the
    // taskbar. Same A icon pixels as everywhere else.
    let app_icon = std::sync::Arc::new(egui::IconData {
        rgba: include_bytes!("../assets/icon-128.rgba").to_vec(),
        width: 128,
        height: 128,
    });
    let mut viewport = egui::ViewportBuilder::default()
        .with_icon(app_icon.clone())
        .with_title("Hyperliquid Terminal")
        .with_decorations(false)
        .with_inner_size(dev_size.unwrap_or(win_size))
        .with_min_inner_size(min_size);
    if let Some(pos) = win_pos {
        viewport = viewport.with_position(pos);
    }
    // Renderer choice (2.10.49): env override wins;
    // otherwise the pending-marker decides -- if the
    // previous run never reached first paint on wgpu
    // (init hang/crash, killed as "not responding"),
    // start on glow this time instead of repeating the
    // hang, and vice versa. Proven "-ok" keeps wgpu.
    let env_renderer = env_override("RENDERER");
    let use_glow = match env_renderer.as_deref() {
        Some("glow") => true,
        Some(_) => false,
        None => match renderer_marker_read().as_deref() {
            Some("wgpu-pending") => {
                startup_log("previous run never reached first frame on wgpu; starting on glow");
                true
            }
            Some("glow-pending") => {
                startup_log("previous run never reached first frame on glow; starting on wgpu");
                false
            }
            _ => false,
        },
    };
    let renderer_name: &'static str = if use_glow { "glow" } else { "wgpu" };
    set_renderer_name(renderer_name);
    if env_renderer.is_none() {
        renderer_marker_write(&format!("{renderer_name}-pending"));
    }
    let options = eframe::NativeOptions {
        renderer: if use_glow {
            eframe::Renderer::Glow
        } else {
            eframe::Renderer::Wgpu
        },
        viewport,
        ..Default::default()
    };
    RENDERER_GLOW.store(use_glow, std::sync::atomic::Ordering::Relaxed);
    startup_log(&format!("run_native {renderer_name}..."));
    let prefetch_first = prefetch.clone();
    let result = eframe::run_native(
        "Hyperliquid Terminal",
        options,
        Box::new(move |cc| {
            let bundle = prefetch_first.lock().ok().and_then(|mut slot| slot.take());
            Ok(Box::new(App::new(cc, bundle)))
        }),
    );
    match &result {
        Ok(()) => startup_log(&format!("run_native {renderer_name} exited ok")),
        Err(e) => {
            RENDERER_GLOW.store(true, std::sync::atomic::Ordering::Relaxed);
            startup_log(&format!(
                "run_native {renderer_name} FAILED: {e}; retrying with glow"
            ))
        }
    }
    if result.is_err() && env_renderer.is_none() && !use_glow {
        // GPU/driver init failure must not be a silent no-start:
        // retry once on the OpenGL (glow) renderer.
        set_renderer_name("glow");
        renderer_marker_write("glow-pending");
        let mut viewport2 = egui::ViewportBuilder::default()
            .with_icon(app_icon.clone())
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
        let prefetch_retry = prefetch.clone();
        let result2 = eframe::run_native(
            "Hyperliquid Terminal",
            options2,
            Box::new(move |cc| {
                let bundle = prefetch_retry.lock().ok().and_then(|mut slot| slot.take());
                Ok(Box::new(App::new(cc, bundle)))
            }),
        );
        match &result2 {
            Ok(()) => startup_log("run_native glow exited ok"),
            Err(e) => startup_log(&format!("run_native glow FAILED: {e}")),
        }
        return result2;
    }
    result
}
