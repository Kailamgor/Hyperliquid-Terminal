//! Frame prelude: theme/font scaling, polling, repaint pacing (split from frame.rs in 2.10.42).

use crate::*;

impl App {
    pub(crate) fn frame_prelude(&mut self, ctx: &egui::Context) -> (theme::Palette, i18n::T, bool, Instant) {
        // Tooltip layer gate (2.10.30): publish whether a
        // floating layer (picker / header menu /
        // cheatsheet) is open BEFORE anything draws, so
        // underlying tooltips never pierce it. Settings
        // dropdowns register themselves; leaving Settings
        // clears any stale registration.
        set_tooltip_layer_open(
            ctx,
            self.picker_open.is_some()
                || self.header_menu.is_some()
                || self.cheatsheet,
        );
        // Funding/OI detail card (2.10.50): same gate --
        // while the click-opened card is open, underlying
        // tooltips stay suppressed.
        set_funding_card_float_open(ctx, self.funding_card_open);
        if !self.funding_card_open {
            // Spring entrance (2.10.50) restarts on the
            // next open, never mid-card.
            ctx.data_mut(|d| d.remove::<f64>(egui::Id::new("funding_card_since")));
        }
        if self.view != View::Settings {
            clear_settings_dropdowns(ctx);
        }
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
        self.maybe_daily_update_check();
        self.ensure_focus_ws(ctx);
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
                // Preview hook: frozen mid-burst from the
                // version button frame (2.9.48).
                let rect = self.version_rect.unwrap_or(Rect::from_min_size(
                    egui::Pos2::new(12.0, ctx.screen_rect().bottom() - 60.0),
                    Vec2::new(172.0, 30.0),
                ));
                anim::border_firework(&painter, rect, 0.35, &pal_fw);
            } else if let Some((started, rect)) = self.firework {
                // Party popper (2.10.23): 0.9s burst, alpha
                // reaches zero by frac 0.88 inside the draw,
                // and the clearing frame requests one more
                // repaint so no tail can stick on the button
                // (Yip photo: firework tail stuck on the
                // version button).
                let frac = started.elapsed().as_secs_f32() / 0.9;
                if frac >= 1.0 {
                    self.firework = None;
                    // 2.10.28 residual-glow fix: force the
                    // clean frame AND one more a beat later,
                    // so the burst's last frame can never be
                    // the last presented frame.
                    ctx.request_repaint();
                    ctx.request_repaint_after(Duration::from_millis(16));
                } else {
                    anim::border_firework(&painter, rect, frac, &pal_fw);
                    ctx.request_repaint();
                }
            }
        }
        self.step_startup_maximize(ctx);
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
        // DB slow mode (2.10.60) stretches the scan to 30s:
        // fewer SQLite coverage reads, slower background
        // warming, screen untouched.
        if self.win_anim.is_none()
            && self.backfill_started
            && self.last_prefetch_at
                .map(|t| {
                    t.elapsed()
                        >= Duration::from_secs(
                            db_slow_params(self.settings.db_slow_mode)
                                .predictive_scan_secs,
                        )
                })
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
            let pages = wall_page_count(self.markets.len());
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
        if !self.candle_queue.is_empty() {
            // Queue wakeup (2.10.48): 16ms so start
            // credit is spent as it earns (12ms spacing)
            // even with the ticker off -- the old 60ms
            // wakeup plus one-start-per-frame stretched
            // 24 starts past 1.4s.
            ctx.request_repaint_after(Duration::from_millis(16));
        } else if self.rate_cooldown_until.is_some() {
            ctx.request_repaint_after(Duration::from_millis(60));
        }
        // Settings scroll smoothness (2.10.11): egui emits
        // smooth-scroll deltas over time; at the 33ms ticker
        // (or 250ms idle) repaint cadence they arrive lumped
        // and the page judders. While the wheel is active on
        // Settings (and 400ms after), repaint at display
        // rate so each delta lands in its own frame.
        if self.view == View::Settings && !self.mini {
            let scrolling = ctx.input(|i| {
                i.raw_scroll_delta.y.abs() > 0.01
                    || i.smooth_scroll_delta.y.abs() > 0.01
                    || i.pointer.is_decidedly_dragging()
            });
            if scrolling {
                self.settings_scroll_until =
                    Some(Instant::now() + Duration::from_millis(400));
            }
        }
        // Smooth rendering gate (2.10.20, Yip: user action,
        // then 0.3s later start smooth rendering): a discrete
        // action (click / key / wheel) applies immediately on
        // this frame, but display-rate smooth rendering only
        // begins 300ms after it. Actions inside the window do
        // not push the deadline out, so continuous scrolling
        // still gets smooth rendering 0.3s after it starts;
        // rapid discrete actions coalesce into one smooth
        // phase instead of each restarting the repaint loop.
        let user_action = ctx.input(|i| {
            i.pointer.any_pressed()
                || i.raw_scroll_delta.y.abs() > 0.01
                || i.raw_scroll_delta.x.abs() > 0.01
                || i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))
        });
        let now = Instant::now();
        // Wall selection frame (2.10.24): any key press
        // counts as keyboard input and (re)shows the frame
        // on the Wall; no keys + still mouse = no frame.
        if ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))) {
            self.wall_key_input_at = Some(now);
        }
        if user_action && self.smooth_render_at.map(|t| now >= t).unwrap_or(true) {
            self.smooth_render_at = Some(now + Duration::from_millis(300));
        }
        let smooth_ready = self.smooth_render_at.map(|t| now >= t).unwrap_or(true);
        if smooth_ready {
            self.smooth_render_at = None;
        }
        let wants_smooth = self.settings_scroll_until
            .map(|t| Instant::now() < t)
            .unwrap_or(false)
            || (self.settings.ticker_enabled && !self.ticker.is_empty() && !self.ticker_hovered);
        // Smooth wheel (2.10.23): while egui is still
        // emitting smooth-scroll deltas (settings/list
        // ScrollArea, wheel-step controls), repaint at
        // display rate immediately -- the 0.3s gate below
        // must not lump the deltas into judder.
        let wheel_flowing = ctx.input(|i| {
            i.smooth_scroll_delta.y.abs() > 0.01
                || i.smooth_scroll_delta.x.abs() > 0.01
        });
        if wheel_flowing {
            ctx.request_repaint();
        }
        if wants_smooth && smooth_ready {
            // Ticker / settings-scroll smoothness (2.10.11):
            // repaint at display rate so motion is continuous
            // instead of stepping at the idle cadence.
            ctx.request_repaint();
        } else if wants_smooth {
            // Inside the 0.3s gate: keep the basic 33ms
            // cadence (nothing freezes or jumps), and wake
            // exactly when smooth rendering is due to start.
            let wait = self.smooth_render_at
                .map(|t| t.saturating_duration_since(now))
                .unwrap_or(Duration::from_millis(250));
            ctx.request_repaint_after(
                wait.min(Duration::from_millis(33)).max(Duration::from_millis(1)),
            );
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
        (pal, texts, live, frame_start)
    }

}
