//! Window placement: monitors, Dock anchor, mode animation, title bar.
//! Split from main.rs in 2.10.0; behaviour unchanged.

use crate::*;

impl App {
    pub(crate) fn screenshot_hook(&mut self, ctx: &egui::Context, live: bool) {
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
                // Offline preview (2.9.45): HLTERMINAL_SHOT_OFFLINE=1
                // fires on cached DB data when the network is
                // unavailable, so previews can still be generated
                // from real (cached) market data; the UI honestly
                // shows its stale state in that case.
                let offline = env_override("SHOT_OFFLINE").as_deref() == Some("1");
                // Preview delay (2.10.50):
                // HLTERMINAL_SHOT_AFTER_MS=N holds the
                // shot until N ms after process start, so
                // background states (DB slimming after
                // its 15s grace) can be photographed.
                let shot_after_ok = env_override("SHOT_AFTER_MS")
                    .and_then(|v| v.parse::<u128>().ok())
                    .map(|ms| process_elapsed_ms() >= ms)
                    .unwrap_or(true);
                // Preview hook: HLTERMINAL_SHOT_FRAMES=N
                // lowers the offline frame gate so short
                // effects (alarm rings, 3.6s) can be caught
                // mid-burst instead of after they finish.
                let shot_frames = env_override("SHOT_FRAMES")
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(90);
                let ready = if offline {
                    self.frames > shot_frames
                        && (!self.markets.is_empty() || self.view == View::Settings)
                } else if self.mini {
                    live && !self.markets.is_empty() && self.frames > 90
                } else {
                    live && wall_ready && focus_ready && ticker_ready && self.frames > 30
                };
                if ready && shot_after_ok && !self.screenshot_sent {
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
    pub(crate) fn primary_work_area(ctx: &egui::Context) -> (f32, f32, f32, f32) {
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
    pub(crate) fn current_work_area(ctx: &egui::Context) -> (f32, f32, f32, f32) {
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

    /// All connected monitors (2.9.44): (work area physical
    /// px, monitor rect physical px, scale, is_primary),
    /// sorted left-to-right then top-to-bottom so the
    /// settings list order is stable. Windows enumerates via
    /// EnumDisplayMonitors + GetMonitorInfo + GetDpiForMonitor;
    /// elsewhere one fallback entry from the current screen.
    pub(crate) fn monitors(
        ctx: &egui::Context,
    ) -> Vec<((f32, f32, f32, f32), (f32, f32, f32, f32), f32, bool)> {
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
            struct Collect {
                areas: Vec<((f32, f32, f32, f32), (f32, f32, f32, f32), f32, bool)>,
            }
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
                    let m = &info.rc_monitor;
                    if r.right > r.left && r.bottom > r.top {
                        let (mut dx, mut dy) = (0u32, 0u32);
                        let ppp = if GetDpiForMonitor(mon, 0, &mut dx, &mut dy) == 0 && dx > 0 {
                            (dx as f32 / 96.0).max(0.5)
                        } else {
                            1.0
                        };
                        collect.areas.push((
                            (r.left as f32, r.top as f32, r.right as f32, r.bottom as f32),
                            (m.left as f32, m.top as f32, m.right as f32, m.bottom as f32),
                            ppp,
                            info.dw_flags & 1 != 0, // MONITORINFOF_PRIMARY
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
            if ok != 0 && !collect.areas.is_empty() {
                collect.areas.sort_by(|a, b| {
                    a.1 .0
                        .partial_cmp(&b.1 .0)
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then(
                            a.1 .1
                                .partial_cmp(&b.1 .1)
                                .unwrap_or(std::cmp::Ordering::Equal),
                        )
                });
                return collect.areas;
            }
        }
        let work = Self::current_work_area(ctx);
        let phys = (
            work.0 * cur_ppp,
            work.1 * cur_ppp,
            work.2 * cur_ppp,
            work.3 * cur_ppp,
        );
        vec![(phys, phys, cur_ppp, true)]
    }

    /// The user's chosen Dock monitor (2.9.44): settings key
    /// match, else rightmost (old default). Returns
    /// (work area physical px, that monitor's scale).
    pub(crate) fn dock_monitor_phys(&self, ctx: &egui::Context) -> ((f32, f32, f32, f32), f32) {
        let mons = Self::monitors(ctx);
        let areas: Vec<(f32, f32, f32, f32)> = mons.iter().map(|m| m.0).collect();
        let picked = pick_dock_monitor(&areas, &self.settings.dock_monitor)
            .unwrap_or((0.0, 0.0, 1920.0, 1040.0));
        let ppp = mons
            .iter()
            .find(|m| m.0 == picked)
            .map(|m| m.2)
            .unwrap_or_else(|| ctx.pixels_per_point().max(0.5));
        (picked, ppp)
    }

    /// Dock monitor work area in egui points (for the
    /// Dashboard grow animation target).
    pub(crate) fn dock_work_area_points(&self, ctx: &egui::Context) -> (f32, f32, f32, f32) {
        let (work, ppp) = self.dock_monitor_phys(ctx);
        (work.0 / ppp, work.1 / ppp, work.2 / ppp, work.3 / ppp)
    }

    /// Authoritative Dock landing (2.9.44): chosen monitor +
    /// anchor spot, exact physical-pixel maths. Every Dock
    /// entry lands here; nothing is recorded from wherever
    /// the window happened to settle, so transitions cannot
    /// drift a few px further each time (the old recorded
    /// position captured post-animation / DPI-rescale
    /// settling and fed it back as the next target).
    pub(crate) fn dock_target_pos(
        &self,
        ctx: &egui::Context,
        outer_w: f32,
        outer_h: f32,
    ) -> (f32, f32) {
        let (work_phys, target_ppp) = self.dock_monitor_phys(ctx);
        dock_anchor_pos_exact(
            work_phys,
            outer_w,
            outer_h,
            self.settings.dock_anchor,
            target_ppp,
            ctx.pixels_per_point().max(0.5),
        )
    }

    /// Maximize on the Dock monitor (2.9.44, replacing the
    /// rightmost rule): move the window inside that work
    /// area first, then maximize a beat later
    /// (step_pending_maximize) so Windows picks that screen.
    /// Restore is immediate.
    pub(crate) fn request_maximize_rightmost(&mut self, ctx: &egui::Context, maximized: bool) {
        if maximized {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
            return;
        }
        let work = self.dock_work_area_points(ctx);
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(work.0, work.1)));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(
            (work.2 - work.0).max(MIN_WINDOW_W),
            (work.3 - work.1).max(MIN_WINDOW_H),
        )));
        self.pending_maximize = Some(Instant::now());
        ctx.request_repaint();
    }

    pub(crate) fn step_pending_maximize(&mut self, ctx: &egui::Context) {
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

    /// Dock landing correction (2.10.2): keep correcting
    /// until the window VERIFIES on the anchor, instead of
    /// the old one-shot nudge that marked landed before
    /// size/DPI settled and left the Dock clipped or off
    /// the screen (crossing monitors changes the scale
    /// mid-animation, so a points position computed before
    /// the crossing lands multiplied by the new scale).
    /// On Windows the final word is native: SetWindowPos
    /// in whole physical pixels reverse-derived from the
    /// chosen monitor's work-area right edge (right-top /
    /// right-bottom only), clamped inside the work area,
    /// verified with GetWindowRect. Capped attempts so an
    /// OS clamp cannot loop forever; free drag after
    /// landing still works, next entry re-anchors.
    pub(crate) fn pin_dock(&mut self, ctx: &egui::Context) {
        if !self.mini || self.win_anim.is_some() || self.dock_landed {
            return;
        }
        if ctx.input(|i| i.pointer.primary_down()) {
            return; // dragging: leave it alone
        }
        self.dock_pin_tries = self.dock_pin_tries.saturating_add(1);
        let inner = ctx.screen_rect().size();
        let size_ok = (inner.x - DOCK_W).abs() <= 1.0 && (inner.y - DOCK_H).abs() <= 1.0;
        if !size_ok {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(DOCK_W, DOCK_H)));
        }
        #[cfg(windows)]
        {
            let (work_phys, tp) = self.dock_monitor_phys(ctx);
            let w_phys = (DOCK_W * tp).round() as i32;
            let h_phys = (DOCK_H * tp).round() as i32;
            let (tx, ty) = dock_anchor_phys(work_phys, w_phys, h_phys, self.settings.dock_anchor, tp);
            if let Some(rect) = native_window_rect() {
                if rect == (tx, ty, tx + w_phys, ty + h_phys) && size_ok {
                    self.dock_landed = true;
                    return;
                }
                native_set_window_rect(tx, ty, w_phys, h_phys);
            }
        }
        #[cfg(not(windows))]
        {
            if let Some(outer) = ctx.input(|i| i.viewport().outer_rect) {
                let (tx, ty) = self.dock_target_pos(ctx, outer.width(), outer.height());
                if size_ok && (outer.min.x - tx).abs() <= 0.75 && (outer.min.y - ty).abs() <= 0.75 {
                    self.dock_landed = true;
                    return;
                }
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(tx, ty)));
            }
        }
        if self.dock_pin_tries >= 120 {
            self.dock_landed = true; // OS refuses: stop, never loop
            return;
        }
        ctx.request_repaint();
    }

    /// Hold-to-toggle progress 0..1 (2.9.23): Space held or
    /// mouse held on the toggle row for 400ms fires the switch;
    /// the row fills with this fraction while holding.
    /// Record CPU frame time (update() only; GPU present
    /// not included). Peak decays slowly so loading spikes
    /// stay visible in the status line.
    pub(crate) fn record_frame(&mut self, start: Instant) {
        let ms = start.elapsed().as_secs_f32() * 1000.0;
        self.frame_ms_ema = if self.frame_ms_ema == 0.0 {
            ms
        } else {
            self.frame_ms_ema * 0.9 + ms * 0.1
        };
        self.frame_ms_peak = (self.frame_ms_peak * 0.995).max(ms);
    }

    pub(crate) fn hold_toggle_progress(&self) -> f32 {
        match self.hold_toggle_at {
            Some(at) if !self.hold_toggle_fired => {
                hold_frac(at.elapsed().as_secs_f32(), HOLD_TOGGLE_SECS)
            }
            _ => 0.0,
        }
    }

    /// Hold visual state (2.10.62 press/agitate/release,
    /// no progress fill): (hold fraction, release
    /// (t, from_frac) while the spring-back plays).
    /// HLTERMINAL_HOLD_FRAC pins the pressed state for
    /// preview shots, same hook as settings holds.
    pub(crate) fn hold_toggle_visual(&self) -> (f32, Option<(f32, f32)>) {
        if let Some(f) = std::env::var("HLTERMINAL_HOLD_FRAC")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
        {
            return (f.clamp(0.0, 1.0), None);
        }
        let release = self.hold_toggle_release.and_then(|(at, from)| {
            let t = at.elapsed().as_secs_f32()
                / hyperliquid_terminal::model::HOLD_RELEASE_SECS;
            if t < 1.0 { Some((t, from)) } else { None }
        });
        (self.hold_toggle_progress(), release)
    }

    /// Advance the mini/max shrink-grow animation (2.9.23):
    /// each frame send the interpolated outer position + inner
    /// size; on landing, mini gets always-on-top, max gets the
    /// size floor back and maximizes on the CURRENT monitor
    /// (the animation already moved it inside that work area).
    pub(crate) fn step_win_anim(&mut self, ctx: &egui::Context) {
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
        // Land exactly on the target rect (2.9.44): the last
        // interpolated frame can stop a point short, and
        // that shortfall used to compound across transitions.
        let (fx, fy, fw, fh) = anim.to;
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(fx.round(), fy.round())));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(
            fw.round().max(320.0),
            fh.round().max(200.0),
        )));
        let to_mini = anim.to_mini;
        self.win_anim = None;
        // Mode button: no firework (2.9.48).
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
    pub(crate) fn toggle_mini(&mut self, ctx: &egui::Context) {
        if self.win_anim.is_some() {
            return; // one shrink/grow at a time
        }
        let work = self.dock_work_area_points(ctx);
        let outer = ctx.input(|i| i.viewport().outer_rect);
        let inner = ctx.screen_rect().size();
        let from = match outer {
            Some(r) => (r.min.x, r.min.y, inner.x, inner.y),
            None => (work.0, work.1, inner.x, inner.y),
        };
        if self.mini {
            self.dock_landed = false;
            self.dock_pin_tries = 0;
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
            self.dock_pin_tries = 0;
            self.mini_cycle_at = Instant::now();
            self.mini_wheel_accum = 0.0;
            // Mini is exempt from the 980x640 floor.
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::new(320.0, 200.0)));
            // Dock landing (2.9.44): authoritative anchor
            // spot on the chosen monitor, every entry.
            let border = outer
                .map(|r| (r.width() - inner.x).clamp(0.0, 32.0))
                .unwrap_or(0.0);
            let (mx, my) = self.dock_target_pos(ctx, DOCK_W + border, DOCK_H + border);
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
    pub(crate) fn ui_title_bar(&mut self, ctx: &egui::Context, pal: &theme::Palette, dock: bool) {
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
                // Logo + name + mode pill (2.9.45): the one
                // exe-icon logo (theme::draw_logo) at a
                // legible title size -- 22px Dashboard /
                // 20px Dock -- identical tile and geometry
                // on every page and in Dock. Mode is a small
                // active-tint pill, not muted trailing text.
                let logo_size = if dock { 20.0 } else { 22.0 };
                let logo = egui::Rect::from_center_size(
                    egui::Pos2::new(rect.left() + 12.0 + logo_size / 2.0, rect.center().y),
                    Vec2::splat(logo_size),
                );
                theme::draw_logo(&painter, logo, pal);
                let name_rect = painter.text(
                    egui::Pos2::new(logo.right() + 9.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    "Hyperliquid Terminal",
                    egui::FontId::proportional(if dock { 12.5 } else { 13.0 }),
                    pal.text,
                );
                let mode_label = if dock { "Dock" } else { "Dashboard" };
                let mode_w = ui.fonts(|f| f.layout_no_wrap(
                    mode_label.to_string(),
                    egui::FontId::proportional(11.0), pal.accent).size().x);
                let pill = egui::Rect::from_min_size(
                    egui::Pos2::new(name_rect.right() + 8.0, rect.center().y - 9.0),
                    Vec2::new(mode_w + 16.0, 18.0),
                );
                painter.rect(pill, 8.0, pal.active_bg,
                    egui::Stroke::new(1.0_f32, pal.hairline),
                    egui::StrokeKind::Inside);
                painter.text(
                    pill.center(),
                    egui::Align2::CENTER_CENTER,
                    mode_label,
                    egui::FontId::proportional(11.0),
                    pal.accent,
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
                        .hover_text(tips[i as usize]);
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
    pub(crate) fn ui_resize_handles(&self, ctx: &egui::Context) {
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

}

/// Own top-level window handle (Windows): enumerate
/// windows, match this process + the app title, so a
/// second instance is never moved by mistake.
#[cfg(windows)]
fn native_hwnd() -> *mut core::ffi::c_void {
    #[repr(C)]
    struct Find {
        pid: u32,
        hwnd: *mut core::ffi::c_void,
    }
    unsafe extern "system" fn enum_cb(hwnd: *mut core::ffi::c_void, data: isize) -> i32 {
        #[link(name = "user32")]
        extern "system" {
            fn GetWindowThreadProcessId(hwnd: *mut core::ffi::c_void, pid: *mut u32) -> u32;
            fn IsWindowVisible(hwnd: *mut core::ffi::c_void) -> i32;
            fn GetWindowTextLengthW(hwnd: *mut core::ffi::c_void) -> i32;
            fn GetWindowTextW(hwnd: *mut core::ffi::c_void, buf: *mut u16, max: i32) -> i32;
        }
        let find = &mut *(data as *mut Find);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid != find.pid || IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 || len > 64 {
            return 1;
        }
        let mut buf = [0u16; 65];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), 65);
        if n > 0 && String::from_utf16_lossy(&buf[..n as usize]) == "Hyperliquid Terminal" {
            find.hwnd = hwnd;
            return 0;
        }
        1
    }
    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(
            cb: unsafe extern "system" fn(*mut core::ffi::c_void, isize) -> i32,
            data: isize,
        ) -> i32;
    }
    let mut find = Find { pid: std::process::id(), hwnd: core::ptr::null_mut() };
    unsafe { EnumWindows(enum_cb, &mut find as *mut Find as isize) };
    find.hwnd
}

/// Current outer rect in physical pixels (Windows).
#[cfg(windows)]
fn native_window_rect() -> Option<(i32, i32, i32, i32)> {
    #[repr(C)]
    struct WinRect { left: i32, top: i32, right: i32, bottom: i32 }
    #[link(name = "user32")]
    extern "system" {
        fn GetWindowRect(hwnd: *mut core::ffi::c_void, rect: *mut WinRect) -> i32;
    }
    let hwnd = native_hwnd();
    if hwnd.is_null() {
        return None;
    }
    let mut r = WinRect { left: 0, top: 0, right: 0, bottom: 0 };
    if unsafe { GetWindowRect(hwnd, &mut r) } == 0 {
        return None;
    }
    Some((r.left, r.top, r.right, r.bottom))
}

/// Move+size the window in whole physical pixels
/// (Windows), bypassing egui points/scale conversion --
/// the conversion is what threw the Dock off-screen
/// when the DPI scale changed mid-animation.
#[cfg(windows)]
fn native_set_window_rect(x: i32, y: i32, w: i32, h: i32) {
    #[link(name = "user32")]
    extern "system" {
        fn SetWindowPos(
            hwnd: *mut core::ffi::c_void,
            after: *mut core::ffi::c_void,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
    }
    let hwnd = native_hwnd();
    if hwnd.is_null() {
        return;
    }
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    unsafe {
        SetWindowPos(hwnd, core::ptr::null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE)
    };
}
