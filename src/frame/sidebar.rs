//! Sidebar chrome (split from frame.rs in 2.10.42; behaviour unchanged).

use crate::*;

impl App {
    pub(crate) fn frame_sidebar(&mut self, ctx: &egui::Context, pal: &theme::Palette, texts: &i18n::T, live: bool) {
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
                                    View::Ripple => TabPage::Ripple,
                                    View::List => TabPage::List,
                                    View::Focus => TabPage::Single,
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
                                    TabPage::Ripple => View::Ripple,
                                    TabPage::List => View::List,
                                    TabPage::Single => View::Focus,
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
                            Vec2::splat(34.0)), pal);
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
                    .filter(|(_, i)| !matches!(i, SidebarItem::Mini)).collect();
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
                        SidebarItem::Ripple => (theme::NavIcon::Ripple, texts.ripple, None, self.view == View::Ripple),
                        SidebarItem::List => (theme::NavIcon::List, texts.list_mode, None, self.view == View::List),
                        SidebarItem::Single => (theme::NavIcon::Single, texts.single_chart, Some(current_coin.clone()), self.view == View::Focus),
                        SidebarItem::Mini => (theme::NavIcon::Mini, texts.mini_mode, None, false),
                    };
                    let (c, r, dragged, stopped, pointer) =
                        nav_item(ui, icon, label, sub.as_deref(), active, pal, false);
                    // Alarm badge (2.10.53): unseen Grid
                    // Ripple alarms count on the Ripple row
                    // only -- the sole off-page trace, no
                    // popup. Clears on entering the page.
                    if matches!(item, SidebarItem::Ripple)
                        && self.ripple_alarm_unseen > 0
                        && self.view != View::Ripple
                    {
                        let bp = ui.painter_at(r);
                        let badge = Rect::from_center_size(
                            Pos2::new(r.right() - 18.0, r.center().y),
                            Vec2::new(22.0, 18.0),
                        );
                        bp.rect_filled(badge, 8.0, pal.down);
                        bp.text(
                            badge.center(),
                            egui::Align2::CENTER_CENTER,
                            format!("{}", self.ripple_alarm_unseen.min(9)),
                            egui::FontId::proportional(11.5),
                            egui::Color32::WHITE,
                        );
                    }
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
                            for (j, rr) in rects.iter().take(modes.len()).enumerate() {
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
                            SidebarItem::Ripple => self.switch_view(View::Ripple),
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
                    // DB slow mode marker (2.10.60): the
                    // status line itself says slow is on,
                    // beside the HL保障 16/s guarantee --
                    // visible without opening Settings.
                    // Auto-fit: measure the real glyph
                    // width and shrink 11 -> 9pt until the
                    // whole line fits the sidebar text
                    // width; never truncate the marker.
                    let slow_suffix = if self.settings.db_slow_mode {
                        if zh { " · 慢速" } else { " · slow" }
                    } else {
                        ""
                    };
                    let db_label = |ui: &mut egui::Ui, text: String, color: egui::Color32| {
                        let avail = ui.available_width();
                        let mut size = 11.0f32;
                        while size > 9.0 {
                            let w = ui.fonts(|f| {
                                f.layout_no_wrap(
                                    text.clone(),
                                    egui::FontId::proportional(size),
                                    color,
                                )
                                .size()
                                .x
                            });
                            if w <= avail {
                                break;
                            }
                            size -= 0.5;
                        }
                        ui.label(RichText::new(text).color(color).size(size));
                    };
                    // 429 cooldown is shown truthfully
                    // (2.10.50): the HL保障 line must not
                    // read "ready" while dispatch is
                    // parked in a rate-limit cooldown.
                    if let Some(until) = self.rate_cooldown_until
                        .filter(|u| Instant::now() < *u)
                    {
                        let secs = until.duration_since(Instant::now()).as_secs() + 1;
                        db_label(ui, if zh {
                            format!("限流冷卻 {secs}s · HL保障 16/s{slow_suffix}")
                        } else {
                            format!("rate-limit cooldown {secs}s · HL cap 16/s{slow_suffix}")
                        }, pal.down);
                        ui.add(egui::ProgressBar::new(0.0)
                            .desired_width(ui.available_width())
                            .desired_height(6.0));
                        ui.add_space(4.0);
                    }
                    if pending > 0 || self.prefetch_total > self.prefetch_done {
                        let frac = prefetch_frac(
                            self.prefetch_done, self.prefetch_total, pending);
                        // ETA floor (2.10.1): queued weight /
                        // refill rate. Cold backfill (2.10.47
                        // tiers) is 1m top-48 ~1.1k weight
                        // first, then 5m top-100 ~2.1k,
                        // inside the 16 weight/sec cap.
                        let queued_weight: f64 = self.history_queue.iter()
                            .map(|r| candle_request_weight(r.fetch_points))
                            .sum();
                        let eta_min = prefetch_eta_secs_slow(
                            queued_weight,
                            self.settings.refresh_secs,
                            self.settings.db_slow_mode,
                        )
                        .div_ceil(60);
                        db_label(ui, format!(
                            "{} {:.0}% · {} · {}{}",
                            if zh { "DB 預載" } else { "DB prefetch" },
                            frac * 100.0, pending,
                            if zh {
                                format!("約{eta_min}分")
                            } else {
                                format!("~{eta_min}m")
                            },
                            slow_suffix,
                        ), pal.muted);
                        ui.add(egui::ProgressBar::new(frac)
                            .desired_width(ui.available_width())
                            .desired_height(6.0));
                    } else if self.prefetch_total > 0 {
                        // 2.10.45 guarantee, visible: Terminal
                        // REST queues at max 16 weight/sec,
                        // HL web/app keeps 240/min headroom.
                        db_label(ui, if zh {
                            format!("DB 就緒 · HL保障 16/s{slow_suffix}")
                        } else {
                            format!("DB ready · HL cap 16/s{slow_suffix}")
                        }, pal.muted);
                        ui.add(egui::ProgressBar::new(1.0)
                            .desired_width(ui.available_width())
                            .desired_height(6.0));
                    } else {
                        db_label(ui, if zh {
                            format!("DB 預載…{slow_suffix}")
                        } else {
                            format!("DB prefetch…{slow_suffix}")
                        }, pal.muted);
                        ui.add(egui::ProgressBar::new(0.0)
                            .desired_width(ui.available_width())
                            .desired_height(6.0));
                    }
                    ui.add_space(4.0);
                }
                let (c, r, _, _, _) = nav_item(
                    ui, theme::NavIcon::Settings, texts.settings, None,
                    self.view == View::Settings, pal, false,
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
                        let (rect, _) = ui.allocate_exact_size(
                            Vec2::new(avail_w, 36.0), egui::Sense::hover());
                        // Hit area (2.10.64): 36 -> 44 tall,
                        // +-4y into separator/language gaps.
                        let resp = ui.interact(
                            anim::hit_rect(rect, Vec2::new(avail_w, 44.0), (0.0, 4.0, 0.0, 4.0)),
                            ui.id().with("sidebar-mini-hit"),
                            egui::Sense::click(),
                        );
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
                            self.hold_toggle_visual().0,
                            self.hold_toggle_visual().1,
                            ctx.pixels_per_point(),
                            pal,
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
                                    self.hold_toggle_release =
                                        Some((Instant::now(), 1.0));
                                    self.toggle_mini(ctx);
                                }
                            }
                        } else if self.hold_toggle_source == 2 {
                            if self.hold_toggle_at.is_some()
                                && !self.hold_toggle_fired
                            {
                                self.hold_toggle_release = Some((
                                    Instant::now(),
                                    self.hold_toggle_progress(),
                                ));
                            }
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
                                pal,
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
                    let (vrect, _) = ui.allocate_exact_size(
                        Vec2::new(avail_w, 30.0), egui::Sense::hover());
                    // Hit area (2.10.64): 30 -> 40 tall
                    // (-3y row gap / +7y bottom margin).
                    let resp = ui.interact(
                        anim::hit_rect(vrect, Vec2::new(avail_w, 44.0), (0.0, 3.0, 0.0, 7.0)),
                        ui.id().with("sidebar-version-hit"),
                        egui::Sense::click_and_drag(),
                    );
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
                        // Early release springs back (2.10.62);
                        // a fired hold already set its pop.
                        if matches!(act, Act::Check)
                            && !self.version_hold_fired
                        {
                            if let Some(t) = self.version_hold_at {
                                self.version_hold_release = Some((
                                    Instant::now(),
                                    hold_frac(
                                        t.elapsed().as_secs_f32(),
                                        HOLD_TOGGLE_SECS,
                                    ),
                                ));
                            }
                        }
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
                    // Hold-to-check (2.10.62 press/agitate/
                    // release, no progress fill).
                    let hold_frac = if matches!(act, Act::Check) {
                        self.version_hold_at
                            .map(|t| hold_frac(t.elapsed().as_secs_f32(), HOLD_TOGGLE_SECS))
                            .unwrap_or(0.0)
                    } else { 0.0 };
                    let hold_release = self.version_hold_release.and_then(
                        |(at, from)| {
                            let t = at.elapsed().as_secs_f32()
                                / hyperliquid_terminal::model::HOLD_RELEASE_SECS;
                            if t < 1.0 { Some((t, from)) } else { None }
                        },
                    );
                    if hold_release.is_some() {
                        ui.ctx().request_repaint();
                    }
                    anim::hold_surface(&vp, vrect, hold_frac, hold_release, hot, pal);
                    if matches!(self.update_state, UpdateState::Checking) {
                        // Checking: button wave + flowing beam,
                        // NO orb (2.10.62 -- orb is on the
                        // ripple event card), then firework
                        // on completion. Advance the integrated
                        // phases by this frame's dt (frozen only
                        // under the CHECK_PROGRESS preview hook).
                        if env_override("CHECK_PROGRESS").is_none() {
                            let dt = ui.ctx().input(|i| i.stable_dt);
                            self.check_motion.advance(dt);
                        }
                        anim::checking_wave(&vp, vrect, &self.check_motion, pal);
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
                            self.version_hold_release =
                                Some((Instant::now(), 1.0));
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
    }

}
