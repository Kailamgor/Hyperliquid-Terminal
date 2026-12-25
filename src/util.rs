//! Small helpers: env override, startup log, clock, shared types.
//! Split from main.rs in 2.10.0; behaviour unchanged.

use crate::*;

pub(crate) fn env_override(suffix: &str) -> Option<String> {
    std::env::var(format!("HLTERMINAL_{suffix}"))
        .or_else(|_| std::env::var(format!("HLWALL_{suffix}")))
        .ok()
}

/// Startup log (2.9.5): the GUI subsystem has no console, so a
/// panic or a failed run_native used to look like "double-click,
/// nothing happens". Every stage appends to hyperliquid-terminal.log
/// next to the exe (fallback: temp dir), and a panic hook records
/// the crash before the process dies.
pub(crate) fn startup_log(msg: &str) {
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

pub(crate) fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        startup_log(&format!("PANIC: {info}"));
        prev(info);
    }));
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
        result: Result<Vec<Candle>, String>,
    },
    /// Self-update (2.9.19): GitHub Releases check result.
    UpdateCheck(Result<Release, String>),
    /// WebSocket candle push for Single (2.10.12).
    WsCandle { coin: String, tf: String, candle: Candle },
    /// Orderflow (2.10.27; multi-source 2.10.28): book /
    /// trades push + seed, tagged by source index
    /// (0 BN, 1 OKX, 2 LIT, 3 HYPE).
    WsBook { src: u8, coin: String, bids: Vec<hyperliquid_terminal::model::BookLevel>, asks: Vec<hyperliquid_terminal::model::BookLevel>, ts: i64 },
    WsTrades { src: u8, coin: String, trades: Vec<hyperliquid_terminal::model::TradePrint> },
    /// Source connection status (2.10.28): 0 connecting,
    /// 1 live (first data seen), 2 down. Note carries the
    /// honest reason (handshake status, no such market...).
    OfStatus { src: u8, coin: String, status: u8, note: String },
    UpdateProgress(u64, u64),
    /// (is_exe, version, result path)
    UpdateDownloaded(bool, String, Result<std::path::PathBuf, String>),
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

/// Fixed wall size: Top 24 by rolling 24h volume.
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
}
impl CandleReq {
    pub(crate) fn key(&self) -> String {
        format!("{}|{}|{}|{}|{}|{}", self.coin, self.tf, self.points, self.fetch_points, self.focus, self.history)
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


