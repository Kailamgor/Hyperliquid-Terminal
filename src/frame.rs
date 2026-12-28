//! eframe update loop: input, keyboard, layout, sidebar rendering.
//! Split from main.rs in 2.10.0; behaviour unchanged.

use crate::*;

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
        // Data-card float (2.10.32): same gate -- while
        // the hover card is open, underlying tooltips
        // stay suppressed (its own use hover_text_top).
        // Published from last frame's state here and
        // refreshed inside ui_data the moment it opens
        // or closes.
        set_data_card_float_open(
            ctx,
            self.view == View::Data
                && (self.data_hover.open.is_some() || self.data_hover_pin.is_some()),
        );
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
        self.ensure_data_ws(ctx);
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
        if !self.candle_queue.is_empty() || self.rate_cooldown_until.is_some() {
            // Paced queue / cooldown wakeup (2.9.7).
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

        // Keyboard (2.9.2 final map, not while typing in an input):
        //   Wall   arrows select cell, Enter opens Single,
        //          T TF (Shift+T back), G grid (Shift+G back)
        //   Single Left/Right coin, Up/Down shown tier, T TF, P pause
        //   List   Up/Down row, Enter opens Single, T TF, L back
        //   1/2/3/4 HL/Crypto/xyz/watch picker, F1-F4 modes,
        //   L Wall/List, Space/M mini, Tab Wall/List/Single/Settings
        //   (Ctrl+Esc also opens Settings), hold Tab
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
        // Settings leave popup removed (2.10.23 immediate
        // apply): no popup keys, leaving never asks.
        // Ctrl+Esc opens Settings (2.10.22, Yip: 設定不入
        // Tab，設定 Ctrl+Esc): Tab now cycles Wall/List/Single
        // only. Ctrl+Esc is consumed here so it never reads as
        // a short/long Esc gesture; inside Settings it is a
        // no-op (already there, no return popup). Note: on
        // Windows Ctrl+Esc also opens the Start menu at OS
        // level — the app still receives the key when focused
        // on most builds; F4 / sidebar click / hold-Esc remain.
        if ctx.input(|i| i.modifiers.ctrl
            && i.key_pressed(egui::Key::Escape))
        {
            if self.view != View::Settings {
                self.close_panels();
                self.focus_zone = None;
                self.cheatsheet = false;
                self.pending_letter = None;
                self.switch_view(View::Settings);
            }
            self.esc_down_at = None;
            self.esc_long_fired = false;
            self.last_esc_at = None;
            ctx.input_mut(|i| {
                i.events.retain(|e| !matches!(e,
                    egui::Event::Key { key: egui::Key::Escape, .. }));
            });
        }
        // Settings shortcuts (2.10.23): Tab / F1-F4 / Esc
        // leave directly (edits already applied); letter
        // search and 1-4 picker stay off on this page so
        // typing cannot open panels over the controls.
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
            && !self.text_input_focused && self.view != View::Settings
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
                            // Cheatsheet on every page,
                            // Settings included (2.10.23).
                            self.cheatsheet = tab_down;
                            if !tab_down {
                                self.tab_down_at = None;
                            }
                        }
                        TabGesture::ShortTap => {
                            // Tab directly cycles sidebar pages
                            // (2.9.6; 2.10.22 Settings removed):
                            // Wall -> List -> Single -> Wall
                            // (sidebar drag order, Mini skipped);
                            // Shift+Tab backwards. Settings is
                            // Ctrl+Esc / F4 / sidebar click.
                            // One tap switches page at once —
                            // no sidebar-focus/Enter step.
                            if !self.mini {
                                let cur = match self.view {
                                    View::Wall => TabPage::Wall,
                                    View::List => TabPage::List,
                                    View::Focus => TabPage::Single,
                                    View::Data => TabPage::Data,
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
                                // Sidebar rows: 3 drag modes,
                                // Data, Settings (2.10.28).
                                let mode_pos = |item: SidebarItem| {
                                    self.settings.sidebar_order.iter()
                                        .filter(|i| !matches!(i, SidebarItem::Mini | SidebarItem::Data))
                                        .position(|i| *i == item).unwrap_or(0)
                                };
                                self.sidebar_sel = match next {
                                    TabPage::Settings => 4,
                                    TabPage::Data => 3,
                                    TabPage::Wall => mode_pos(SidebarItem::Wall),
                                    TabPage::List => mode_pos(SidebarItem::List),
                                    TabPage::Single => mode_pos(SidebarItem::Single),
                                };
                                self.switch_view(match next {
                                    TabPage::Wall => View::Wall,
                                    TabPage::List => View::List,
                                    TabPage::Single => View::Focus,
                                    TabPage::Data => View::Data,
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
                                // Rows: drag modes, Data,
                                // Settings pinned bottom.
                                if self.sidebar_sel >= 4 {
                                    self.switch_view(View::Settings);
                                } else if self.sidebar_sel == 3 {
                                    self.switch_view(View::Data);
                                } else {
                                    let modes: Vec<SidebarItem> = self.settings.sidebar_order.iter()
                                        .copied()
                                        .filter(|i| !matches!(i, SidebarItem::Mini | SidebarItem::Data))
                                        .collect();
                                    match modes.get(self.sidebar_sel) {
                                        Some(SidebarItem::Wall) => self.switch_view(View::Wall),
                                        Some(SidebarItem::List) => self.switch_view(View::List),
                                        Some(SidebarItem::Single) => self.switch_view(View::Focus),
                                        _ => {}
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
                                if matches!(self.view, View::Focus | View::Data) {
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
                                let pool = self.markets.len();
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
                            View::Focus | View::Data => {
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
                        } else if self.view != View::Settings {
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
                    } else if self.view != View::Settings {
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
                } else if pressed(egui::Key::F5) {
                    self.switch_view(View::Data);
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
                        // PgUp/PgDn page the Wall 24 cells at
                        // a time through the whole pool
                        // (2.10.40), clamped at both ends;
                        // browsing only, selection stays.
                        if pressed(egui::Key::PageDown) {
                            let next = wall_page_step(
                                self.grid_page, self.markets.len(), 1);
                            self.wall_set_page(next);
                        } else if pressed(egui::Key::PageUp) {
                            let next = wall_page_step(
                                self.grid_page, self.markets.len(), -1);
                            self.wall_set_page(next);
                        }
                        let pool = self.markets.len();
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
                    View::Focus | View::Data => {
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
            if !sidebar_focus && matches!(self.view, View::Focus | View::Data)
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
                    View::Data => "data",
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
                    // Mini row = Dock mode cell (2.10.2):
                    // same width as a ticker cell and same
                    // 16px side margin as the Dock content,
                    // so the toggle does not jump on landing.
                    let row = egui::Rect::from_min_size(
                        egui::Pos2::new(
                            rect.left() + if self.mini { 6.0 } else { 0.0 },
                            rect.bottom() - row_h,
                        ),
                        Vec2::new(
                            if self.mini {
                                (DOCK_W - 32.0 - 24.0) / 5.0
                            } else {
                                rect.width().min(196.0)
                            },
                            row_h,
                        ),
                    );
                    draw_mode_toggle(
                        &painter,
                        row,
                        if self.mini { "Hold to Dashboard" } else { "Hold to Dock" },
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
                        // Side margins 16 (2.9.44): info text
                        // and chart edge sat flush/clipped at
                        // 8 on the real machine; 16 gives the
                        // Dock breathing room both sides.
                        .inner_margin(egui::Margin { left: 16, right: 16, top: 8, bottom: 8 }),
                )
                .show(ctx, |ui| self.ui_mini(ui, &pal, &texts));
            self.ui_cheatsheet(ctx, &pal, &texts);
            self.record_frame(frame_start);
            self.ui_settings_return_popup(ctx, &pal);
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
                    // Smooth wheel (2.10.23): smooth delta +
                    // fractional accumulator, page steps emit
                    // gradually; ends still stop (tab_step_page).
                    let raw_y = ui.ctx().input(|i| i.smooth_scroll_delta.y);
                    if hovered && raw_y != 0.0 {
                        if self.toolbar_wheel.0 != 30 {
                            self.toolbar_wheel = (30, 0.0);
                        }
                        let (steps, remainder) =
                            wheel_steps(self.toolbar_wheel.1, -raw_y, 40.0);
                        self.toolbar_wheel.1 = remainder;
                        ctx.request_repaint();
                        if steps != 0 {
                            let dir = if steps > 0 { 1 } else { -1 };
                            for _ in 0..steps.abs() {
                                let cur = match self.view {
                                    View::Wall => TabPage::Wall,
                                    View::List => TabPage::List,
                                    View::Focus => TabPage::Single,
                                    View::Data => TabPage::Data,
                                    View::Settings => TabPage::Settings,
                                };
                                let next = tab_step_page(
                                    &self.settings.sidebar_order, cur, dir);
                                // Sidebar wheel steps through
                                // Settings like any page
                                // (2.10.23, ends still stop).
                                self.focus_zone = None;
                                self.switch_view(match next {
                                    TabPage::Wall => View::Wall,
                                    TabPage::List => View::List,
                                    TabPage::Single => View::Focus,
                                    TabPage::Data => View::Data,
                                    TabPage::Settings => View::Settings,
                                });
                            }
                        }
                    }
                }
                // Brand block (2.9.45): the exe-icon logo
                // tile + wordmark, same logo as the title
                // bar. Name in text colour (accent is for
                // focus/selected/live only), TERMINAL muted
                // under it, live dot + label on the second
                // line at the right.
                {
                    let (brect, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 44.0), egui::Sense::hover());
                    let bp = ui.painter_at(brect);
                    theme::draw_logo(&bp,
                        Rect::from_center_size(
                            Pos2::new(brect.left() + 17.0, brect.center().y),
                            Vec2::splat(34.0)), &pal);
                    bp.text(Pos2::new(brect.left() + 44.0, brect.top() + 13.0),
                        egui::Align2::LEFT_CENTER, "Hyperliquid",
                        egui::FontId::proportional(16.5), pal.text);
                    bp.text(Pos2::new(brect.left() + 44.0, brect.top() + 32.0),
                        egui::Align2::LEFT_CENTER, "T E R M I N A L",
                        egui::FontId::proportional(10.0), pal.muted);
                    let live_label = if live {
                        if self.settings.lang == Lang::Zh { "即時" } else { "LIVE" }
                    } else { texts.stale };
                    let live_col = if live { pal.up } else { pal.down };
                    bp.text(Pos2::new(brect.right(), brect.top() + 32.0),
                        egui::Align2::RIGHT_CENTER, live_label,
                        egui::FontId::proportional(10.5), live_col);
                    let lw = ui.fonts(|f| f.layout_no_wrap(
                        live_label.to_string(),
                        egui::FontId::proportional(10.5), live_col).size().x);
                    bp.circle_filled(
                        Pos2::new(brect.right() - lw - 9.0, brect.top() + 32.0),
                        3.5, live_col);
                }
                ui.add_space(12.0);

                // Drag-reorderable entries: modes group,
                // then tools group; Settings is pinned below,
                // above language/theme, and never drags.
                let order = self.settings.sidebar_order.clone();
                // 2.9.13: Mini is an independent button below the
                // modes, not part of the drag-reorder group and
                // never in the Tab page cycle.
                let modes: Vec<(usize, SidebarItem)> = order.iter().copied().enumerate()
                    .filter(|(_, i)| !matches!(i, SidebarItem::Mini | SidebarItem::Data)).collect();
                let mut drag_move: Option<(usize, usize)> = None;
                let mut fx_active_rect: Option<Rect> = None;
                let mut drag_end = false;
                for (pos, (idx, item)) in modes.iter().enumerate() {
                    let (idx, item) = (*idx, item);
                    if pos > 0 {
                        ui.add_space(4.0);
                    }
                    let (icon, label, sub, active): (theme::NavIcon, &str, Option<String>, bool) = match item {
                        SidebarItem::Wall => (theme::NavIcon::Wall, texts.wall, None, self.view == View::Wall),
                        SidebarItem::List => (theme::NavIcon::List, texts.list_mode, None, self.view == View::List),
                        SidebarItem::Single => (theme::NavIcon::Single, texts.single_chart, Some(current_coin.clone()), self.view == View::Focus),
                        SidebarItem::Data => (theme::NavIcon::Data, texts.data_page, Some(current_coin.clone()), self.view == View::Data),
                        SidebarItem::Mini => (theme::NavIcon::Mini, texts.mini_mode, None, false),
                    };
                    let (c, r, dragged, stopped, pointer) =
                        nav_item(ui, icon, label, sub.as_deref(), active, &pal, false);
                    if active { fx_active_rect = Some(r); }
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
                            SidebarItem::Data => self.switch_view(View::Data),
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


                // Data page row (2.10.28): pinned between
                // the Single group and Settings, self-drawn
                // footprint icon, focus coin as sub-label.
                ui.add_space(4.0);
                {
                    let (c, r, _, _, _) = nav_item(
                        ui, theme::NavIcon::Data, texts.data_page,
                        Some(current_coin.as_str()), self.view == View::Data, &pal, false,
                    );
                    if self.view == View::Data { fx_active_rect = Some(r); }
                    self.sidebar_item_rects.push(r);
                    if c {
                        self.switch_view(View::Data);
                    }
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
                        // ETA floor (2.10.1): queued weight /
                        // refill rate. Cold full backfill is
                        // ~102k weight = ~96 min at 99% budget;
                        // showing it beats a % that looks stuck.
                        let queued_weight: f64 = self.history_queue.iter()
                            .map(|r| candle_request_weight(r.fetch_points))
                            .sum();
                        let eta_min = prefetch_eta_secs(
                            queued_weight, self.settings.refresh_secs)
                            .div_ceil(60);
                        ui.label(RichText::new(format!(
                            "{} {:.0}% · {} · {}",
                            if zh { "DB 預載" } else { "DB prefetch" },
                            frac * 100.0, pending,
                            if zh {
                                format!("約{eta_min}分")
                            } else {
                                format!("~{eta_min}m")
                            },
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
                    ui, theme::NavIcon::Settings, texts.settings, None,
                    self.view == View::Settings, &pal, false,
                );
                self.sidebar_item_rects.push(r);
                if self.view == View::Settings { fx_active_rect = Some(r); }
                if c {
                    self.switch_view(View::Settings);
                }
                // Shared-element sidebar indicator (2.10.5):
                // one accent bar slides between nav rows
                // (kylig-fx SharedElement pattern, self-
                // written in anim.rs) instead of jumping.
                if let Some(ar) = fx_active_rect {
                    let dt = ctx.input(|i| i.stable_dt).min(0.05);
                    let target = ar.center().y;
                    let cur = self.fx_nav_y.unwrap_or(target);
                    let y = anim::slide_toward(cur, target, dt);
                    if (y - target).abs() > 0.01 { ctx.request_repaint(); }
                    self.fx_nav_y = Some(y);
                    // Stretch while travelling (2.10.19): the
                    // bar elongates toward its target in
                    // proportion to remaining distance and
                    // settles back to 24px on arrival -- the
                    // shared-element slide reads as motion,
                    // not a teleporting dash.
                    let stretch = ((target - y).abs() * 0.55).min(30.0);
                    let bar_h = 24.0 + stretch;
                    let bar = Rect::from_min_size(
                        Pos2::new(ar.left() + 4.0, y - bar_h / 2.0),
                        Vec2::new(3.0, bar_h));
                    ui.painter_at(bar.expand(2.0)).rect_filled(bar, 1.5, pal.accent);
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
                            if self.mini { "Hold to Dashboard" } else { "Hold to Dock" },
                            self.mini,
                            self.hold_toggle_progress(),
                            ctx.pixels_per_point(),
                            &pal,
                        );
                        let resp = resp.hover_text(if self.settings.lang == Lang::Zh { "長按去 Dock" } else { "Hold to Dock" });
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
                                    d.lang = lang;
                                }
                                self.settings.save(&self.db); // immediate (2.10.23)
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
                                    d.theme = mode;
                                }
                                self.settings.save(&self.db); // immediate (2.10.23)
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
                    // Fixed font size every state (2.9.48): the
                    // old auto-shrink made the label jump size
                    // between states. 10.5pt fits the longest
                    // short label in the 148px text area.
                    let font_size = 10.5f32;
                    let lines = vec![label.clone()];
                    let (vrect, resp) = ui.allocate_exact_size(
                        Vec2::new(avail_w, 30.0), egui::Sense::click_and_drag());
                    self.version_rect = Some(vrect);
                    // 2.10.28 residual-glow fix: clear hold
                    // state BEFORE drawing when the pointer
                    // is no longer down (or the button left
                    // the Check action, e.g. checking
                    // started). The old order drew one more
                    // full-charge frame on release and then
                    // reset without requesting a repaint, so
                    // the glow could stick as the last
                    // presented frame.
                    let prev_hold = self.version_hold_at.is_some();
                    if !matches!(act, Act::Check) || !resp.is_pointer_button_down_on() {
                        self.version_hold_at = None;
                        self.version_hold_fired = false;
                    }
                    if fx_clear_repaint_needed(
                        false, false,
                        prev_hold, self.version_hold_at.is_some(),
                        false, false,
                    ) {
                        ui.ctx().request_repaint();
                        ui.ctx().request_repaint_after(Duration::from_millis(16));
                    }
                    let vp = ui.painter_at(vrect);
                    // Hold-to-check (2.9.48): same dark surface
                    // + dark overlay as every hold button.
                    let hold_frac = if matches!(act, Act::Check) {
                        self.version_hold_at
                            .map(|t| hold_frac(t.elapsed().as_secs_f32(), HOLD_TOGGLE_SECS))
                            .unwrap_or(0.0)
                    } else { 0.0 };
                    anim::hold_surface(&vp, vrect, hold_frac, hot, &pal);
                    if matches!(self.update_state, UpdateState::Checking) {
                        // Checking: button wave + orb + flowing
                        // beam (2.10.30 slow-to-fast ramp, one
                        // agitation trunk), then border firework
                        // on completion. Advance the integrated
                        // phases by this frame's dt (frozen only
                        // under the CHECK_PROGRESS preview hook).
                        if env_override("CHECK_PROGRESS").is_none() {
                            let dt = ui.ctx().input(|i| i.stable_dt);
                            self.check_orb.advance(dt);
                        }
                        anim::checking_wave(&vp, vrect, &self.check_orb, &pal);
                        ui.ctx().request_repaint();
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
                        resp.hover_text(format!("{tooltip}\n{e}"))
                    } else {
                        resp.hover_text(tooltip)
                    };
                    if matches!(act, Act::Check) && resp.is_pointer_button_down_on() {
                        let start = *self.version_hold_at.get_or_insert_with(Instant::now);
                        ui.ctx().request_repaint();
                        if !self.version_hold_fired
                            && start.elapsed().as_secs_f32() >= HOLD_TOGGLE_SECS
                        {
                            self.version_hold_fired = true;
                            self.start_update_check();
                        }
                    }
                    if resp.clicked() {
                        match act {
                            Act::Check => {}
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

        // ---- Bottom bar (2.10.13): ONE row at the very bottom --
        // shortcut keycaps left, status + clock right, same row,
        // vertically centred. Replaces the old two stacked rows
        // (hints above status/clock). Wall/List/Single/Settings
        // share this bar; Dock keeps its own bottom row.
        // Narrow windows shed secondary items in order: shortcut
        // labels first, then frame-ms, then trailing hint
        // segments; status message truncates in the middle.
        // Clock and LIVE/STALE are never dropped.
        egui::TopBottomPanel::bottom("statusbar")
            .exact_height(40.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(pal.sidebar_bg)
                    .inner_margin(egui::Margin { left: 12, right: 12, top: 7, bottom: 9 }),
            )
            .show(ctx, |ui| {
                let zh = self.settings.lang == Lang::Zh;
                let measure = |ui: &egui::Ui, text: &str, size: f32| {
                    ui.painter()
                        .layout_no_wrap(
                            text.to_string(),
                            egui::FontId::proportional(size),
                            egui::Color32::WHITE,
                        )
                        .size()
                        .x
                };
                let mut segs: Vec<(&str, &str)> = if !self.settings.show_shortcut_hints {
                    Vec::new()
                } else if self.focus_zone == Some(FocusZone::Sidebar) {
                    vec![("↑↓", if zh {"側欄"} else {"Sidebar"}), ("Enter", ""), ("Tab", ""), ("Esc", if zh {"返"} else {"back"})]
                } else if self.picker_open.is_some() {
                    vec![("↑↓", if zh {"揀幣"} else {"coin"}), ("Enter", ""), ("Esc", if zh {"閂"} else {"close"})]
                } else {
                    match self.view {
                        View::Wall => vec![("↑↓←→", if zh {"揀格"} else {"cell"}), ("PgUp/PgDn", if zh {"翻頁24格"} else {"page 24"}), ("Enter", ""), ("T", "TF"), ("+/−", if zh {"折點"} else {"points"}), ("Tab", if zh {"切頁"} else {"page"}), ("Ctrl+Esc", if zh {"設定"} else {"Settings"})],
                        View::Focus => vec![("←→", if zh {"換幣"} else {"coin"}), (if zh {"滾輪"} else {"Wheel"}, if zh {"縮放"} else {"zoom"}), ("T", "TF"), ("Tab", if zh {"切頁"} else {"page"}), ("Ctrl+Esc", if zh {"設定"} else {"Settings"})],
                        View::List => vec![("↑↓", if zh {"揀行"} else {"row"}), ("Enter", ""), ("+/−", if zh {"折點"} else {"points"}), ("Tab", if zh {"切頁"} else {"page"}), ("L", if zh {"多圖牆"} else {"Wall"}), ("Ctrl+Esc", if zh {"設定"} else {"Settings"})],
                        View::Data => vec![("←→", if zh {"換幣"} else {"coin"}), ("T", "TF"), ("F5", if zh {"數據"} else {"Data"}), ("Tab", if zh {"切頁"} else {"page"}), ("Ctrl+Esc", if zh {"設定"} else {"Settings"})],
                        View::Settings => vec![("Tab", if zh {"切頁"} else {"page"}), ("F1–F5", if zh {"切頁"} else {"page"}), ("", if zh {"改動即時套用"} else {"Changes apply instantly"})],
                    }
                };
                let seg_w = |ui: &egui::Ui, segs: &[(&str, &str)], labels: bool| -> f32 {
                    let mut w = 0.0f32;
                    let mut first = true;
                    for (key, label) in segs {
                        if !key.is_empty() {
                            if !first { w += 6.0; }
                            w += theme::keycap_width(ui.painter(), key);
                            first = false;
                        }
                        if labels && !label.is_empty() {
                            if !first { w += 6.0; }
                            w += measure(ui, label, 11.0);
                            first = false;
                        }
                    }
                    w
                };
                let frame_text = format!(
                    "{} {:.1}/{:.0} ms \u{00b7} {}",
                    texts.frame,
                    self.frame_ms_ema,
                    self.frame_ms_peak,
                    if RENDERER_GLOW.load(std::sync::atomic::Ordering::Relaxed) {
                        "glow"
                    } else {
                        "wgpu"
                    }
                );
                let live_text = if live {
                    // WS suffix only while trunk data is
                    // actually fresh (2.10.35 honesty).
                    if self.ws_trunk_fresh() {
                        if zh { "● 即時 WS".to_string() } else { "● LIVE WS".to_string() }
                    } else if zh { "● 即時".to_string() } else { "● LIVE".to_string() }
                } else {
                    let age = self.last_meta_ok.map(|t| t.elapsed().as_secs()).unwrap_or(0);
                    let retry = self.next_retry_at
                        .map(|t| t.saturating_duration_since(Instant::now()).as_secs())
                        .unwrap_or(0);
                    format!("● {} {}s · ×{} · {}s", texts.stale, age, self.meta_fail_count, retry)
                };
                let clock_str = if self.settings.show_clock {
                    clock_text(self.settings.clock_tz_min)
                } else {
                    String::new()
                };
                let saved = self.saved_at
                    .map(|t| t.elapsed() < Duration::from_secs(3))
                    .unwrap_or(false);
                let frame_w = measure(ui, &frame_text, 11.0);
                let live_w = measure(ui, &live_text, 11.0);
                let clock_w = if clock_str.is_empty() {
                    0.0
                } else {
                    measure(ui, &clock_str, CLOCK_FONT_PT)
                };
                let saved_w = if saved { measure(ui, texts.saved, 11.0) + 10.0 } else { 0.0 };
                let avail = ui.available_width();
                let mut show_labels = true;
                let mut show_frame = true;
                let right_w = |show_frame: bool| {
                    clock_w + live_w + saved_w
                        + if show_frame { frame_w } else { 0.0 }
                        + 10.0 * (1.0 + if show_frame { 1.0 } else { 0.0 }
                            + if clock_w > 0.0 { 1.0 } else { 0.0 })
                };
                if seg_w(ui, &segs, true) + right_w(true) + 16.0 > avail {
                    show_labels = false;
                }
                if seg_w(ui, &segs, show_labels) + right_w(true) + 16.0 > avail {
                    show_frame = false;
                }
                while segs.len() > 2
                    && seg_w(ui, &segs, show_labels) + right_w(show_frame) + 16.0 > avail
                {
                    segs.pop();
                }
                let left_w = seg_w(ui, &segs, show_labels);
                let status_cap = avail - left_w - right_w(show_frame) - 28.0;

                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for (key, label) in &segs {
                        if !key.is_empty() { theme::keycap(ui, &pal, key); }
                        if show_labels && !label.is_empty() {
                            ui.label(RichText::new(*label).color(pal.muted).size(11.0));
                        }
                    }
                    if let Some((c, _, _)) = self.pending_letter {
                        theme::keycap(ui, &pal, &c.to_ascii_uppercase().to_string());
                        if show_labels {
                            ui.label(RichText::new(if zh {"再打一字搜尋"} else {"one more letter searches"}).color(pal.muted).size(11.0));
                        }
                    }
                    if !self.status_msg.is_empty() && status_cap >= 60.0 {
                        ui.add_space(12.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(status_cap, 18.0),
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
                                .hover_text(&self.status_msg);
                            },
                        );
                    }
                    // Right cluster, right-aligned on the same row:
                    // [saved] [frame ms] [LIVE/STALE] [clock]
                    ui.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            if !clock_str.is_empty() {
                                ui.label(
                                    RichText::new(&clock_str)
                                        .color(pal.text)
                                        .size(CLOCK_FONT_PT)
                                        .strong(),
                                );
                            }
                            ui.label(
                                RichText::new(&live_text)
                                    .color(if live { pal.up } else { pal.down })
                                    .size(11.0)
                                    .strong(),
                            );
                            if show_frame {
                                ui.label(
                                    RichText::new(&frame_text)
                                        .color(pal.muted)
                                        .size(11.0),
                                );
                            }
                            if saved {
                                ui.label(
                                    RichText::new(texts.saved.to_string())
                                        .color(pal.up)
                                        .size(11.0),
                                );
                            }
                        },
                    );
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
                // Page transition (2.10.19 audit: view switches
                // were the last instant cut in the app): the
                // incoming page fades in over the 180ms
                // baseline. Opacity only -- layout, hit rects
                // and data are live from the first frame, so
                // fast Tab cycling never waits on animation.
                {
                    let now = ctx.input(|i| i.time);
                    let key = match self.view {
                        View::Wall => 0u8, View::Focus => 1,
                        View::List => 2, View::Settings => 3, View::Data => 4,
                    };
                    let started: f64 = ctx.data_mut(|d| {
                        let v = d.get_temp_mut_or_insert_with(
                            egui::Id::new("fx_page"), || (key, now));
                        if v.0 != key { *v = (key, now); }
                        v.1
                    });
                    let fx = anim::entrance((now - started) as f32);
                    if fx < 1.0 {
                        ui.set_opacity(0.45 + 0.55 * fx);
                        ctx.request_repaint();
                    }
                }
                match self.view {
                    View::Wall => self.ui_wall(ui, &pal, &texts),
                    View::Focus => self.ui_focus(ui, &pal, &texts, live),
                    View::List => self.ui_list(ui, &pal, &texts),
                    View::Data => self.ui_data(ui, &pal, &texts),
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
        self.ui_settings_return_popup(ctx, &pal);
        self.ui_resize_handles(ctx);
        self.record_frame(frame_start);

        self.screenshot_hook(ctx, live);
    }
}


