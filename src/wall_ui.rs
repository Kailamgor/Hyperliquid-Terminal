//! Wall grid UI.
//! Split from main.rs in 2.10.0; behaviour unchanged.

use crate::*;

impl App {
    pub(crate) fn ui_wall(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, texts: &i18n::T) {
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
            // Smooth wheel (2.10.23): feed smooth_scroll_delta
            // (one notch spread over frames) into the same
            // accumulator, so points step gradually instead
            // of jumping; clamp 60-180 unchanged.
            let smooth_y = ui.ctx().input(|i| i.smooth_scroll_delta.y);
            if smooth_y != 0.0 {
                self.wheel_accum_px += smooth_y;
                let (points, remainder) =
                    wall_wheel_points(self.settings.points, self.wheel_accum_px);
                self.wheel_accum_px = remainder;
                self.wheel_set_points(points);
                ui.ctx().request_repaint();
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
        // Selection frame follows input (2.10.24, Yip:
        // mouse/keyboard no input -> no selection frame).
        // Mouse movement / press / wheel over the Wall and
        // any key press (recorded in frame.rs) show it;
        // 2.2s still then a 0.3s fade and it is gone, so a
        // resting mouse leaves a clean Wall. Preview hook
        // HLTERMINAL_SELECTION=1 pins it on for shots.
        if pointer_over_wall {
            let mouse_input = ui.ctx().input(|i| {
                i.pointer.delta() != egui::Vec2::ZERO
                    || i.pointer.any_pressed()
                    || i.raw_scroll_delta.x.abs() > 0.01
                    || i.raw_scroll_delta.y.abs() > 0.01
            });
            if mouse_input {
                self.wall_mouse_input_at = Some(Instant::now());
            }
        }
        let force_selection =
            std::env::var("HLTERMINAL_SELECTION").as_deref() == Ok("1");
        let mouse_alpha = if force_selection {
            1.0
        } else if pointer_over_wall {
            wall_selection_alpha(
                self.wall_mouse_input_at.map(|t| t.elapsed().as_secs_f32()),
            )
        } else {
            0.0
        };
        let key_alpha = if force_selection {
            1.0
        } else {
            wall_selection_alpha(
                self.wall_key_input_at.map(|t| t.elapsed().as_secs_f32()),
            )
        };
        let cursor_alpha = mouse_alpha.max(key_alpha);
        // Wake for the fade: repaint through the 0.3s fade,
        // and once when the hold expires to start it.
        if !force_selection && cursor_alpha > 0.0 {
            let recent = [self.wall_mouse_input_at, self.wall_key_input_at]
                .into_iter().flatten()
                .map(|t| t.elapsed().as_secs_f32())
                .fold(f32::INFINITY, f32::min);
            if recent > 2.2 {
                ui.ctx().request_repaint();
            } else if recent.is_finite() {
                ui.ctx().request_repaint_after(
                    Duration::from_secs_f32((2.2 - recent).max(0.01)),
                );
            }
        }
        let mut clicked: Option<usize> = None;
        let mut copy_coin: Option<String> = None;
        let mut pill_hover: Option<i64> = None;
        // Corner bubbles (2.10.35) are drawn after the
        // whole grid + selection cursor so they float over
        // the frame line; cells only report visibility.
        let mut corner_bubbles: Vec<(Rect, (Option<i32>, Option<usize>, bool))> =
            Vec::new();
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
            if let Some(mut m) = self.markets.get(i).cloned() {
                // Badge preview seed (2.10.33): pin a long
                // coin name + an xyz coin on cells 6/7 so
                // shots verify bubble fit on the worst header
                // (synthetic; candles keyed by the real coin
                // are read below before this rename matters
                // -- slice uses the renamed key, so copy the
                // series across first).
                if std::env::var("HLTERMINAL_WALL_BADGES").as_deref() == Ok("1")
                    && (i == 5 || i == 6)
                {
                    let name = if i == 5 { "FARTCOINLONG" } else { "xyz:TSLA" };
                    if let Some(cs) = self.candles.get(&m.coin).cloned() {
                        self.candles.insert(name.to_string(), cs);
                    }
                    m.coin = name.to_string();
                }
                let empty: Vec<Candle> = Vec::new();
                let cs = self.candles.get(&m.coin).unwrap_or(&empty);
                // trim to configured points for display + window %
                let slice: &[Candle] = if cs.len() > self.settings.points {
                    &cs[cs.len() - self.settings.points..]
                } else {
                    cs
                };
                let starred = self.settings.watchlist.iter().any(|c| c == &m.coin);
                // Corner-bubble values + gate (2.10.35):
                // rank delta / anomaly count as before;
                // selected = cursor cell while its frame is
                // visible; triggered = inside the 15-minute
                // rank-change window. The preview hook pins
                // synthetic states (labelled): cells 1-2
                // triggered (bubbles up with no hover),
                // cells 3-6 selected/hover states, cell 7
                // expired trigger + unselected (clean), the
                // rest clean -- one shot shows every state.
                let synthetic = std::env::var("HLTERMINAL_WALL_BADGES")
                    .as_deref() == Ok("1");
                let badge_values: (Option<i32>, Option<usize>, bool) =
                    if synthetic {
                        match i {
                            0 => (Some(5), Some(7), false),
                            1 => (Some(-4), Some(3), false),
                            2 => (Some(1), Some(0), false),
                            3 => (Some(0), Some(12), true),
                            4 => (None, None, true),
                            5 => (Some(-2), Some(1), true),
                            6 => (Some(2), Some(2), false),
                            _ => (
                                Some(((i * 7) % 9) as i32 - 4),
                                Some(i % 6),
                                i % 3 == 0,
                            ),
                        }
                    } else {
                        let delta = self.ticker_signals.get(&m.coin).map(|s| s.0);
                        let empty_events = std::collections::VecDeque::new();
                        let count = if delta.is_some()
                            || self.anomaly_events.contains_key(&m.coin)
                        {
                            Some(anomaly_count(
                                self.anomaly_events.get(&m.coin).unwrap_or(&empty_events),
                                now_ms(),
                            ))
                        } else {
                            None
                        };
                        (delta, count, anomaly_warming(self.anomaly_since_ms, now_ms()))
                    };
                let badge_selected = if synthetic {
                    (2..=5).contains(&i)
                } else {
                    wall_badge_selected(i == self.wall_cursor, cursor_alpha)
                };
                let badge_triggered = if synthetic {
                    i <= 1
                } else {
                    rank_trigger_active(
                        self.rank_triggers.get(&m.coin).copied(),
                        now_ms(),
                    )
                };
                let (cell_action, cell_hover_ts, show_bubbles) = wall::draw_cell(
                    ui,
                    rect,
                    i + 1,
                    &m,
                    slice,
                    &self.tf.clone(),
                    self.settings.points,
                    self.settings.show_volume,
                    self.settings.volume_color,
                    self.settings.clock_tz_min,
                    starred,
                    pal,
                    texts,
                    self.pill_sync_ts,
                    // Preview hooks: HLTERMINAL_ANOMALY=1 forces
                    // 1m anomaly frames on cells 2/3 for shots;
                    // HLTERMINAL_WALL_BADGES=1 pins synthetic
                    // corner-bubble values/gates (see above).
                    if std::env::var("HLTERMINAL_WALL_BADGES").as_deref() == Ok("1") {
                        (0, match i { 0 => 0.42, 1 => -0.38, _ => 0.05 })
                    } else if std::env::var("HLTERMINAL_ANOMALY").as_deref() == Ok("1")
                        && (i == 1 || i == 2) {
                        (0, if i == 1 { 0.42 } else { -0.38 })
                    } else {
                        self.ticker_signals.get(&m.coin).copied().unwrap_or((0, 0.0))
                    },
                    badge_values,
                    mouse_alpha,
                    badge_selected,
                    badge_triggered,
                );
                if cell_hover_ts.is_some() {
                    pill_hover = cell_hover_ts;
                }
                if show_bubbles {
                    corner_bubbles.push((rect, badge_values));
                }
                match cell_action {
                    wall::CellAction::Select => {
                        // Single click: select only --
                        // focus + cursor + header refresh,
                        // selection frame timed from now,
                        // no page switch (2.10.31).
                        self.focus_idx = i;
                        self.wall_cursor = i;
                        self.pinned_focus_coin = None;
                        self.wall_mouse_input_at = Some(Instant::now());
                        ui.ctx().request_repaint();
                    }
                    wall::CellAction::Open => clicked = Some(i),
                    wall::CellAction::OpenData => {
                        self.focus_idx = i;
                        self.wall_cursor = i;
                        self.pinned_focus_coin = None;
                        self.switch_view(View::Data);
                        self.chart_view.offset = 0;
                    }
                    wall::CellAction::CopyCoin => copy_coin = Some(m.coin.clone()),
                    wall::CellAction::ToggleWatch => {
                        let coin = m.coin.clone();
                        self.toggle_watch(&coin);
                    }
                    wall::CellAction::OpenHl => open_hl_page(&m.coin),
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
                // Loading skeleton (2.10.19 shimmer): a soft
                // light band travels across each placeholder
                // bar, phase-offset so bars cascade; replaces
                // the in-place alpha pulse that read as blink.
                let t = ui.input(|i| i.time);
                let skel = egui::Color32::from_rgba_unmultiplied(
                    pal.muted.r(), pal.muted.g(), pal.muted.b(), 70,
                );
                let inner = rect.shrink(10.0);
                for (j, wfrac) in [0.45f32, 0.65, 0.85].iter().enumerate() {
                    let y = inner.top() + 6.0 + j as f32 * 18.0;
                    crate::anim::shimmer_bar(
                        &painter,
                        Rect::from_min_size(
                            Pos2::new(inner.left(), y),
                            Vec2::new(inner.width() * wfrac, 10.0),
                        ),
                        t,
                        j as f32 * 0.22 + (rect.min.x + rect.min.y) * 0.001,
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
        // RPG cell cursor (2.9.2): arrows move it, Enter
        // opens that cell's Single chart. Shown only while
        // mouse/keyboard input is recent (2.10.24) -- a
        // still Wall carries no selection frame.
        if cursor_alpha > 0.01 {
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
                    // Normal selection = light/pale set
                    // (2.10.14): soft accent tint frame, the
                    // strong glow beam is reserved for 1m
                    // anomaly cells.
                    let a = pal.accent;
                    ui.painter().rect_stroke(
                        rect.shrink(0.75),
                        7.25,
                        egui::Stroke::new(1.5_f32,
                            egui::Color32::from_rgba_unmultiplied(
                                a.r(), a.g(), a.b(),
                                (150.0 * cursor_alpha) as u8)),
                        egui::StrokeKind::Inside,
                    );
                }
            }
        }
        // Floating corner bubbles last (2.10.35): over the
        // cell frames, anomaly glow and selection cursor.
        for (rect, badge) in &corner_bubbles {
            wall::draw_corner_bubbles(ui, *rect, *badge, pal);
        }
        // Pill sync (2.10.8): the hovered cell's candle
        // time drives every other chart next frame; leaving
        // the charts clears it so pills never stick.
        // While the picker overlay is open it owns the
        // sync time (its sparklines); the wall behind must
        // not clear it every frame and flicker.
        let next_sync = if pill_hover.is_some() {
            pill_hover
        } else if self.picker_open.is_none() {
            None
        } else {
            self.pill_sync_ts
        };
        if next_sync != self.pill_sync_ts {
            self.pill_sync_ts = next_sync;
            ui.ctx().request_repaint();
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

    // List mode (sidebar #2, 2.7): three market Top-48 tabs plus
    // a watchlist tab, full-market search, clickable sort headers,
    // star toggles, sparkline + window % per row. Clicking a row
    // opens that coin's Single K-Line; wall scope follows.
}

