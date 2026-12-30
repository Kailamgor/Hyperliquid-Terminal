//! Wall grid UI.
//! Split from main.rs in 2.10.0; behaviour unchanged.

use crate::*;

/// A fired Wall light ripple (2.10.53): coin, direction,
/// strength, fire time. Rings run WALL_LIGHT_RIPPLE_MS;
/// no alert card, no marker beyond the existing 1m%
/// text + anomaly frame.
pub(crate) struct ActiveWallLight {
    pub(crate) coin: String,
    pub(crate) up: bool,
    pub(crate) strength: f64,
    pub(crate) fired_at: Instant,
}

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
        // Wall paging (2.10.40): 24 cells a page through
        // the WHOLE ranked pool; a stale page after a pool
        // shrink clamps to the tail, never resets to air.
        let pool = self.markets.len();
        let pages = wall_page_count(pool);
        self.grid_page = wall_page_clamp(self.grid_page, pool);
        let range = wall_page_range(self.grid_page, pool);
        let vol_total = self.vol_total();
        let synthetic = std::env::var("HLTERMINAL_WALL_BADGES").as_deref() == Ok("1")
            && std::env::var("HLTERMINAL_SHOT_OFFLINE").as_deref() == Ok("1");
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
        // Hover is preview only (2.10.37, Yip: "mouse
        // hover Wall pure preview, click selects, double
        // click enters Single"): hovering a cell lifts its
        // surface and shows the crosshair pill (pill sync
        // unchanged), but never touches focus_idx,
        // wall_cursor, the pinned coin or the header coin.
        // Selection happens only on single click (below)
        // or keyboard arrows/Enter (frame.rs).
        // Selection frame follows input (2.10.24, Yip:
        // mouse/keyboard no input -> no selection frame).
        // Mouse movement / press / wheel over the Wall and
        // any key press (recorded in frame.rs) show it;
        // 2.2s still then a 0.3s fade and it is gone, so a
        // resting mouse leaves a clean Wall. The frame
        // stays on the selected cell -- mouse movement
        // shows it there, it never follows the hovered
        // cell (2.10.37). Preview hook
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
        // Violent-move shake (2.10.51, wall也震動): same
        // trigger as Grid Ripple -- 1m move at 1.5x the
        // 0.30% anomaly line (>= 0.45%) shakes, general
        // anomaly keeps the glow frame only. At most the
        // strongest 4 cells on the page shake.
        let shake_amps = {
            let strengths: Vec<f64> = (0..mode.cells())
                .map(|slot| {
                    let i = range.start + slot;
                    let mv = if std::env::var("HLTERMINAL_ANOMALY").as_deref() == Ok("1")
                        && (slot == 1 || slot == 2) {
                        if slot == 1 { 0.62 } else { -0.55 }
                    } else {
                        self.markets
                            .get(i)
                            .and_then(|m| self.ticker_signals.get(&m.coin))
                            .map(|s| s.1)
                            .unwrap_or(0.0)
                    };
                    shake_strength(&[(1, mv as f64)])
                })
                .collect();
            shake_amplitudes(&strengths)
        };
        // Light ripples (2.10.53): Wall 1m violent cells
        // pulse their own frame/fill once each -- the light tier
        // under the Grid Ripple alarm tier. Same 1m trunk
        // as the shake/glow (zero extra fetch), per-coin
        // 60s cooldown, at most WALL_LIGHT_MAX_SOURCES
        // rippling at once, strongest first. Shake
        // amplitude is untouched: ripple never adds shake.
        // Preview pin: the anomaly shot hook keeps the
        // pulse alive (age pinned mid-pulse at draw time).
        let anomaly_pin =
            std::env::var("HLTERMINAL_ANOMALY").as_deref() == Ok("1");
        self.wall_light_ripples.retain(|a| {
            anomaly_pin
                || a.fired_at.elapsed()
                    < Duration::from_millis(WALL_LIGHT_RIPPLE_MS as u64)
        });
        {
            let mut cands: Vec<(String, bool, f64)> = Vec::new();
            for slot in 0..mode.cells() {
                let i = range.start + slot;
                let Some(m) = self.markets.get(i) else { continue };
                let mv = if std::env::var("HLTERMINAL_ANOMALY").as_deref()
                    == Ok("1")
                    && (slot == 1 || slot == 2)
                {
                    Some(if slot == 1 { 0.62 } else { -0.55 })
                } else {
                    self.ticker_signals.get(&m.coin).map(|s| s.1)
                };
                if let Some((up, strength)) = wall_light_ripple(mv) {
                    cands.push((m.coin.clone(), up, strength));
                }
            }
            cands.sort_by(|a, b| {
                b.2.partial_cmp(&a.2)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(a.0.cmp(&b.0))
            });
            let now = now_ms();
            for (coin, up, strength) in cands {
                if self.wall_light_ripples.len() >= WALL_LIGHT_MAX_SOURCES {
                    break;
                }
                if self.wall_light_ripples.iter().any(|a| a.coin == coin) {
                    continue;
                }
                if !self.wall_light_gate.admit(&coin, up, now) {
                    continue;
                }
                self.wall_light_ripples.push(ActiveWallLight {
                    coin,
                    up,
                    strength,
                    fired_at: Instant::now(),
                });
            }
        }
        let mut clicked: Option<usize> = None;
        let mut copy_coin: Option<String> = None;
        let mut pill_hover: Option<i64> = None;
        // Rank bubbles (2.10.40) draw after the whole grid
        // + selection cursor so they float over the frame.
        let mut corner_bubbles: Vec<(Rect, Option<i32>, String, f32)> = Vec::new();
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
                // Bubble delta + gate (2.10.40, window
                // fixed 2.10.43): full-market rank delta vs
                // the long-window baseline (rank_deltas,
                // ~24h; label = true age while history
                // builds), every rank -- the old ~1m
                // ticker_signals delta under a "24h" label
                // only ever read flat. No baseline yet
                // reads "24h —"; selected = cursor cell
                // while its frame is visible; triggered =
                // inside the 15-minute window AND delta
                // non-flat. Synthetic
                // hook pins states by slot (labelled):
                // slots 0-1 triggered, 2-5 selected
                // (muted/--/—/-2), 6 expired+clean, rest
                // clean. Hover stays pure preview either
                // way -- the bubble never selects.
                let combined = self.combined_rank(&m.coin);
                let display_rank = combined.unwrap_or(if self.wall_watch { 0 } else { i + 1 });
                let (badge_delta, badge_selected, badge_triggered) = if synthetic {
                    match slot {
                        0 => (Some(5), false, true),
                        1 => (Some(-4), false, true),
                        2 => (Some(2), true, false),
                        3 => (Some(0), true, false),
                        4 => (None, true, false),
                        5 => (Some(-2), true, false),
                        _ => (Some(3), false, false),
                    }
                } else {
                    let delta = self.rank_deltas.get(&m.coin).copied();
                    (
                        delta,
                        wall_badge_selected(i == self.wall_cursor, cursor_alpha),
                        wall_badge_triggered(
                            rank_trigger_active(
                                self.rank_triggers.get(&m.coin).copied(),
                                now_ms(),
                            ),
                            delta,
                        ),
                    )
                };
                // Skeleton status (2.10.50): say why the
                // cell is empty -- 429 cooldown, fetch in
                // flight, or queued for weight -- in
                // faint small text, no fake data.
                let load_label: Option<String> = if slice.len() >= 2 {
                    None
                } else if let Some(until) = self.rate_cooldown_until
                    .filter(|u| Instant::now() < *u)
                {
                    let secs = until.duration_since(Instant::now()).as_secs() + 1;
                    Some(if self.settings.lang == Lang::Zh {
                        format!("限流等候 {secs}s")
                    } else {
                        format!("rate limited {secs}s")
                    })
                } else if self.candle_in_flight_set.iter().any(|k| {
                    k.starts_with(&format!("{}|{}|", m.coin, self.tf))
                }) {
                    Some(if self.settings.lang == Lang::Zh {
                        "攞緊數據".to_string()
                    } else {
                        "fetching".to_string()
                    })
                } else {
                    Some(if self.settings.lang == Lang::Zh {
                        "排隊中".to_string()
                    } else {
                        "queued".to_string()
                    })
                };
                let (cell_action, cell_hover_ts, show_bubble) = wall::draw_cell(
                    ui,
                    rect,
                    slot,
                    display_rank,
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
                    // Preview hook: HLTERMINAL_ANOMALY=1 forces
                    // the 1m anomaly frame on cells 2/3 for shots.
                    if std::env::var("HLTERMINAL_ANOMALY").as_deref() == Ok("1")
                        && (slot == 1 || slot == 2) {
                        if slot == 1 { 0.62 } else { -0.55 }
                    } else {
                        self.ticker_signals.get(&m.coin).map(|s| s.1).unwrap_or(0.0)
                    },
                    vol_total,
                    badge_delta,
                    badge_selected,
                    badge_triggered,
                    load_label.as_deref(),
                    shake_amps.get(slot).copied().unwrap_or(0.0),
                    self.wall_light_ripples
                        .iter()
                        .find(|a| a.coin == m.coin)
                        .map(|a| {
                            // Preview pin: the anomaly shot
                            // hook holds the ring mid-burst
                            // so it can be photographed.
                            let age = if std::env::var("HLTERMINAL_ANOMALY")
                                .as_deref()
                                == Ok("1")
                            {
                                0.35
                            } else {
                                a.fired_at.elapsed().as_secs_f32()
                            };
                            (a.up, age, a.strength)
                        }),
                );
                if show_bubble {
                    // Bubble spring age (2.10.50): time
                    // since this coin's rank trigger;
                    // synthetic slots sit mid-pop so the
                    // preview frame shows the effect.
                    let age = if synthetic {
                        0.12
                    } else {
                        self.rank_triggers
                            .get(&m.coin)
                            .map(|t| (now_ms() - *t).max(0) as f32 / 1000.0)
                            .unwrap_or(9.9)
                    };
                    corner_bubbles.push((
                        rect,
                        badge_delta,
                        self.rank_baseline_label.clone(),
                        age,
                    ));
                }
                if cell_hover_ts.is_some() {
                    pill_hover = cell_hover_ts;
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
                    wall::CellAction::CopyCoin => copy_coin = Some(m.coin.clone()),
                    wall::CellAction::ToggleWatch => {
                        let coin = m.coin.clone();
                        self.toggle_watch(&coin);
                    }
                    wall::CellAction::OpenHl => open_hl_page(&m.coin),
                    wall::CellAction::None => {}
                }
            } else if pool > 0 {
                // Ragged tail page (2.10.40): slots past the
                // pool end stay clean background -- no fake
                // filler cells.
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
                // No loading text (2.10.49, user:
                // 「不想看見」載入緊…): shimmer skeleton
                // bars above plus a faint empty-chart
                // grid below; real cells replace this
                // the moment meta/cache lands.
                let grid = egui::Color32::from_rgba_unmultiplied(
                    pal.muted.r(), pal.muted.g(), pal.muted.b(), 36,
                );
                let chart_top = inner.top() + 64.0;
                let chart_bottom = inner.bottom() - 14.0;
                if chart_bottom > chart_top + 12.0 {
                    for frac in [0.25f32, 0.5, 0.75] {
                        let y = chart_top + (chart_bottom - chart_top) * frac;
                        painter.line_segment(
                            [
                                Pos2::new(inner.left(), y),
                                Pos2::new(inner.right(), y),
                            ],
                            egui::Stroke::new(1.0_f32, grid),
                        );
                    }
                }
            }
        }
        // Note strip (2.8.1) + Wall pager (2.10.40): the
        // legend ellipsises on the left; the right carries
        // one-button-one-function prev/next page buttons
        // (radius 8, hover frame exactly on the button,
        // disabled muted at the ends -- paging clamps, no
        // wrap) around the page + true rank-range label.
        // Keyboard PgUp/PgDn does the same (frame.rs); the
        // wheel keeps adjusting points, never pages.
        let zh = self.settings.lang == Lang::Zh;
        let rank_of = |i: usize| -> usize {
            self.markets.get(i)
                .and_then(|m| self.combined_rank(&m.coin))
                .unwrap_or(if self.wall_watch { 0 } else { i + 1 })
        };
        let range_label = if range.is_empty() {
            "\u{2014}".to_string()
        } else {
            wall_page_range_label(rank_of(range.start), rank_of(range.end - 1))
        };
        let page_label = if zh {
            format!("第{}/{}頁 · {}", self.grid_page + 1, pages, range_label)
        } else {
            format!("Page {}/{} · {}", self.grid_page + 1, pages, range_label)
        };
        let prev_label = if zh { "\u{2039} 上一頁" } else { "\u{2039} Prev" };
        let next_label = if zh { "下一頁 \u{203a}" } else { "Next \u{203a}" };
        let note_font = egui::FontId::proportional(11.0);
        let measure = |ui: &egui::Ui, t: &str| {
            ui.fonts(|f| {
                f.layout_no_wrap(t.to_string(), note_font.clone(), pal.muted)
                    .size()
                    .x
            })
        };
        let btn_pad = 16.0;
        let prev_w = measure(ui, prev_label) + btn_pad;
        let next_w = measure(ui, next_label) + btn_pad;
        let label_w = measure(ui, &page_label);
        let pager_w = prev_w + 8.0 + label_w + 8.0 + next_w;
        let note_w = (avail.x - pager_w - 16.0).max(60.0);
        let note_rect = Rect::from_min_size(
            Pos2::new(origin.x, origin.y + avail.y - note_h),
            Vec2::new(note_w, 20.0),
        );
        let mut note_text = texts.rank_note.to_string();
        if measure(ui, &note_text) > note_w {
            while !note_text.is_empty()
                && measure(ui, &format!("{note_text}\u{2026}")) > note_w
            {
                note_text.pop();
            }
            note_text.push('\u{2026}');
        }
        ui.painter_at(note_rect).text(
            Pos2::new(origin.x, origin.y + avail.y - note_h + 10.0),
            egui::Align2::LEFT_CENTER,
            &note_text,
            note_font.clone(),
            pal.muted,
        );
        // Pager buttons, right-aligned in the strip.
        let strip_y = origin.y + avail.y - note_h;
        let mut px = origin.x + avail.x - pager_w;
        let mut page_dir: i32 = 0;
        for (label, w, dir, enabled) in [
            (prev_label, prev_w, -1i32, self.grid_page > 0),
            (next_label, next_w, 1i32, self.grid_page + 1 < pages),
        ] {
            if dir > 0 {
                // Page label between the two buttons.
                ui.painter().text(
                    Pos2::new(px + label_w / 2.0, strip_y + 10.0),
                    egui::Align2::CENTER_CENTER,
                    &page_label,
                    note_font.clone(),
                    pal.text,
                );
                px += label_w + 8.0;
            }
            let rect = Rect::from_min_size(Pos2::new(px, strip_y), Vec2::new(w, 20.0));
            let resp = ui.allocate_rect(rect, egui::Sense::click());
            let hovered = enabled && resp.hovered();
            let painter = ui.painter_at(rect);
            painter.rect(
                rect,
                8.0,
                if hovered { pal.raised_bg } else { pal.cell_bg },
                egui::Stroke::new(
                    1.0_f32,
                    if hovered { pal.accent } else { pal.border },
                ),
                egui::StrokeKind::Inside,
            );
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                label,
                note_font.clone(),
                if enabled { pal.text } else { pal.faint },
            );
            if enabled && resp.clicked() {
                page_dir = dir;
            }
            px += w + 8.0;
        }
        if page_dir != 0 {
            let next = wall_page_step(self.grid_page, pool, page_dir);
            self.wall_set_page(next);
        }
        // Auto-scroll countdown bar only while it runs
        // (2.9.23): stopped = no bar at all.
        if self.settings.wall_auto_scroll_on(mode) && !self.wall_paused && pages > 1 {
            let frac = (self.page_started.elapsed().as_secs_f32() / 10.0)
                .clamp(0.0, 1.0);
            let bar = Rect::from_min_size(
                Pos2::new(origin.x, origin.y + avail.y - 4.0),
                Vec2::new(avail.x * frac, 3.0),
            );
            ui.painter().rect_filled(bar, 1.5, pal.accent);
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
        // Floating rank bubbles last (2.10.40): over the
        // cell frames, anomaly glow and selection cursor.
        for (rect, delta, label, age) in &corner_bubbles {
            if *age < 0.6 {
                ui.ctx().request_repaint();
            }
            wall::draw_rank_bubble(ui, *rect, *delta, label, *age, pal);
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

