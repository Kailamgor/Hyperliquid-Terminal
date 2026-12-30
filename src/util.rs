//! Small helpers: env override, startup log, clock, shared types.
//! Split from main.rs in 2.10.0; behaviour unchanged.

use crate::*;

/// Tooltip gate (2.10.30): the ONE entry point for hover
/// tooltips app-wide. egui tooltips render on
/// Order::Tooltip -- above the Foreground picker /
/// dropdown / popup layers -- so an underlying control's
/// tooltip pierces the open layer and covers its title
/// (Yip photo: coin-button tooltip over the picker
/// title). While any floating layer is open, underlying
/// tooltips are suppressed (model::tooltip_suppressed);
/// the top layer's own tooltips use hover_text_top.
/// Frame state: frame.rs publishes picker / header-menu
/// / cheatsheet each frame; the settings dropdown
/// registers itself below; egui context menus are read
/// from egui popup memory (tooltips themselves never
/// register there, so this cannot self-suppress).
pub(crate) fn set_tooltip_layer_open(ctx: &egui::Context, open: bool) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("hl_tooltip_layer_open"), open));
}

/// Data-page floating hover card (2.10.32): while it is
/// open, underlying tooltips are suppressed exactly
/// like the picker (the card is a Foreground layer and
/// egui tooltips would pierce it), but the card's OWN
/// tooltips (chevrons, screener rows) still show via
/// hover_text_top. Kept as a separate flag from the
/// picker/menu layer so the strip can tell "another
/// layer blocks me" apart from "my own card is open"
/// (other_floating_layer_open) -- otherwise the card
/// would block itself.
pub(crate) fn set_funding_card_float_open(ctx: &egui::Context, open: bool) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("hl_funding_card_float_open"), open));
}

fn funding_card_float_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::new("hl_funding_card_float_open")))
        .unwrap_or(false)
}

pub(crate) fn set_settings_dropdown_open(ctx: &egui::Context, salt: &str, open: bool) {
    ctx.data_mut(|d| {
        let id = egui::Id::new("hl_settings_dropdowns_open");
        let mut set: Vec<String> = d.get_temp(id).unwrap_or_default();
        set.retain(|s| s != salt);
        if open {
            set.push(salt.to_string());
        }
        d.insert_temp(id, set);
    });
}

pub(crate) fn clear_settings_dropdowns(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::new("hl_settings_dropdowns_open"), Vec::<String>::new())
    });
}

fn tooltip_gate_closed(ctx: &egui::Context, top_layer_own: bool) -> bool {
    let layer_open = ctx
        .data(|d| d.get_temp::<bool>(egui::Id::new("hl_tooltip_layer_open")))
        .unwrap_or(false);
    let dropdown_open = ctx
        .data(|d| d.get_temp::<Vec<String>>(egui::Id::new("hl_settings_dropdowns_open")))
        .map(|v| !v.is_empty())
        .unwrap_or(false);
    // The top layer's own tooltip ignores the layer it
    // belongs to, but a context menu above it still wins.
    // The data-card float (2.10.32) suppresses underlying
    // tooltips the same way; its own use hover_text_top.
    tooltip_suppressed(
        (layer_open || funding_card_float_open(ctx)) && !top_layer_own,
        false,
        false,
        dropdown_open && !top_layer_own,
        egui::Popup::is_any_open(ctx),
    )
}

/// Whether a floating layer OTHER than the data-card
/// float is open (picker / header menu / cheatsheet /
/// settings dropdown / context menu). The card strip
/// uses this as its mutual-exclusion block: a menu or
/// picker opening closes the floating card and the
/// strip never pops a card underneath it (2.10.32).
pub(crate) fn other_floating_layer_open(ctx: &egui::Context) -> bool {
    let layer_open = ctx
        .data(|d| d.get_temp::<bool>(egui::Id::new("hl_tooltip_layer_open")))
        .unwrap_or(false);
    let dropdown_open = ctx
        .data(|d| d.get_temp::<Vec<String>>(egui::Id::new("hl_settings_dropdowns_open")))
        .map(|v| !v.is_empty())
        .unwrap_or(false);
    tooltip_suppressed(
        layer_open,
        false,
        false,
        dropdown_open,
        egui::Popup::is_any_open(ctx),
    )
}

/// Hover tooltips go through this trait, never
/// Response::on_hover_text directly (2.10.30 gate).
pub(crate) trait HoverTextGate {
    /// Underlying control: suppressed while a picker /
    /// dropdown / popup layer is open.
    fn hover_text(self, text: impl Into<egui::WidgetText>) -> egui::Response;
    /// Top floating layer's own tooltip (e.g. picker
    /// star): shows while that layer is open, still
    /// suppressed under a context menu.
    fn hover_text_top(self, text: impl Into<egui::WidgetText>) -> egui::Response;
}

impl HoverTextGate for egui::Response {
    fn hover_text(self, text: impl Into<egui::WidgetText>) -> egui::Response {
        if tooltip_gate_closed(&self.ctx, false) {
            self
        } else {
            self.on_hover_text(text)
        }
    }
    fn hover_text_top(self, text: impl Into<egui::WidgetText>) -> egui::Response {
        if tooltip_gate_closed(&self.ctx, true) {
            self
        } else {
            self.on_hover_text(text)
        }
    }
}

/// Whether a floating layer is open (for suppressing
/// other hover surfaces, e.g. the ticker hover card
/// drawing over the picker title).
pub(crate) fn floating_layer_open(ctx: &egui::Context) -> bool {
    tooltip_gate_closed(ctx, false)
}

pub(crate) fn env_override(suffix: &str) -> Option<String> {
    std::env::var(format!("HLTERMINAL_{suffix}"))
        .or_else(|_| std::env::var(format!("HLWALL_{suffix}")))
        .ok()
}

/// Process start instant for staged startup timing
/// (2.10.49): every startup_log line carries
/// +<elapsed>ms so a restart hang on the user's PC
/// pinpoints the stage it died in (layout DB, App::new
/// cache loads, first frame, first meta, backfill).
pub(crate) fn process_start() -> std::time::Instant {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    *START.get_or_init(std::time::Instant::now)
}

pub(crate) fn process_elapsed_ms() -> u128 {
    process_start().elapsed().as_millis()
}

/// Startup log (2.9.5): the GUI subsystem has no console, so a
/// panic or a failed run_native used to look like "double-click,
/// nothing happens". Every stage appends to hyperliquid-terminal.log
/// next to the exe (fallback: temp dir), and a panic hook records
/// the crash before the process dies.
pub(crate) fn startup_log(msg: &str) {
    let line = format!("[{} +{}ms] {}\n", now_ms(), process_elapsed_ms(), msg);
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

pub(crate) fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        startup_log(&format!("PANIC: {info}"));
        prev(info);
    }));
}

/// Frame heartbeat + watchdog (2.10.49, "重開會失去
/// 回應"): the UI thread stamps every frame; a watchdog
/// thread logs (once per episode) when no first frame
/// arrives within 20s of process start or frames stall
/// >10s mid-session. It cannot unstick a wedged UI --
/// its job is evidence: the log next to the exe shows
/// whether the hang was before first paint (renderer /
/// App::new stage), after it (frame stall, with the
/// frame count), or not in this process at all.
static LAST_FRAME_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static FRAME_COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(crate) fn note_frame(frames: u64) {
    LAST_FRAME_MS.store(
        process_elapsed_ms() as u64,
        std::sync::atomic::Ordering::Relaxed,
    );
    FRAME_COUNT.store(frames, std::sync::atomic::Ordering::Relaxed);
    if frames == 1 {
        startup_log("first frame");
        renderer_marker_ok();
    }
}

pub(crate) fn spawn_watchdog() {
    std::thread::spawn(|| {
        let mut no_frame_logged = false;
        let mut stall_logged = false;
        loop {
            std::thread::sleep(Duration::from_secs(2));
            let elapsed = process_elapsed_ms() as u64;
            let last = LAST_FRAME_MS.load(std::sync::atomic::Ordering::Relaxed);
            if last == 0 {
                if elapsed > 20_000 && !no_frame_logged {
                    no_frame_logged = true;
                    startup_log(
                        "WATCHDOG: no first frame after 20s (renderer init or App::new stage above is where it is stuck)",
                    );
                }
                continue;
            }
            if elapsed.saturating_sub(last) > 10_000 {
                if !stall_logged {
                    stall_logged = true;
                    startup_log(&format!(
                        "WATCHDOG: frame stall >10s at frame {} (last frame +{}ms)",
                        FRAME_COUNT.load(std::sync::atomic::Ordering::Relaxed),
                        last
                    ));
                }
            } else {
                stall_logged = false;
            }
        }
    });
}

/// Renderer pending-marker (2.10.49): main writes
/// "<renderer>-pending" before run_native and the
/// first frame rewrites it "<renderer>-ok". If a run
/// dies or is killed before first paint (wgpu/driver
/// init hang on restart presents exactly as a window
/// that never responds), the next launch sees the
/// pending marker and starts on the OTHER renderer
/// instead of hanging the same way again. A crash
/// after first paint leaves "-ok", so a proven
/// renderer is kept. Env RENDERER override wins and
/// skips the marker entirely.
static RENDERER_NAME: std::sync::Mutex<Option<&'static str>> =
    std::sync::Mutex::new(None);

pub(crate) fn set_renderer_name(name: &'static str) {
    if let Ok(mut slot) = RENDERER_NAME.lock() {
        *slot = Some(name);
    }
}

fn renderer_marker_path() -> std::path::PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            return dir.join("hyperliquid-terminal.renderer");
        }
    }
    std::env::temp_dir().join("hyperliquid-terminal.renderer")
}

pub(crate) fn renderer_marker_read() -> Option<String> {
    std::fs::read_to_string(renderer_marker_path())
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub(crate) fn renderer_marker_write(state: &str) {
    let _ = std::fs::write(renderer_marker_path(), state);
}

fn renderer_marker_ok() {
    let name = RENDERER_NAME.lock().ok().and_then(|slot| *slot);
    if let Some(name) = name {
        renderer_marker_write(&format!("{name}-ok"));
    }
}

/// Background DB writer trunk (2.10.49): every periodic
/// DB write the UI thread used to do inline (layout
/// save, markets snapshot, rank snapshot, rank
/// triggers) now rides the writer thread with the
/// candle upserts, so a contended DB can never stall
/// a frame -- writes queue (busy_timeout 10s on the
/// writer connection) instead of dropping or blocking.
/// Cold-start prefetch bundle (2.10.49, 「冷機啟動如何
/// 最快」): main spawns the first meta fetch and the WS
/// trunk connection BEFORE run_native, so network RTT
/// overlaps wgpu/driver init instead of serialising
/// behind it (meta alone measured 0.7-1.4s from the VM;
/// wgpu init 0.15-0.69s there, typically more on a cold
/// Win11 driver). App::new adopts the channel; if the
/// scope guessed in main (layout_scope/default_scope)
/// differs from the app's, the meta reply is discarded
/// by the usual gen/scope gate and re-requested -- the
/// trunk is scope-independent and always adopted.
/// Skipped for offline screenshot previews so shots
/// stay frozen. Weight budget untouched: this is the
/// same first meta request, just started earlier.
/// Startup bundle handed from main to App::new
/// (2.10.49): the already-open DB connection (reusing
/// it avoids a second Db::open and, worse, the WAL
/// checkpoint the layout connection's close triggered
/// on the pre-window UI thread -- measured ~130ms with
/// a 4.2MB WAL on a 194MB DB) plus the optional
/// network prefetch.
pub(crate) struct StartupBundle {
    pub(crate) db: Option<hyperliquid_terminal::db::Db>,
    pub(crate) prefetch: Option<Prefetch>,
}

pub(crate) struct Prefetch {
    pub(crate) tx: Sender<Msg>,
    pub(crate) rx: Receiver<Msg>,
    pub(crate) scope: Scope,
    pub(crate) ws_trunk_ctl: Sender<(Vec<String>, String)>,
    pub(crate) ws_trunk_gen: std::sync::Arc<std::sync::atomic::AtomicU64>,
}

pub(crate) enum DbWrite {
    Candles(String, String, Vec<Candle>),
    Settings(Vec<(String, String)>),
    Markets(Scope, Vec<Market>),
    RankSnapshot {
        ts: i64,
        ranks: Vec<(String, usize)>,
        keep_ms: i64,
    },
}

/// Background DB maintenance (2.10.50): one thread
/// owns prune (daily gate, 2.10.49 rules unchanged),
/// size-cap slimming and clear-data. The UI only
/// reads this shared snapshot (settings page status
/// line) and posts commands; it never deletes or
/// vacuums inline -- that synchronous full-table
/// DELETE on the UI thread was the reported
/// "清除後會卡死" freeze.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum DbMaintState {
    Idle,
    Slimming,
    Clearing,
}

#[derive(Clone, Debug)]
pub(crate) struct DbMaintStatus {
    pub(crate) state: DbMaintState,
    /// Rows deleted so far in the running job.
    pub(crate) done_rows: usize,
    /// Total rows for clear (0 = unknown / slimming).
    pub(crate) total_rows: usize,
    /// Last measured DB file bytes (maintenance
    /// thread stat; settings page also stats itself).
    pub(crate) size_bytes: u64,
    /// Stored candle rows, counted on the maintenance
    /// thread (-1 = not counted yet). COUNT(*) over a
    /// multi-million-row index took seconds from cold
    /// cache on the UI thread (measured: settings page
    /// frame stall >10s on a 472MB fixture), so the UI
    /// never counts a large DB itself.
    pub(crate) rows: i64,
    /// True when the file is over the cap (shown even
    /// between slim passes -- never silent).
    pub(crate) over_cap: bool,
    /// Protected floor reached: still over cap with
    /// nothing deletable left.
    pub(crate) floor_reached: bool,
    /// Increments when a clear finishes; the UI
    /// watches it to drop in-memory caches + refetch.
    pub(crate) clear_done_seq: u64,
    /// Increments when a slim pass finishes.
    pub(crate) slim_done_seq: u64,
}

impl Default for DbMaintStatus {
    fn default() -> Self {
        DbMaintStatus {
            state: DbMaintState::Idle,
            done_rows: 0,
            total_rows: 0,
            size_bytes: 0,
            rows: -1,
            over_cap: false,
            floor_reached: false,
            clear_done_seq: 0,
            slim_done_seq: 0,
        }
    }
}

pub(crate) struct DbMaintShared {
    pub(crate) status: std::sync::Mutex<DbMaintStatus>,
    /// Current cap in bytes; settings page updates it
    /// on change (immediate apply) + sets check_now.
    pub(crate) cap_bytes: std::sync::atomic::AtomicU64,
    /// Ask the maintenance thread to check the cap at
    /// its next wake (<=1s) instead of the 60s cycle.
    pub(crate) check_now: std::sync::atomic::AtomicBool,
    /// While a clear runs, the writer thread drops
    /// candle / rank-snapshot writes so freshly fetched
    /// rows cannot resurrect behind the delete cursor;
    /// they refetch after the clear. Settings writes
    /// always go through.
    pub(crate) clearing: std::sync::atomic::AtomicBool,
}

impl DbMaintShared {
    pub(crate) fn new(cap_mb: i64) -> Self {
        DbMaintShared {
            status: std::sync::Mutex::new(DbMaintStatus::default()),
            cap_bytes: std::sync::atomic::AtomicU64::new(
                (cap_mb.max(1) as u64) * 1024 * 1024,
            ),
            check_now: std::sync::atomic::AtomicBool::new(false),
            clearing: std::sync::atomic::AtomicBool::new(false),
        }
    }
    pub(crate) fn snapshot(&self) -> DbMaintStatus {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

pub(crate) enum DbMaintCmd {
    ClearData,
}

pub(crate) enum Msg {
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
        ripple: bool,
        result: Result<Vec<Candle>, String>,
    },
    /// Self-update (2.9.19): GitHub Releases check result.
    UpdateCheck(Result<Release, String>),
    /// WebSocket candle push for Single (2.10.12).
    WsCandle { coin: String, tf: String, candle: Candle },
    /// WS trunk (2.10.35): allMids batch (every coin's
    /// mid, coalesced in the WS thread) + activeAssetCtx
    /// batch for the Wall Top-24 (latest per coin, at
    /// most 10 flushes/s) + trunk connection status
    /// (live only after first data; down carries reason).
    WsMids(Vec<(String, f64)>),
    WsCtx(Vec<hyperliquid_terminal::model::CtxTick>),
    /// WS candle batch for the visible Wall page
    /// (2.10.48): (coin, tf, candle), coalesced in
    /// the trunk thread, at most 10 flushes/s. Push
    /// covers the forming bar + bar rolls at zero
    /// REST weight; history still comes from REST.
    WsCandleBatch(Vec<(String, String, Candle)>),
    WsTrunkStatus { live: bool, note: String },
    UpdateProgress(u64, u64),
    /// (is_exe, version, result path)
    UpdateDownloaded(bool, String, Result<std::path::PathBuf, String>),
    /// Rank-history snapshots loaded off the startup
    /// path (2.10.49): 26h x 5m x ~393 coins measured
    /// ~112ms of UI-thread work in App::new on a warm
    /// 194MB DB; now a background thread loads and the
    /// bubble baseline merges in when it lands (first
    /// paint never waits on it).
    RankHistory(Vec<(i64, HashMap<String, usize>)>),
}

/// Self-update state (2.9.19), driven from the sidebar version
/// button: press to check, press again to download, press to
/// restart into the new exe.
pub(crate) enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Available(Release),
    Downloading(Release, u64, u64),
    ReadyToRestart(String, std::path::PathBuf),
    ZipDownloaded(std::path::PathBuf),
    Failed(String),
}

/// Wall page size: 24 cells per page, paging through
/// the whole 24h-volume ranking (2.10.40).
pub(crate) const WALL_COUNT: usize = 24;

/// One queued candle request. Wall batch and focus long-window requests
/// for the same coin are distinct and de-duplicated separately.
#[derive(Clone)]
pub(crate) struct CandleReq {
    pub(crate) coin: String,
    pub(crate) tf: String,
    /// Window the caller wants to end up with.
    pub(crate) points: usize,
    /// Bars actually requested from HL (2.9.36): == points on a
    /// cold cache, last-few on a warm one (merged on arrival).
    pub(crate) fetch_points: usize,
    pub(crate) focus: bool,
    /// Background long-history / other-TF cache fill (low priority,
    /// DB only — never blocks the visible wall).
    pub(crate) history: bool,
    /// Grid Ripple pool 1m fill (2.10.55): history lane
    /// (surplus only, reserve-protected) but exempt from
    /// the background rank-tier prune -- the pool is the
    /// 7-day-volume top 100, wider than the 1m top-48
    /// background tier, and its cells chart the last hour.
    pub(crate) ripple: bool,
}
impl CandleReq {
    pub(crate) fn key(&self) -> String {
        format!("{}|{}|{}|{}|{}|{}|{}", self.coin, self.tf, self.points, self.fetch_points, self.focus, self.history, self.ripple)
    }
}

pub(crate) fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Bottom-right clock (2.9.26): local HH:MM:SS, shown in both
/// Mini and Max mode when Settings.show_clock is on. The app
/// already repaints every 250ms, so the seconds tick live.
pub(crate) fn clock_text(tz_min: Option<i32>) -> String {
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
pub(crate) struct MiniSnapshot {
    pub(crate) view: View,
    pub(crate) scope: Scope,
    pub(crate) tf: String,
    pub(crate) focus_idx: usize,
    pub(crate) pinned_focus_coin: Option<String>,
    pub(crate) grid_page: usize,
    pub(crate) wall_cursor: usize,
    pub(crate) list_sel: usize,
    pub(crate) wall_paused: bool,
    pub(crate) chart_visible: usize,
    pub(crate) chart_offset: usize,
    pub(crate) points: usize,
}

/// Mini/max window shrink-grow animation (2.9.23): the window
/// rect lerps between the full rect and the mini rect (whose
/// toggle row aligns with the sidebar toggle), so the mode
/// toggle reads as one component the window shrinks into and
/// grows back out of. Rects are (x, y, w, h) in egui points.
pub(crate) struct WinAnim {
    pub(crate) started: Instant,
    pub(crate) from: (f32, f32, f32, f32),
    pub(crate) to: (f32, f32, f32, f32),
    pub(crate) to_mini: bool,
    /// Last rect actually sent to the OS (whole points), so a
    /// frame that rounds to the same rect sends nothing --
    /// every InnerSize change recreates the wgpu surface.
    pub(crate) last_sent: Option<(f32, f32, f32, f32)>,
}


