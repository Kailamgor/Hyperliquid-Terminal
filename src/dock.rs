//! Dock (mini) UI and carousel pool.
//! Split from main.rs in 2.10.0; behaviour unchanged.

use crate::*;

impl App {
    pub(crate) fn ui_mini(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, texts: &i18n::T) {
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
        if self.dock_carousel_on
            && self.mini_cycle_at.elapsed() >= Duration::from_secs(10)
        {
            // Grid pages turn together (2.10.9): 8-grid
            // advances 8, 4-grid advances 4, 1-grid 1.
            self.mini_cycle_coin(self.dock_grid.max(1) as i32, true);
            self.mini_cycle_at = Instant::now();
        }
        let (raw_x, raw_y) = ui.ctx().input(|i| (i.smooth_scroll_delta.x, i.smooth_scroll_delta.y)); // smooth wheel (2.10.23)
        // 2.9.39: Market / TF / Points buttons live at the
        // Dock top-right and only show on hover over that
        // corner; hidden otherwise so the Dock stays clean.
        // Hovering them: wheel drives the hovered button
        // (handled below), not the coin carousel.
        // HLTERMINAL_DOCK_HOVER=1 forces them visible for
        // preview screenshots.
        // Five top-right buttons (2.10.7): Market/TF/Points
        // + Grid 1/4/8 + carousel start/stop.
        let ctrl_w = 70.0 + 5.0 + 52.0 + 5.0 + 52.0 + 5.0 + 46.0 + 5.0 + 58.0;
        let hover_zone = {
            let full = ui.max_rect();
            Rect::from_min_size(
                egui::Pos2::new(full.right() - ctrl_w, full.top()),
                // 33 = button hit height (2.10.64): wheel
                // suppression + window-drag exclusion must
                // cover the enlarged hit rects exactly.
                Vec2::new(ctrl_w, 33.0),
            )
        };
        // Always visible (2.10.1): Market/TF/Points stay on
        // the Dock top-right, no hover-to-reveal. Wheel over
        // the buttons still drives them, not the coin.
        let show_controls = true;
        let over_controls = ui.ctx().input(|i| i.pointer.hover_pos())
            .map(|pos| hover_zone.contains(pos))
            .unwrap_or(false);
        let delta = if over_controls {
            0.0
        } else if raw_y != 0.0 {
            raw_y
        } else {
            raw_x
        };
        if delta != 0.0 {
            // 2.10.28: one notch = one coin (120pt
            // threshold), capped 3/frame, excess dropped,
            // ends stop -- see model::dock_wheel_coin_steps.
            let (steps, rem) =
                dock_wheel_coin_steps(self.mini_wheel_accum, delta);
            self.mini_wheel_accum = rem;
            if steps != 0 {
                self.mini_cycle_coin(steps, false);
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
        // Ticker cells follow the grid (2.10.9): 4-grid
        // shows the page's 4 coins, 8-grid its 8; 1-grid
        // keeps the five-slot -1/showing/+1..+3 strip.
        let window: Vec<usize> = if self.dock_grid >= 4 && !pool_rows.is_empty() {
            (0..self.dock_grid.min(pool_rows.len()))
                .map(|i| (cur_idx + i) % pool_rows.len()).collect()
        } else {
            dock_window_indices(cur_idx, pool_rows.len())
        };
        // Geometry: main area over a 34px bottom row. Toggle
        // is short (148px, 2.9.31) — hint and clock share the
        // rest of the row instead of one full-width toggle.
        let full = ui.max_rect();
        // Mode cell width == first ticker cell width
        // (2.10.2): five cells, 6px gaps, full content
        // width -- one formula for both rows.
        let ticker_cols = if self.dock_grid >= 4 { 4.0 } else { 5.0 };
        let cell_w = (full.width() - 6.0 * (ticker_cols - 1.0)) / ticker_cols;
        let toggle_rect = Rect::from_min_size(
            egui::Pos2::new(full.left(), full.bottom() - 34.0),
            Vec2::new(cell_w, 34.0),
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
        // Two gaps around the ticker cut ~75% (2.10.2):
        // was ~10.4px each (42px band, 30px strip centred),
        // now 2.6px each; the freed height goes to the
        // chart, pulled down to fill. Reverse-derived:
        // chart_h = content - info - 6 - gap - strip
        // - gap - bottom row.
        let ticker_gap = 2.6;
        // 8-grid adds a second ticker row above the
        // original strip (2.10.9); chart height shrinks
        // smoothly (340ms baseline) to make room, bottom
        // row of cells stays in its original place.
        let extra_target = if self.dock_grid >= 8 { 36.0 } else { 0.0 };
        let extra = ui.ctx().animate_value_with_time(
            ui.id().with("dock_ticker_extra"), extra_target, 0.34);
        if (extra - extra_target).abs() > 0.1 {
            ui.ctx().request_repaint();
        }
        let strip_h = 30.0 + extra;
        let chart_h = (full.height() - info_h - 6.0 - ticker_gap - strip_h - ticker_gap - 34.0)
            .max(120.0);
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
                // Hit area (2.10.64): visual stays 21 tall,
                // hit grows -3y to the window edge / +9y
                // to the chart top and +-2x (half the 5pt
                // gap) = 33 tall; hover_zone above grew to
                // match so wheel/drag agree with clicks.
                let hit = anim::hit_rect(
                    rect,
                    Vec2::new(rect.width() + 4.0, 44.0),
                    (2.0, 3.0, 2.0, 9.0),
                );
                let resp = ui.interact(hit, ui.id().with(id), egui::Sense::click());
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
                    .hover_text(tip.to_string())
            };
            // Centred on the one-line info bar (2.9.41).
            let y = right.top() + 3.0;
            let car_rect = Rect::from_min_size(
                egui::Pos2::new(right.right() - 58.0, y),
                Vec2::new(58.0, 21.0),
            );
            let grid_rect = Rect::from_min_size(
                egui::Pos2::new(car_rect.left() - 5.0 - 46.0, y),
                Vec2::new(46.0, 21.0),
            );
            let pt_rect = Rect::from_min_size(
                egui::Pos2::new(grid_rect.left() - 5.0 - 52.0, y),
                Vec2::new(52.0, 21.0),
            );
            let tf_rect = Rect::from_min_size(
                egui::Pos2::new(pt_rect.left() - 5.0 - 52.0, y),
                Vec2::new(52.0, 21.0),
            );
            let mkt_rect = Rect::from_min_size(
                egui::Pos2::new(tf_rect.left() - 5.0 - 70.0, y),
                Vec2::new(70.0, 21.0),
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
            let grid_resp = btn(
                ui,
                grid_rect,
                "dock_grid",
                format!("{} \u{25bc}", self.dock_grid),
                if zh { "格數 1/4/8 · 撳／滾輪" } else { "Grid 1/4/8 · click / wheel" },
            );
            let car_resp = btn(
                ui,
                car_rect,
                "dock_carousel",
                if self.dock_carousel_on {
                    if zh { "停止".into() } else { "Stop".into() }
                } else if zh { "輪播".into() } else { "Play".into() },
                if zh { "輪播開始／停止 · 撳" } else { "Carousel start / stop · click" },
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
            // Grid 1/4/8 (2.10.7): click cycles, wheel clamps.
            let grids = [1usize, 4, 8];
            let gi = grids.iter().position(|g| *g == self.dock_grid).unwrap_or(0);
            let mut next_gi: Option<usize> = None;
            if grid_resp.clicked() {
                next_gi = Some((gi + 1) % 3);
            } else if grid_resp.hovered() && raw_y != 0.0 {
                next_gi = Some((gi as i32 + if raw_y > 0.0 { -1 } else { 1 }).clamp(0, 2) as usize);
            }
            if let Some(ni) = next_gi {
                if grids[ni] != self.dock_grid {
                    self.dock_grid = grids[ni];
                    self.db.set_setting("dock_grid", &self.dock_grid.to_string());
                }
            }
            // Carousel start/stop (2.10.7).
            if car_resp.clicked() {
                self.dock_carousel_on = !self.dock_carousel_on;
                self.db.set_setting("dock_carousel",
                    if self.dock_carousel_on { "1" } else { "0" });
                self.mini_cycle_at = Instant::now();
            }
        }
        let mut pill_hover: Option<i64> = None;
        if let Some(item) = &item {
            let m = &item.market;
            let ch = m.change_24h_pct();
            let price = fmt_price(m.price);
            let price_x = right.left() + title_w + 14.0;
            let price_w = ui.fonts(|f| {
                f.layout_no_wrap(price.clone(), egui::FontId::proportional(18.0), pal.text)
                    .size().x
            });
            // Price flash (2.10.5): on change the price
            // flashes up/down colour and fades back over
            // 600ms; the number itself is always exact.
            if self.fx_price_coin != coin {
                self.fx_price_coin = coin.clone();
                self.fx_price_val = m.price;
                self.fx_price_flash_at = None;
            } else if (m.price - self.fx_price_val).abs() > f64::EPSILON {
                self.fx_price_flash_up = m.price > self.fx_price_val;
                self.fx_price_val = m.price;
                self.fx_price_flash_at = Some(Instant::now());
            }
            let price_col = match self.fx_price_flash_at {
                Some(at) if at.elapsed().as_secs_f32() < 0.6 => {
                    ui.ctx().request_repaint();
                    let f = at.elapsed().as_secs_f32() / 0.6;
                    anim::blend(
                        if self.fx_price_flash_up { pal.up } else { pal.down },
                        pal.text, f)
                }
                _ => pal.text,
            };
            painter.text(
                egui::Pos2::new(price_x, info_y),
                egui::Align2::LEFT_CENTER, price,
                egui::FontId::proportional(18.0), price_col);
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
            if self.dock_grid <= 1 || pool_rows.is_empty() {
                painter.rect_filled(chart_rect, 8.0, pal.inset_bg);
                painter.rect_stroke(chart_rect, 8.0,
                    egui::Stroke::new(1.0_f32, pal.border),
                    egui::StrokeKind::Inside);
                if let Some(cs) = self.candles.get(&coin).filter(|c| c.len() >= 2) {
                    let slice: &[Candle] = if cs.len() > self.settings.points {
                        &cs[cs.len() - self.settings.points..]
                    } else { cs };
                    let inner = chart_rect.shrink(4.0);
                    chart::draw_mini(ui, inner, slice, true, pal, self.settings.volume_color);
                    // Dock pill (2.10.8): same crosshair +
                    // time/price pill as Wall, synchronised
                    // to / from every other chart.
                    let direct = ui.ctx().input(|i| i.pointer.hover_pos())
                        .filter(|pos| inner.contains(*pos))
                        .or_else(|| {
                            (std::env::var("HLTERMINAL_CROSSHAIR").as_deref() == Ok("1"))
                                .then(|| egui::Pos2::new(
                                    inner.left() + inner.width() * 0.62,
                                    inner.top() + inner.height() * 0.42))
                        });
                    pill_hover = chart::draw_crosshair_pill(
                        ui, inner, slice, true, pal, &self.tf.clone(),
                        self.settings.clock_tz_min, direct,
                        self.pill_sync_ts, 11.5, false);
                }
            } else {
                // Dock grid 4 / 8 (2.10.7): mini charts from
                // the showing coin onwards (wrap in pool);
                // click a cell to make it the showing coin.
                let n = self.dock_grid.min(pool_rows.len());
                let cols = if n <= 4 { 2 } else { 4 };
                let rows = (n + cols - 1) / cols;
                let gap = 6.0;
                let cw = (chart_rect.width() - gap * (cols - 1) as f32) / cols as f32;
                let chh = (chart_rect.height() - gap * (rows - 1) as f32) / rows as f32;
                let mut grid_click: Option<String> = None;
                for i in 0..n {
                    let (rank, gcoin, pct) = &pool_rows[(cur_idx + i) % pool_rows.len()];
                    let cell = Rect::from_min_size(
                        egui::Pos2::new(
                            chart_rect.left() + (i % cols) as f32 * (cw + gap),
                            chart_rect.top() + (i / cols) as f32 * (chh + gap)),
                        Vec2::new(cw, chh));
                    let resp = ui.interact(cell, ui.id().with(("dock_grid_cell", i)),
                        egui::Sense::click());
                    if resp.clicked() && *gcoin != coin {
                        grid_click = Some(gcoin.clone());
                    }
                    let cp = ui.painter_at(cell);
                    cp.rect_filled(cell, 8.0, pal.inset_bg);
                    cp.rect_stroke(cell, 8.0,
                        egui::Stroke::new(1.0_f32,
                            if *gcoin == coin { pal.accent } else { pal.border }),
                        egui::StrokeKind::Inside);
                    if self.candles.get(gcoin).map(|c| c.len()).unwrap_or(0)
                        < self.settings.points
                    {
                        let cs = self.db.load_candles(gcoin, &self.tf.clone(), self.settings.points);
                        if cs.len() > self.candles.get(gcoin).map(|c| c.len()).unwrap_or(0) {
                            self.candles.insert(gcoin.clone(), cs);
                        }
                        self.queue_candles(gcoin, self.settings.points, false);
                    }
                    if let Some(cs) = self.candles.get(gcoin).filter(|c| c.len() >= 2) {
                        let slice: &[Candle] = if cs.len() > self.settings.points {
                            &cs[cs.len() - self.settings.points..]
                        } else { cs };
                        let inner = Rect::from_min_max(
                            egui::Pos2::new(cell.left() + 4.0, cell.top() + 18.0),
                            egui::Pos2::new(cell.right() - 4.0, cell.bottom() - 4.0));
                        chart::draw_mini(ui, inner, slice, true, pal, self.settings.volume_color);
                        // Pill in every Dock grid cell
                        // (2.10.8): hover one cell, all cells
                        // show the same-time pill.
                        let direct = resp.hover_pos()
                            .filter(|pos| inner.contains(*pos))
                            .or_else(|| {
                                (i == 0
                                    && std::env::var("HLTERMINAL_CROSSHAIR").as_deref() == Ok("1"))
                                    .then(|| egui::Pos2::new(
                                        inner.left() + inner.width() * 0.62,
                                        inner.top() + inner.height() * 0.42))
                            });
                        if let Some(ts) = chart::draw_crosshair_pill(
                            ui, inner, slice, true, pal, &self.tf.clone(),
                            self.settings.clock_tz_min, direct,
                            self.pill_sync_ts, 10.5, false)
                        {
                            pill_hover = Some(ts);
                        }
                    }
                    cp.text(egui::Pos2::new(cell.left() + 8.0, cell.top() + 9.0),
                        egui::Align2::LEFT_CENTER,
                        format!("#{} {}", rank, gcoin),
                        egui::FontId::proportional(11.5), pal.text);
                    cp.text(egui::Pos2::new(cell.right() - 8.0, cell.top() + 9.0),
                        egui::Align2::RIGHT_CENTER,
                        fmt_pct(*pct),
                        egui::FontId::proportional(11.5),
                        if *pct >= 0.0 { pal.up } else { pal.down });
                }
                if let Some(c) = grid_click {
                    self.pinned_focus_coin = Some(c);
                    self.apply_pinned_focus();
                    self.mini_cycle_at = Instant::now();
                }
            }
        } else {
            painter.text(
                egui::Pos2::new(right.left() + title_w + 14.0, info_y),
                egui::Align2::LEFT_CENTER, texts.loading,
                egui::FontId::proportional(12.5), pal.muted);
        }
        // Pill sync (2.10.8): hovered Dock chart drives
        // every other chart; leaving the chart clears it.
        if pill_hover != self.pill_sync_ts {
            self.pill_sync_ts = pill_hover;
            ui.ctx().request_repaint();
        }
        // ---- Ticker strip under the chart (2.9.43) ----
        // Five cells flat in one horizontal row, single
        // line each: -1, showing, +1, +2, +3 left to
        // right; showing always slot two. 2.9.36:
        // progress is the original left-to-right glow.
        // 2.10.2: gaps above/below the strip cut ~75%
        // (2.6px each), chart pulled down into the freed
        // height; strip bottom + gap = bottom row top.
        let strip_top = chart_y + chart_h + ticker_gap;
        let strip = Rect::from_min_size(
            egui::Pos2::new(full.left(), strip_top),
            Vec2::new(full.width(), strip_h),
        );
        let frac = if self.dock_carousel_on {
            (self.mini_cycle_at.elapsed().as_secs_f32() / 10.0).clamp(0.0, 1.0)
        } else { 0.0 };
        let mut clicked_coin: Option<String> = None;
        if !window.is_empty() {
            // Flat horizontal cells (2.9.43): 30px tall,
            // 6px gaps, five cells spanning the full
            // content width, edges aligned with the chart
            // frame; single-line label auto-fits below so
            // long names never truncate.
            let gap = 6.0;
            // Same cell_w as the mode cell (2.10.2); with a
            // short pool the cells keep that width instead
            // of stretching.
            let cell_w = cell_w;
            let cell_h = 30.0;
            let cols = ticker_cols as usize;
            for (slot, &idx) in window.iter().enumerate() {
                let (rank, row_coin, pct) = &pool_rows[idx];
                let is_cur = *row_coin == coin;
                // Rows stack upward from the original
                // strip place: last row anchored at strip
                // bottom, added row sits above it.
                let row = slot / cols;
                let rows_total = (window.len() + cols - 1) / cols;
                let rect = Rect::from_min_size(
                    egui::Pos2::new(
                        strip.left() + (slot % cols) as f32 * (cell_w + gap),
                        strip.bottom() - (rows_total - row) as f32 * (cell_h + gap) + gap),
                    Vec2::new(cell_w, cell_h),
                );
                let resp = ui.interact(rect, ui.id().with(("dock_row", slot)), egui::Sense::click());
                if resp.clicked() && !is_cur {
                    clicked_coin = Some(row_coin.clone());
                }
                let painter = ui.painter_at(rect);
                if is_cur {
                    // Showing progress (2.10.0): dark slate
                    // surface + dark overlay sweeping
                    // left-to-right over the 10s cycle --
                    // width is time truth here; hold
                    // buttons dropped the fill in 2.10.62.
                    anim::showing_surface(&painter, rect, frac, pal);
                    // Border beam (2.10.5): accent head
                    // travels the showing frame.
                    anim::border_beam(&painter, rect,
                        ui.input(|i| i.time), pal);
                    ui.ctx().request_repaint();
                } else {
                    painter.rect_filled(rect, 8.0, pal.cell_bg);
                    painter.rect_stroke(rect, 8.0,
                        egui::Stroke::new(1.0_f32, pal.border),
                        egui::StrokeKind::Inside);
                }
                // Single-line flat ticker cell (2.9.43):
                // "#N coin 24h%" on one line, centred as a
                // group, coin label auto-fit so long names
                // (e.g. #3 xyz:XYZ100) never truncate; the
                // % keeps its semantic colour.
                let label = format!("#{} {}", rank, row_coin);
                let pct_text = format!("24h{}", fmt_pct(*pct)); // labelled figure (2.10.23), compact for the cell
                let pct_pt = 10.0;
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
                    if lw <= avail_w || font_pt <= 8.5 {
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
        let toggle = Rect::from_min_size(rect.min, Vec2::new(cell_w, 34.0));
        let resp = ui.interact(toggle, ui.id().with("dock_toggle"), egui::Sense::click());
        let painter = ui.painter_at(rect);
        let (hold_frac, hold_release) = self.hold_toggle_visual();
        if hold_release.is_some() {
            ui.ctx().request_repaint();
        }
        draw_mode_toggle(
            &painter,
            toggle,
            "Hold to Dashboard",
            true,
            hold_frac,
            hold_release,
            ui.ctx().pixels_per_point(),
            pal,
        );
        // Hold hint: pure text destination,
        // centred between toggle and clock.
        let clock_w = if self.settings.show_clock { 76.0 } else { 0.0 };
        let hint_rect = Rect::from_min_max(
            egui::Pos2::new(toggle.right() + 8.0, rect.top()),
            egui::Pos2::new(rect.right() - clock_w, rect.bottom()),
        );
        if hint_rect.width() > 120.0 {
            // Keycap chip + destination (2.10.12 unified).
            let (pre, key) = if self.settings.lang == Lang::Zh {
                ("長按", "空格")
            } else {
                ("Hold", "Space")
            };
            let tail = "\u{2192} Dashboard";
            let font = egui::FontId::proportional(11.5);
            let w_pre = painter.layout_no_wrap(pre.into(), font.clone(), pal.muted).size().x;
            let w_key = theme::keycap_width(&painter, key);
            let w_tail = painter.layout_no_wrap(tail.into(), font.clone(), pal.muted).size().x;
            let total = w_pre + 6.0 + w_key + 6.0 + w_tail;
            let mut x = rect.center().x - total / 2.0;
            painter.text(egui::Pos2::new(x, rect.center().y),
                egui::Align2::LEFT_CENTER, pre, font.clone(), pal.muted);
            x += w_pre + 6.0;
            theme::draw_keycap(&painter, Rect::from_min_size(
                egui::Pos2::new(x, rect.center().y - 9.0), Vec2::new(w_key, 18.0)), pal, key);
            x += w_key + 6.0;
            painter.text(egui::Pos2::new(x, rect.center().y),
                egui::Align2::LEFT_CENTER, tail, font, pal.muted);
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
            .hover_text(if self.settings.lang == Lang::Zh { "長按空格去 Dashboard" } else { "Hold Space to Dashboard" });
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
                    self.hold_toggle_release = Some((Instant::now(), 1.0));
                    let ctx = ui.ctx().clone();
                    self.toggle_mini(&ctx);
                }
            }
        } else if self.hold_toggle_source == 2 {
            if self.hold_toggle_at.is_some() && !self.hold_toggle_fired {
                self.hold_toggle_release =
                    Some((Instant::now(), self.hold_toggle_progress()));
            }
            self.hold_toggle_at = None;
            self.hold_toggle_source = 0;
            self.hold_toggle_fired = false;
        }
    }

    /// Dock pool rows (2.9.34): Top 48 of the chosen Dock
    /// market (HL combined / Crypto dex / xyz dex) by 24h
    /// volume, rank inside that market. Falls back to the
    /// current ranking before the first full payload.
    pub(crate) fn dock_pool_rows(&self) -> Vec<(usize, String, f64)> {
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
    pub(crate) fn mini_pool(&self) -> Vec<String> {
        self.dock_pool_rows().into_iter().map(|r| r.1).collect()
    }

    pub(crate) fn mini_cycle_coin(&mut self, dir: i32, wrap: bool) {
        let pool = self.mini_pool();
        let cur = self
            .pinned_focus_coin
            .clone()
            .or_else(|| self.markets.get(self.focus_idx).map(|m| m.coin.clone()))
            .unwrap_or_default();
        let idx = pool.iter().position(|c| *c == cur).or_else(|| {
            // 2.10.28: coin outside the Top-48 pool (rank
            // below 48, or another market scope): step
            // from its full-ranking position clamped into
            // the pool, so one notch moves one coin --
            // never teleports to the pool end.
            if wrap || pool.is_empty() {
                return None;
            }
            let full: Vec<String> = self
                .all_markets
                .iter()
                .filter(|t| {
                    self.dock_scope == Scope::Hl || t.source == self.dock_scope
                })
                .map(|t| t.market.coin.clone())
                .collect();
            full.iter()
                .position(|c| *c == cur)
                .map(|pos| {
                    (pos as i32).clamp(0, pool.len() as i32 - 1) as usize
                })
        });
        let Some(ni) = mini_next_idx(idx, pool.len(), dir, wrap) else { return };
        self.pinned_focus_coin = Some(pool[ni].clone());
        self.apply_pinned_focus();
    }

    // RPG focus cursor (2.9): breathing accent outline + zone
    // label chip around the focused zone; sidebar item / wall
    // cell cursors get their own outline. Outline = focus,
    // filled background = active page — never confused.
}

