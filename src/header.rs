//! Universal header, header menus, hover-wheel zones.
//! Split from main.rs in 2.10.0; behaviour unchanged.

use crate::*;

impl App {
    /// Side (tilt) wheel over a header zone: hover highlights the
    /// zone, horizontal scroll (Shift+wheel fallback) returns
    /// notch steps (+ = tilt right / next). Only the hovered zone
    /// reacts; vertical wheel behaviour is untouched.
    pub(crate) fn zone_side_wheel(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
        zone: u8,
        pal: &theme::Palette,
    ) -> i32 {
        // Remember the zone rect for the RPG focus frame:
        // 1 Market, 2 TF, 3/4 Points/Grid (union of both).
        // Zone 6 (auto-scroll P button, 2.9.18) is wheel-only and
        // must not overwrite the points/grid focus rect.
        if zone != 6 {
            let zi = match zone {
                1 | 5 | 11..=14 => 1,
                2 => 2,
                21..=26 => 4,
                _ => 3,
            };
            self.zone_rects[zi] = Some(match self.zone_rects[zi] {
                Some(prev) if zone == 4 => prev.union(rect),
                _ => rect,
            });
        }
        let hovered = ui
            .ctx()
            .input(|i| i.pointer.hover_pos())
            .map(|pos| rect.contains(pos))
            .unwrap_or(false);
        if !hovered {
            return 0;
        }
        // Subtle hint only while hovering this zone (2.8.1): a
        // thin translucent inset outline, not a heavy frame
        // sitting over the toolbar content.
        let c = pal.muted;
        // Pixel-snapped grey frame exactly on the zone rect: this is
        // the current side-wheel control zone, edges aligned
        // with the buttons, no offset or blur (2.9.3).
        let ppp = ui.ctx().pixels_per_point().max(0.5);
        let snap = |v: f32| (v * ppp).round() / ppp;
        let frame = Rect::from_min_max(
            Pos2::new(snap(rect.left()), snap(rect.top())),
            Pos2::new(snap(rect.right()), snap(rect.bottom())),
        );
        // Frame outer edge == button rect outer edge (2.9.11):
        // no shrink, so corners coincide with the button's own
        // radius-8 border instead of a second offset ring.
        ui.painter().rect_stroke(
            frame,
            8.0,
            egui::Stroke::new(
                1.5_f32,
                egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 190),
            ),
            egui::StrokeKind::Inside,
        );
        // Smooth wheel (2.10.23): smooth_scroll_delta spreads
        // a notch over frames; wheel_steps emits whole steps
        // as travel accumulates (end stops in apply_zone_steps).
        let (raw_x, raw_y, shift) = ui.ctx().input(|i| {
            (
                i.smooth_scroll_delta.x,
                i.smooth_scroll_delta.y,
                i.modifiers.shift,
            )
        });
        // Hover + wheel controls the zone (2.9.4): side (tilt)
        // wheel, Shift+wheel, and now plain vertical wheel all
        // drive the hovered zone. Direction is unified:
        // tilt right / wheel down = next (+1 step), tilt left /
        // wheel up = previous (-1), same as T/G forward.
        let dx = if raw_x != 0.0 {
            raw_x
        } else if shift {
            raw_y
        } else {
            0.0
        };
        // Convert to signed "next" pixels: tilt right is
        // negative raw x; wheel down is negative raw y in egui.
        let next_px = if dx != 0.0 {
            -dx
        } else if zone == 3 && self.view != View::Focus {
            raw_y // points zone: raw sign kept; reversed x10 applied below, same as Wall wheel (2.9.7)
        } else {
            -raw_y
        };
        if next_px == 0.0 {
            return 0;
        }
        if self.toolbar_wheel.0 != zone {
            self.toolbar_wheel = (zone, 0.0);
        }
        let (mut steps, remainder) =
            wheel_steps(self.toolbar_wheel.1, next_px, 40.0);
        self.toolbar_wheel.1 = remainder;
        ui.ctx().request_repaint();
        // Points zone syncs with the Wall wheel (2.9.7): reversed
        // direction, 10 points per notch. Single (Focus) shown
        // candles keep the old ±1 direction/step untouched.
        if zone == 3 && self.view != View::Focus {
            steps = -steps * 10;
        }
        steps
    }

    /// Apply side-wheel steps for a header zone:
    /// 1 market, 2 TF, 3 points/shown, 4 grid, 5 coin,
    /// 6 auto-scroll (P) on/off.
    pub(crate) fn apply_zone_steps(&mut self, zone: u8, steps: i32) {
        if steps == 0 {
            return;
        }
        match zone {
            1 => {
                let idx = (self.scope.index() as i32 + steps).clamp(0, 2) as usize;
                let scope = Scope::ALL[idx];
                if scope != self.scope {
                    self.scope = scope;
                    self.top48_scope = scope;
                    self.pinned_focus_coin = None;
                    if self.picker_open.is_some() {
                        self.picker_open = Some(scope);
                        self.picker_sel = 0;
                        self.picker_query.clear();
                    }
                    self.on_scope_or_tf_changed();
                }
            }
            2 => {
                let dir = if steps > 0 { 1 } else { -1 };
                for _ in 0..steps.abs() {
                    let tf = cycle_tf(&self.tf, dir);
                    self.set_tf(tf);
                }
            }
            3 => {
                if self.view == View::Focus {
                    self.chart_view.visible =
                        clamp_points((self.chart_view.visible as i32 + steps).max(0) as usize);
                    self.chart_view.offset = 0;
                } else {
                    let pts =
                        clamp_points((self.settings.points as i32 + steps).max(0) as usize);
                    self.set_points(pts);
                }
            }
            4 => {
                let mut mode = self.effective_grid();
                mode = mode.stepped(steps);
                self.settings.grid_mode = mode;
                self.settings.save(&self.db);
                self.grid_page = 0;
                self.page_started = Instant::now();
            }
            5 => {
                // Coin button wheel (2.9.22): loop through the
                // FULL ranking of the 1/2/3 filter; the Wall
                // page follows the focus coin (2.10.40).
                self.step_focus_full_rank(steps);
            }
            26 => {
                // Grid Ripple sort (2.10.51): hover wheel
                // steps the sort key, ends stop.
                self.ripple_sort = self.ripple_sort.stepped(steps);
                self.ripple_page = 0;
            }
            25 => {
                // List sort (2.10.65, header row 2): hover
                // wheel steps the sort mode, ends stop --
                // same clamp the old in-page button used.
                let modes: Vec<SortMode> = SortMode::ALL
                    .iter()
                    .copied()
                    .filter(|m| *m != SortMode::Custom || self.list_watch_tab)
                    .collect();
                let cur = modes
                    .iter()
                    .position(|m| *m == self.settings.sort_mode)
                    .unwrap_or(0) as i32;
                let next = modes[(cur + steps).clamp(0, modes.len() as i32 - 1) as usize];
                self.set_sort_mode(next);
            }
            6 => {
                // P button wheel (2.9.18): up = on, down = off.
                if let Some(on) = auto_scroll_wheel_on(steps) {
                    if self.settings.wall_auto_scroll_on(self.effective_grid()) != on {
                        self.settings.wall_auto_scroll = Some(on);
                        self.settings.save(&self.db);
                        self.page_started = Instant::now();
                    }
                }
            }
            _ => {}
        }
    }

    /// Exchange-style top header (2.6): row 1 = coin selector
    /// (click opens the market's Top-48 picker), big price, 24h %,
    /// 24h high/low, 24h volume, window %, LIVE/STALE, updated;
    /// row 2 = market picker buttons (1 HL / 2 Crypto / 3 xyz —
    /// click opens that market's list, same as the digit keys),
    /// TF group with ‹ ›, points ▲▼ (Wall) or shown-candle count
    /// (K-Line), grid mode (Wall) / pause-resume (K-Line).

    /// Toggle a header dropdown list (2.9.24): click opens a
    /// list to pick from instead of cycling away with no way
    /// back; clicking the same button again closes it.
    pub(crate) fn toggle_header_menu(&mut self, kind: u8, anchor: Rect) {
        if self.header_menu == Some(kind) {
            self.header_menu = None;
        } else {
            // Panels mutually exclusive (2.10.30): opening
            // a header dropdown releases the coin picker.
            self.picker_open = None;
            self.picker_hover_armed = false;
            self.header_menu = Some(kind);
            self.header_menu_anchor = Some(anchor);
            self.panel_opened_at = Instant::now();
        }
    }

    /// Header dropdown list (2.9.24): options under the button,
    /// current one marked; click picks + closes, click outside
    /// or Esc closes. Hover wheel on the button is unchanged.
    pub(crate) fn ui_header_menu(&mut self, ctx: &egui::Context, pal: &theme::Palette, texts: &i18n::T) {
        let Some(kind) = self.header_menu else { return };
        let Some(anchor) = self.header_menu_anchor else { return };
        let zh = self.settings.lang == Lang::Zh;
        // (label, selected, action id)
        let mut options: Vec<(String, bool, i32)> = Vec::new();
        match kind {
            1 => {
                // Four markets (2.10.65): 1 HL / 2 Crypto /
                // 3 xyz / 4 watchlist -- the same set the
                // 1/2/3/4 keys and the picker selector use,
                // set_market_state already handles 3.
                let cur = self.market_state();
                for i in 0..3 {
                    options.push((format!("{} {}", Scope::ALL[i].hotkey_digit(), Scope::ALL[i].label()), cur == i, i as i32));
                }
                options.push((format!("4 {}", texts.watchlist), cur == 3, 3));
            }
            2 => {
                for (i, tf) in TIMEFRAMES.iter().enumerate() {
                    options.push((tf.to_string(), *tf == self.tf, i as i32));
                }
            }
            3 => {
                let cur = if self.view == View::Focus { clamp_points(self.chart_view.visible) } else { self.settings.points };
                for v in [60usize, 90, 120, 180] {
                    options.push((v.to_string(), cur == v, v as i32));
                }
                if ![60usize, 90, 120, 180].contains(&cur) {
                    options.push((format!("{} ({})", cur, if zh { "自定" } else { "custom" }), true, cur as i32));
                }
            }
            4 => {
                for (i, g) in [GridMode::Wall24, GridMode::Single1, GridMode::Grid2x2, GridMode::Grid2x4].iter().enumerate() {
                    options.push((format!("{} {}", if zh { "格數" } else { "Grid" }, g.label()), self.effective_grid() == *g, i as i32));
                }
            }
            26 => {
                // Grid Ripple sort (2.10.51): volatility
                // first (the page's purpose), then 7d/24h
                // volume, then horizon amplitude.
                let zh = self.settings.lang == Lang::Zh;
                for (i, s) in RippleSort::ALL.iter().enumerate() {
                    options.push((
                        ripple_ui::ripple_sort_label(*s, zh),
                        self.ripple_sort == *s,
                        i as i32,
                    ));
                }
            }
            25 => {
                let modes: Vec<SortMode> = SortMode::ALL.iter().copied()
                    .filter(|m| *m != SortMode::Custom || self.list_watch_tab).collect();
                for (i, m) in modes.iter().enumerate() {
                    let arrow = if m.is_ascending() { " \u{25b2}" } else if *m == SortMode::Custom { "" } else { " \u{25bc}" };
                    let base = match m {
                        SortMode::Volume | SortMode::VolumeAsc => texts.volume24.to_string(),
                        SortMode::ChangeDesc | SortMode::ChangeAsc => "24h%".to_string(),
                        SortMode::Price | SortMode::PriceAsc => texts.price.to_string(),
                        SortMode::Name | SortMode::NameDesc => texts.coin.to_string(),
                        SortMode::Funding | SortMode::FundingAsc => texts.funding.to_string(),
                        SortMode::Custom => texts.sort_custom.to_string(),
                    };
                    options.push((format!("{base}{arrow}"), self.settings.sort_mode == *m, i as i32));
                }
            }
            _ => { self.header_menu = None; return; }
        }
        // Pixel-reverse geometry (2.9.48): menu width is
        // derived, never guessed — max(anchor width, longest
        // label + check slot 20 + pads 12+12), snapped to whole
        // points; left edge = anchor left, flipping to anchor
        // right when it would leave the screen; top = anchor
        // bottom + 4, flipping above when short of room.
        // Rows are exactly 32px, inset 4, check at +12, label
        // at +32 — identical to the settings dropdown.
        let label_w = options.iter().map(|(l, _, _)| {
            ctx.fonts(|f| f.layout_no_wrap(l.clone(), egui::FontId::proportional(13.5), pal.text).size().x)
        }).fold(0.0f32, f32::max);
        let width = (anchor.width().max(label_w + 44.0)).round();
        let row_h = 32.0;
        let height = 8.0 + row_h * options.len() as f32;
        let screen = ctx.screen_rect();
        let mut x = anchor.left().round();
        if x + width > screen.right() - 8.0 {
            x = (anchor.right() - width).round();
        }
        x = x.clamp(screen.left() + 8.0, (screen.right() - 8.0 - width).max(screen.left() + 8.0));
        let mut y = (anchor.bottom() + 4.0).round();
        if y + height > screen.bottom() - 8.0 {
            y = (anchor.top() - 4.0 - height).round();
        }
        let mut picked: Option<i32> = None;
        // Entrance pop (2.10.5): slide down 6px + fade in
        // over 180ms from open (kylig-fx Transition pattern).
        let fx_id = egui::Id::new("fx_header_menu");
        let now = ctx.input(|i| i.time);
        let started: f64 = ctx.data_mut(|d| {
            let v = d.get_temp_mut_or_insert_with(fx_id, || (kind, now));
            if v.0 != kind { *v = (kind, now); }
            v.1
        });
        let fx = anim::entrance((now - started) as f32);
        if fx < 1.0 { ctx.request_repaint(); }
        let area = egui::Area::new(egui::Id::new("header_menu"))
            .fixed_pos(egui::pos2(x, y - (1.0 - fx) * 6.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.set_opacity(0.35 + 0.65 * fx);
                let (menu, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
                let painter = ui.painter_at(menu.expand(26.0));
                anim::soft_shadow(&painter, menu, fx);
                painter.rect_filled(menu, 8.0, pal.raised_bg);
                painter.rect_stroke(menu, 8.0, egui::Stroke::new(1.0_f32, pal.border), egui::StrokeKind::Inside);
                for (i, (label, selected, id)) in options.iter().enumerate() {
                    let row = Rect::from_min_size(
                        egui::Pos2::new(menu.left() + 4.0, menu.top() + 4.0 + row_h * i as f32),
                        Vec2::new(width - 8.0, row_h),
                    );
                    // Hit area (2.10.64): rows contiguous
                    // in y, hit grows +-4x to the menu edge.
                    let resp = ui.interact(
                        anim::hit_rect(row, Vec2::new(width, row_h), (4.0, 0.0, 4.0, 0.0)),
                        ui.id().with(("header-menu-opt", kind, i)),
                        egui::Sense::click(),
                    );
                    // Rows cascade in (2.10.19 stagger) and the
                    // hover fill eases instead of snapping.
                    let row_fx = anim::entrance_stagger((now - started) as f32, i);
                    let ht = anim::hover_t(ctx, resp.id.with("row-hover"), resp.hovered());
                    if ht > 0.01 {
                        let c = pal.active_bg;
                        painter.rect_filled(row, 6.0, egui::Color32::from_rgba_unmultiplied(
                            c.r(), c.g(), c.b(), (255.0 * ht * row_fx) as u8));
                    }
                    let dx = -(1.0 - row_fx) * 6.0;
                    if *selected {
                        theme::draw_check(&painter,
                            egui::Pos2::new(row.left() + 13.0 + dx, row.center().y),
                            pal.accent, pal.bg);
                    }
                    painter.text(
                        egui::Pos2::new(row.left() + 28.0 + dx, row.center().y),
                        egui::Align2::LEFT_CENTER, label,
                        egui::FontId::proportional(13.5),
                        if *selected { pal.accent } else { pal.text });
                    if resp.clicked() {
                        picked = Some(*id);
                    }
                }
            });
        if let Some(id) = picked {
            self.header_menu = None;
            match kind {
                1 => self.set_market_state(id as usize),
                2 => { let tf = TIMEFRAMES[id as usize]; self.set_tf(tf); }
                3 => {
                    if self.view == View::Focus {
                        self.chart_view.visible = clamp_points(id as usize);
                        self.chart_view.offset = 0;
                    } else {
                        self.set_points(id as usize);
                    }
                }
                4 => {
                    self.settings.grid_mode = [GridMode::Wall24, GridMode::Single1, GridMode::Grid2x2, GridMode::Grid2x4][id as usize];
                    self.settings.save(&self.db);
                    self.grid_page = 0;
                    self.page_started = Instant::now();
                }
                26 => {
                    self.ripple_sort = RippleSort::ALL[id as usize];
                    self.ripple_page = 0;
                }
                25 => {
                    let modes: Vec<SortMode> = SortMode::ALL.iter().copied()
                        .filter(|m| *m != SortMode::Custom || self.list_watch_tab).collect();
                    if let Some(m) = modes.get(id as usize) {
                        self.set_sort_mode(*m);
                    }
                }
                _ => {}
            }
            return;
        }
        // Click outside closes (opening click ignored briefly).
        if self.panel_opened_at.elapsed() > Duration::from_millis(250) {
            let outside = ctx.input(|i| {
                i.pointer.button_pressed(egui::PointerButton::Primary)
                    && i.pointer.interact_pos()
                        .map(|pos| !area.response.rect.contains(pos) && !anchor.contains(pos))
                        .unwrap_or(false)
            });
            if outside {
                self.header_menu = None;
            }
        }
    }


    /// Top-left Wall return (2.10.14): List and Single both
    /// carry a labelled Wall button at the top-left of the
    /// content header (user: "list single 頁都沒有 左上角的
    /// wall" -- List had none, Single's icon-only square did
    /// not read as Wall). Same unified back surface + Wall
    /// grid icon (2.10.13) plus the Wall label, so it reads
    /// at a glance; switch_view keeps candle/points sync.
    pub(crate) fn ui_back_to_wall(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, width: f32, height: f32) {
        let label = if self.settings.lang == Lang::Zh { "多圖牆" } else { "Wall" };
        if theme::back_action_button(ui, pal, label, "", width, height, false) {
            self.switch_view(View::Wall);
        }
    }

    pub(crate) fn ui_header(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, texts: &i18n::T, live: bool) {
        // Unified header (2.10.65): Wall / Grid Ripple /
        // List / Single share this exact two-row Wall
        // format -- row 1 coin/star/price/24h%/stats/
        // updated, row 2 market | TF | points (Single:
        // candles) | mode sort (Ripple/List). No
        // four-cell market selector row on any mode;
        // market is the row-2 one-button everywhere.
        if self.view != View::Ripple {
            self.ripple_blocks_anchor = None;
        }
        let current = self
            .markets
            .get(self.focus_idx)
            .or_else(|| self.markets.first())
            .cloned();
        // Narrow window: header collapses to 3 boxes filling the
        // width — [coin/market picker] [‹ TF ›] [points/grid or
        // shown/pause] — no overlap, no clipped text. Breakpoint
        // aligns with the auto-grid downgrade (capacity <= 8).
        if ui.available_width() * ui.ctx().pixels_per_point() < 980.0 {
            let back_w = if self.view != View::Wall { 100.0 } else { 0.0 };
            let box_w = (ui.available_width() - 28.0 - back_w) / 3.0;
            ui.horizontal(|ui| {
                if self.view != View::Wall {
                    self.ui_back_to_wall(ui, pal, 92.0, 38.0);
                }
                // Box 1: coin / market selector + price/24h%
                let label = match &current {
                    Some(m) => format!(
                        "#{} {} · {} ▼\n{} 24h {}",
                        self.focus_rank_label(),
                        m.coin,
                        self.header_scope_label(),
                        fmt_price(m.price),
                        fmt_pct(m.change_24h_pct())
                    ),
                    None => format!("— · {} ▼", self.header_scope_label()),
                };
                let resp = ui
                    .add(
                        egui::Button::new(RichText::new(label).strong().size(13.0))
                            .min_size(Vec2::new(box_w, 38.0)),
                    )
                    .hover_text(if self.settings.lang == Lang::Zh {
                        "撳開選幣列表／滾輪全排名循環轉幣"
                    } else {
                        "Click: coin list / wheel: loop full ranking"
                    });
                let steps = self.zone_side_wheel(ui, resp.rect, 5, pal);
                self.apply_zone_steps(5, steps);
                if resp.clicked() {
                    let scope = self.scope;
                    self.toggle_picker(scope);
                }
                // Box 2: TF selector ‹ current ›
                let box2 = egui::Frame::new()
                    .fill(pal.cell_bg)
                    .stroke(egui::Stroke::new(1.0_f32, pal.border))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_min_size(Vec2::new(box_w - 6.0, 38.0));
                        ui.horizontal_centered(|ui| {
                        let btn_w = ((box_w - 70.0) / 2.0).max(30.0);
                        if ui
                            .add(egui::Button::new("‹").min_size(Vec2::new(btn_w, 38.0)))
                            .clicked()
                        {
                            let tf = cycle_tf(&self.tf, -1);
                            self.set_tf(tf);
                        }
                        let tf_resp = ui.add(
                            egui::Button::new(RichText::new(&self.tf).strong().size(16.0).color(pal.accent))
                                .min_size(Vec2::new(62.0, 38.0)),
                        );
                        if self.header_menu == Some(2) { self.header_menu_anchor = Some(tf_resp.rect); }
                        if tf_resp.clicked() {
                            self.toggle_header_menu(2, tf_resp.rect);
                        }
                        if ui
                            .add(egui::Button::new("›").min_size(Vec2::new(btn_w, 38.0)))
                            .clicked()
                        {
                            let tf = cycle_tf(&self.tf, 1);
                            self.set_tf(tf);
                        }
                        });
                    });
                let steps = self.zone_side_wheel(ui, box2.response.rect, 2, pal);
                self.apply_zone_steps(2, steps);
                // Box 3: points + grid (Wall) / shown + pause (K-Line)
                let box3 = egui::Frame::new()
                    .fill(pal.cell_bg)
                    .stroke(egui::Stroke::new(1.0_f32, pal.border))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_min_size(Vec2::new(box_w - 6.0, 38.0));
                        ui.horizontal_centered(|ui| {
                        if self.view == View::Focus {
                            let shown = clamp_points(self.chart_view.visible);
                            if ui
                                .add(egui::Button::new("−").min_size(Vec2::new(34.0, 38.0)))
                                .clicked()
                            {
                                self.chart_view.visible =
                                    clamp_points(shown.saturating_sub(1));
                                self.chart_view.offset = 0;
                            }
                            ui.label(
                                RichText::new(format!("{shown}"))
                                    .strong()
                                    .size(15.0)
                                    .color(pal.text),
                            );
                            if ui
                                .add(egui::Button::new("+").min_size(Vec2::new(34.0, 38.0)))
                                .clicked()
                            {
                                self.chart_view.visible = clamp_points(shown + 1);
                                self.chart_view.offset = 0;
                            }
                        } else {
                            if ui
                                .add(egui::Button::new("▲").min_size(Vec2::new(34.0, 38.0)))
                                .clicked()
                            {
                                let pts = cycle_points(self.settings.points, 1);
                                self.set_points(pts);
                            }
                            let pts_resp = ui.add(
                                egui::Button::new(RichText::new(format!("{}", self.settings.points)).strong().size(15.0).color(pal.text))
                                    .min_size(Vec2::new(48.0, 38.0)),
                            );
                            if self.header_menu == Some(3) { self.header_menu_anchor = Some(pts_resp.rect); }
                            if pts_resp.clicked() {
                                self.toggle_header_menu(3, pts_resp.rect);
                            }
                            if ui
                                .add(egui::Button::new("▼").min_size(Vec2::new(34.0, 38.0)))
                                .clicked()
                            {
                                let pts = cycle_points(self.settings.points, -1);
                                self.set_points(pts);
                            }
                            // Wall fixed 24/page (2.10.7/2.10.40): no grid button; pager is in the note strip.
                        }
                        });
                    });
                let steps = self.zone_side_wheel(ui, box3.response.rect, 3, pal);
                self.apply_zone_steps(3, steps);
            });
            // Narrow Grid Ripple sort (2.10.65): compact
            // full-width row under the three boxes (same
            // rule as the funding chip below); market is
            // in box 1 / picker / 1-4 keys, no selector
            // row. Never squeezed into the three boxes.
            if self.view == View::Ripple {
                let zh = self.settings.lang == Lang::Zh;
                ui.add_space(4.0);
                let resp = ui.add(
                    egui::Button::new(
                        RichText::new(format!(
                            "{} {} ▾",
                            if zh { "排序" } else { "Sort" },
                            ripple_ui::ripple_sort_label(self.ripple_sort, zh)
                        ))
                        .size(12.5),
                    )
                    .min_size(Vec2::new(ui.available_width(), 28.0)),
                );
                if self.header_menu == Some(26) { self.header_menu_anchor = Some(resp.rect); }
                let steps = self.zone_side_wheel(ui, resp.rect, 26, pal);
                if steps != 0 {
                    self.apply_zone_steps(26, steps);
                } else if resp.clicked() {
                    self.toggle_header_menu(26, resp.rect);
                }
                // Narrow three blocks (2.10.66): their own
                // full-width header row under the sort row
                // (10px orb clearance + 32px blocks), never
                // over the grid, never squeezed into the
                // three boxes. ui_ripple draws the blocks
                // into this measured anchor.
                ui.add_space(4.0);
                let (brect, _) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 42.0),
                    egui::Sense::hover(),
                );
                self.ripple_blocks_anchor = Some(Rect::from_min_size(
                    Pos2::new(brect.left(), brect.top() + 10.0),
                    Vec2::new(brect.width(), 32.0),
                ));
            }
            // Narrow List sort (2.10.65): same compact
            // full-width second row as Ripple sort.
            if self.view == View::List {
                let zh = self.settings.lang == Lang::Zh;
                ui.add_space(4.0);
                let resp = ui.add(
                    egui::Button::new(
                        RichText::new(format!(
                            "{} {} ▾",
                            if zh { "排序" } else { "Sort" },
                            self.list_sort_label(texts)
                        ))
                        .size(12.5),
                    )
                    .min_size(Vec2::new(ui.available_width(), 28.0)),
                );
                if self.header_menu == Some(25) { self.header_menu_anchor = Some(resp.rect); }
                let steps = self.zone_side_wheel(ui, resp.rect, 25, pal);
                if steps != 0 {
                    self.apply_zone_steps(25, steps);
                } else if resp.clicked() {
                    self.toggle_header_menu(25, resp.rect);
                }
            }
            // Narrow Single still gets the funding + OI
            // chip (2.10.50): compact second row, click
            // (or F) opens the same card; coin/price/TF
            // boxes above are never squeezed.
            if self.view == View::Focus {
                if let Some(m) = &current {
                    let zh = self.settings.lang == Lang::Zh;
                    let oi_chg = self.oi_samples.get(&m.coin)
                        .and_then(|r| oi_session_change(r));
                    let oi_txt = match oi_chg {
                        Some((pct, win)) => format!(
                            "OI {:+.1}% · {}{}", pct, win / 60_000,
                            if zh { "分" } else { "m" }),
                        None => format!("OI {}", fmt_usd(oi_notional(m.open_interest, m.price))),
                    };
                    ui.add_space(4.0);
                    let resp = ui.add(
                        egui::Button::new(
                            RichText::new(format!(
                                "{} {:+.4}%  |  {} ▾",
                                texts.funding, m.funding * 100.0, oi_txt))
                            .size(12.5)
                            .color(if m.funding >= 0.0 { pal.up } else { pal.down }),
                        )
                        .min_size(Vec2::new(ui.available_width(), 28.0)),
                    );
                    if resp.clicked() {
                        self.funding_card_open = !self.funding_card_open;
                    }
                    if self.funding_card_open {
                        self.funding_card_anchor = Some(resp.rect);
                    }
                }
            }
            // Header panel bottom (incl. its 10px bottom
            // margin): picker opens below this (2.10.30).
            self.header_bottom_y = ui.cursor().top() + 10.0;
            return;
        }
        // ---- Row 1: coin + price + 24h stats ----
        ui.horizontal(|ui| {
            if self.view != View::Wall {
                self.ui_back_to_wall(ui, pal, 92.0, 32.0);
            }
            let coin_label = match &current {
                Some(m) => format!(
                    "#{} {} · {} ▼",
                    self.focus_rank_label(),
                    m.coin,
                    self.header_scope_label()
                ),
                None => format!("— · {} ▼", self.header_scope_label()),
            };
            let resp = ui
                .add(
                    egui::Button::new(RichText::new(coin_label).strong().size(15.0))
                        .min_size(Vec2::new(170.0, 32.0)),
                )
                .hover_text(if self.settings.lang == Lang::Zh {
                    "撳開選幣列表／滾輪全排名循環轉幣"
                } else {
                    "Click: coin list / wheel: loop full ranking"
                });
            // Coin button wheel (2.9.16): hover + wheel turns
            // to the next/prev coin by rank, header refreshes.
            let steps = self.zone_side_wheel(ui, resp.rect, 5, pal);
            self.apply_zone_steps(5, steps);
            if resp.clicked() {
                let scope = self.scope;
                self.toggle_picker(scope);
            }
            if let Some(m) = &current {
                self.request_daily(&m.coin.clone());
                // Watchlist star for the header coin (Single mode).
                let starred = self.settings.watchlist.iter().any(|c| c == &m.coin);
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(if starred { "★" } else { "☆" })
                                .size(17.0)
                                .color(if starred { pal.accent } else { pal.muted }),
                        )
                        .min_size(Vec2::new(34.0, 32.0)),
                    )
                    .hover_text(if starred {
                        texts.remove_watch
                    } else {
                        texts.add_watch
                    })
                    .clicked()
                {
                    let coin = m.coin.clone();
                    self.toggle_watch(&coin);
                }
                // Fixed-width slots: price digits / % sign never
                // push the stats sideways (2.9 loop audit).
                ui.allocate_ui_with_layout(
                    Vec2::new(128.0, 32.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.label(
                            RichText::new(fmt_price(m.price))
                                .size(21.0)
                                .strong()
                                .color(pal.text),
                        );
                    },
                );
                let ch24 = m.change_24h_pct();
                ui.allocate_ui_with_layout(
                    Vec2::new(104.0, 32.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.label(
                            RichText::new(format!("24h {}", fmt_pct(ch24)))
                                .size(14.0)
                                .strong()
                                .color(if ch24 >= 0.0 { pal.up } else { pal.down }),
                        );
                    },
                );
                ui.separator();
                let (dh, dl) = self.daily_hl.get(&m.coin).copied().unwrap_or((0.0, 0.0));
                // Fixed-width stat columns (2.9.42 tidy): label
                // and value share one left edge per column and
                // columns never shift as digits change; hairline
                // separators divide the sections.
                let stat = |ui: &mut egui::Ui, width: f32, label: &str, value: String| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(width, 32.0),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(RichText::new(label).color(pal.faint).size(10.5));
                            ui.label(RichText::new(value).color(pal.text).size(13.5));
                        },
                    );
                };
                // Secondary stats drop out as the header narrows
                // (2.8.1) instead of squeezing into each other.
                let header_w = ui.available_width();
                if header_w > 560.0 {
                stat(
                    ui,
                    148.0,
                    texts.high_low24,
                    if dh > 0.0 {
                        format!("{} / {}", fmt_price(dh), fmt_price(dl))
                    } else {
                        "—".into()
                    },
                );
                ui.separator();
                }
                stat(ui, 84.0, texts.volume24, fmt_usd(m.day_volume));
                // Window %: whole drawn window (count×TF), following
                // wall points on Wall, shown candles on K-Line.
                let series: Vec<Candle> = self
                    .focus_candles
                    .get(&m.coin)
                    .filter(|c| !c.is_empty())
                    .or_else(|| self.candles.get(&m.coin))
                    .cloned()
                    .unwrap_or_default();
                let (count, win_pct) = if self.view == View::Focus {
                    let (a, b) = chart::visible_range(series.len(), &self.chart_view);
                    (b - a, if b > a { window_change_pct(&series[a..b]) } else { None })
                } else {
                    let n = series.len().min(self.settings.points);
                    (
                        n,
                        if n > 0 {
                            window_change_pct(&series[series.len() - n..])
                        } else {
                            None
                        },
                    )
                };
                ui.separator();
                stat(
                    ui,
                    92.0,
                    &format!("{} {}×{}", texts.window, count, self.tf),
                    match win_pct {
                        Some(p) => fmt_pct(p),
                        None => "—".into(),
                    },
                );
                let fund_secs = secs_to_next_funding(now_ms());
                if self.view == View::Focus {
                    // Funding + OI card (2.10.50, Yip: 費率
                    // 擺在 首先講當前幣 然後show 費率榜 /
                    // OI 變化也擺旁邊 / 點卡片才出): one
                    // click-to-open chip, funding left, OI
                    // change right; hover never opens it.
                    // Narrow headers keep a compact chip
                    // instead of dropping it (coin/price/TF
                    // are earlier in the row, never squeezed).
                    ui.separator();
                    let zh = self.settings.lang == Lang::Zh;
                    let oi_chg = self.oi_samples.get(&m.coin)
                        .and_then(|r| oi_session_change(r));
                    let compact = header_w <= 700.0;
                    let fund_txt = format!("{:+.4}%", m.funding * 100.0);
                    let oi_txt = match oi_chg {
                        Some((pct, win)) => format!(
                            "OI {:+.1}% · {}{}",
                            pct,
                            win / 60_000,
                            if zh { "分" } else { "m" }
                        ),
                        None => format!("OI {}", fmt_usd(oi_notional(m.open_interest, m.price))),
                    };
                    let label = if compact {
                        format!("{} {} ▾", fund_txt, oi_txt)
                    } else {
                        format!(
                            "{} {} · {:02}:{:02}  |  {} ▾",
                            texts.funding, fund_txt,
                            fund_secs / 60, fund_secs % 60, oi_txt
                        )
                    };
                    let resp = ui.add(
                        egui::Button::new(
                            RichText::new(label).size(12.5).color(
                                if m.funding >= 0.0 { pal.up } else { pal.down },
                            ),
                        )
                        .min_size(Vec2::new(if compact { 168.0 } else { 300.0 }, 32.0)),
                    );
                    if resp.clicked() {
                        self.funding_card_open = !self.funding_card_open;
                    }
                    if self.funding_card_open {
                        self.funding_card_anchor = Some(resp.rect);
                    }
                } else {
                if header_w > 430.0 {
                ui.separator();
                stat(
                    ui,
                    124.0,
                    texts.funding,
                    format!(
                        "{:.4}% · {:02}:{:02}",
                        m.funding * 100.0,
                        fund_secs / 60,
                        fund_secs % 60
                    ),
                );
                }
                if header_w > 700.0 {
                ui.separator();
                stat(
                    ui,
                    148.0,
                    texts.open_interest,
                    format!(
                        "{} ({})",
                        fmt_usd(m.open_interest * m.price),
                        fmt_usd(m.open_interest)
                    ),
                );
                }
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.last_meta_ok.is_some() {
                    let now = chrono::Local::now().format("%H:%M:%S");
                    let countdown = self
                        .last_meta_at
                        .map(|t| {
                            self.settings
                                .refresh_secs
                                .saturating_sub(t.elapsed().as_secs())
                        })
                        .unwrap_or(0);
                    ui.label(
                        RichText::new(format!(
                            "{} {} · {} {}s",
                            texts.updated, now, texts.next_refresh, countdown
                        ))
                        .color(pal.muted)
                        .size(12.0),
                    );
                }
                // LIVE/STALE moved to the bottom status bar
                // (2.10.1): at fullscreen it overlapped the
                // header stat columns on the right.
                if self.meta_in_flight {
                    ui.spinner();
                }
            });
        });
        ui.add_space(4.0);
        // ---- Row 2: universal one-button-per-function header
        // (2.9.8). Each function shows ONE button whose face is
        // the current value; click rotates to the next, hover +
        // wheel (plain/side/Shift) rotates either way. The hover
        // frame is drawn on the button's own rect, so frame and
        // wheel zone always align exactly. Same format on Wall,
        // List and Single; 1/2/3/4, T and G keys unchanged. ----
        ui.horizontal(|ui| {
            let zh = self.settings.lang == Lang::Zh;
            // Market: one button, face = current market,
            // every mode (2.10.65 unified header).
            {
            let mstate = self.market_state();
            let mlabel = match mstate {
                3 => format!("{} 4 {}", if zh { "市場" } else { "Market" }, texts.watchlist),
                i => format!(
                    "{} {} {}",
                    if zh { "市場" } else { "Market" },
                    Scope::ALL[i].hotkey_digit(),
                    Scope::ALL[i].label()
                ),
            };
            let resp = ui
                .add(
                    egui::Button::new(RichText::new(mlabel).strong().size(13.5))
                        .min_size(Vec2::new(128.0, 28.0)),
                )
                .hover_text(if zh {
                    "撳開列表揀市場／滾輪轉市場（1/2/3/4）"
                } else {
                    "Click: pick market / wheel: market (1/2/3/4)"
                });
            if self.header_menu == Some(1) { self.header_menu_anchor = Some(resp.rect); }
            let steps = self.zone_side_wheel(ui, resp.rect, 11, pal);
            if steps != 0 {
                self.cycle_market_state(steps);
            } else if resp.clicked() {
                self.toggle_header_menu(1, resp.rect);
            }
            ui.separator();
            }
            // TF: one button, face = current timeframe.
            let resp = ui
                .add(
                    egui::Button::new(
                        RichText::new(format!("TF {}", self.tf)).strong().size(13.5),
                    )
                    .min_size(Vec2::new(92.0, 28.0)),
                )
                .hover_text(if zh {
                    "撳開列表揀 TF／滾輪轉 TF（T）"
                } else {
                    "Click: pick timeframe / wheel: timeframe (T)"
                });
            if self.header_menu == Some(2) { self.header_menu_anchor = Some(resp.rect); }
            let steps = self.zone_side_wheel(ui, resp.rect, 2, pal);
            if steps != 0 {
                self.apply_zone_steps(2, steps);
            } else if resp.clicked() {
                self.toggle_header_menu(2, resp.rect);
            }
            ui.separator();
            if self.view == View::Focus {
                // Shown candles: one button, face = count.
                // Data shares Single's candle count/TF/coin.
                let shown = clamp_points(self.chart_view.visible);
                let resp = ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!("{} {}", texts.candle, shown))
                                .strong()
                                .size(13.5),
                        )
                        .min_size(Vec2::new(104.0, 28.0)),
                    )
                    .hover_text(if zh {
                        "撳開列表揀蠟燭數／滾輪 ±1 支"
                    } else {
                        "Click: pick candles / wheel: +-1 candle"
                    });
                if self.header_menu == Some(3) { self.header_menu_anchor = Some(resp.rect); }
                let steps = self.zone_side_wheel(ui, resp.rect, 3, pal);
                if steps != 0 {
                    self.apply_zone_steps(3, steps);
                } else if resp.clicked() {
                    self.toggle_header_menu(3, resp.rect);
                }
            } else {
                // Points: one button, face = current points.
                // Wheel keeps Wall direction (up -10 / down +10).
                let resp = ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!(
                                "{} {}",
                                if zh { "折點" } else { "Points" },
                                self.settings.points
                            ))
                            .strong()
                            .size(13.5),
                        )
                        .min_size(Vec2::new(104.0, 28.0)),
                    )
                    .hover_text(if zh {
                        "撳開列表揀折點／滾輪上−10下+10"
                    } else {
                        "Click: pick points / wheel up-10 down+10"
                    });
                if self.header_menu == Some(3) { self.header_menu_anchor = Some(resp.rect); }
                let steps = self.zone_side_wheel(ui, resp.rect, 3, pal);
                if steps != 0 {
                    self.apply_zone_steps(3, steps);
                } else if resp.clicked() {
                    self.toggle_header_menu(3, resp.rect);
                }
            }
            if self.view == View::Ripple {
                // Grid Ripple sort (2.10.51): one more
                // one-button function in the same row --
                // face is the current sort, click opens the
                // list, hover wheel steps with end stops.
                // Sorting changes display order only; the
                // true 7-day rank on each cell never moves.
                ui.separator();
                let resp = ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!(
                                "{} {}",
                                if zh { "排序" } else { "Sort" },
                                ripple_ui::ripple_sort_label(self.ripple_sort, zh)
                            ))
                            .strong()
                            .size(13.5),
                        )
                        .min_size(Vec2::new(128.0, 28.0)),
                    )
                    .hover_text(if zh {
                        "撳開列表揀排序／滾輪轉排序（兩端停）"
                    } else {
                        "Click: pick sort / wheel: sort (ends stop)"
                    });
                if self.header_menu == Some(26) { self.header_menu_anchor = Some(resp.rect); }
                let steps = self.zone_side_wheel(ui, resp.rect, 26, pal);
                if steps != 0 {
                    self.apply_zone_steps(26, steps);
                } else if resp.clicked() {
                    self.toggle_header_menu(26, resp.rect);
                }
            }
            if self.view == View::List {
                // List sort (2.10.65): moved into header
                // row 2, same slot/language as Ripple
                // sort -- face is current sort + arrow,
                // click opens the list, hover wheel steps
                // with end stops.
                ui.separator();
                let resp = ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!(
                                "{} {}",
                                if zh { "排序" } else { "Sort" },
                                self.list_sort_label(texts)
                            ))
                            .strong()
                            .size(13.5),
                        )
                        .min_size(Vec2::new(150.0, 28.0)),
                    )
                    .hover_text(if zh {
                        "撳開列表揀排序／滾輪轉排序（兩端停）"
                    } else {
                        "Click: pick sort / wheel: sort (ends stop)"
                    });
                if self.header_menu == Some(25) { self.header_menu_anchor = Some(resp.rect); }
                let steps = self.zone_side_wheel(ui, resp.rect, 25, pal);
                if steps != 0 {
                    self.apply_zone_steps(25, steps);
                } else if resp.clicked() {
                    self.toggle_header_menu(25, resp.rect);
                }
            }
            if self.view == View::Ripple {
                // Three blocks in the header (2.10.66,
                // Yip: "擺上去"): row 2's free right side,
                // right-aligned under the Updated line,
                // 32px tall centred on the 28px button
                // row -- same header, same frame language,
                // zero grid cells covered. ui_ripple
                // draws the blocks into this anchor; the
                // expanded card hangs below it.
                let avail = ui.available_rect_before_wrap();
                self.ripple_blocks_anchor = Some(Rect::from_min_max(
                    Pos2::new(avail.left() + 8.0, avail.top() - 2.0),
                    Pos2::new(avail.right(), avail.top() + 30.0),
                ));
            }
        });
        // Header panel bottom (incl. its 10px bottom
        // margin): picker opens below this (2.10.30).
        self.header_bottom_y = ui.cursor().top() + 10.0;
    }

    /// Funding + OI detail card (2.10.50): click-opened
    /// from the Single header chip (hover never opens),
    /// current coin first, funding ranking after (Yip:
    /// 首先講當前幣 然後show 費率榜). Esc / click
    /// outside closes; ranking row click jumps that
    /// coin into Single and the card follows. Data is
    /// the meta trunk already in hand -- zero extra
    /// fetch, nothing added to the 16 weight/s budget.
    pub(crate) fn ui_funding_card(
        &mut self,
        ctx: &egui::Context,
        pal: &theme::Palette,
        texts: &i18n::T,
    ) {
        let Some(m) = self
            .markets
            .get(self.focus_idx)
            .or_else(|| self.markets.first())
            .cloned()
        else {
            self.funding_card_open = false;
            return;
        };
        let zh = self.settings.lang == Lang::Zh;
        let anchor = self.funding_card_anchor.unwrap_or(Rect::from_min_size(
            Pos2::new(220.0, 120.0),
            Vec2::new(300.0, 32.0),
        ));
        let screen = ctx.screen_rect();
        let card_w = 360.0f32.min(screen.width() - 16.0);
        let x = anchor
            .left()
            .min(screen.right() - card_w - 8.0)
            .max(screen.left() + 8.0);
        let y = (anchor.bottom() + 6.0).min(screen.bottom() - 120.0);
        let (h1, h8, apr) = funding_rates(m.funding);
        let payer = match funding_payer(m.funding) {
            1 => if zh { "多頭俾空頭" } else { "longs pay shorts" },
            -1 => if zh { "空頭俾多頭" } else { "shorts pay longs" },
            _ => if zh { "唔使俾" } else { "no payment" },
        };
        let fund_secs = secs_to_next_funding(now_ms());
        let oi_not = oi_notional(m.open_interest, m.price);
        let oi_chg = self
            .oi_samples
            .get(&m.coin)
            .and_then(|r| oi_session_change(r));
        let universe: Vec<Market> = if self.all_markets.is_empty() {
            self.markets.clone()
        } else {
            self.all_markets.iter().map(|t| t.market.clone()).collect()
        };
        let (pos, neg) = funding_ranking(&universe, 5);
        let mut jump: Option<String> = None;
        // Spring entrance (2.10.50, Motion rule): the
        // click-opened card rises 8px on a hand-written
        // damped spring (anim::spring_pop, damping 26)
        // and fades in; interaction feedback only, the
        // numbers inside never move once settled.
        let now_t = ctx.input(|i| i.time);
        let since: f64 = ctx.data_mut(|d| {
            *d.get_temp_mut_or_insert_with(egui::Id::new("funding_card_since"), || now_t)
        });
        let pop = anim::spring_pop((now_t - since) as f32);
        if now_t - since < 0.6 {
            ctx.request_repaint();
        }
        let area = egui::Area::new(egui::Id::new("funding_card"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(x, y - (1.0 - pop) * 8.0))
            .show(ctx, |ui| {
                ui.set_opacity(0.4 + 0.6 * pop.min(1.0));
                egui::Frame::new()
                    .shadow(anim::frame_shadow(pop.min(1.0)))
                    .fill(pal.raised_bg)
                    .stroke(egui::Stroke::new(1.0_f32, pal.border))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(card_w - 24.0);
                        ui.label(
                            RichText::new(format!(
                                "{} · {}",
                                m.coin,
                                if zh { "當前幣" } else { "current coin" }
                            ))
                            .strong()
                            .size(15.0)
                            .color(pal.text),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!(
                                "{} 1h {:+.4}% · {}",
                                texts.funding,
                                h1 * 100.0,
                                payer
                            ))
                            .size(13.5)
                            .color(if m.funding >= 0.0 { pal.up } else { pal.down }),
                        );
                        ui.label(
                            RichText::new(format!(
                                "8h {:+.4}% · APR {:+.1}% · {} {:02}:{:02}",
                                h8 * 100.0,
                                apr * 100.0,
                                if zh { "下次結算" } else { "next settlement" },
                                fund_secs / 60,
                                fund_secs % 60
                            ))
                            .size(12.5)
                            .color(pal.muted),
                        );
                        let oi_line = match oi_chg {
                            Some((pct, win)) => format!(
                                "{} {} · {:+.1}% ({} {} {})",
                                texts.open_interest,
                                fmt_usd(oi_not),
                                pct,
                                if zh { "今次開啟" } else { "session" },
                                win / 60_000,
                                if zh { "分鐘" } else { "min" }
                            ),
                            None => format!(
                                "{} {} · {}",
                                texts.open_interest,
                                fmt_usd(oi_not),
                                if zh {
                                    "變化採樣中（今次開啟）"
                                } else {
                                    "change sampling (this session)"
                                }
                            ),
                        };
                        ui.label(
                            RichText::new(oi_line).size(12.5).color(pal.text),
                        );
                        ui.add_space(6.0);
                        ui.separator();
                        ui.label(
                            RichText::new(if zh {
                                "費率榜（全市場）"
                            } else {
                                "Funding board (full market)"
                            })
                            .strong()
                            .size(13.0)
                            .color(pal.text),
                        );
                        let row = |ui: &mut egui::Ui,
                                       coin: &str,
                                       rate: f64,
                                       jump: &mut Option<String>| {
                            let pay = match funding_payer(rate) {
                                1 => if zh { "多俾空" } else { "L→S" },
                                -1 => if zh { "空俾多" } else { "S→L" },
                                _ => "—",
                            };
                            let resp = ui.add(
                                egui::Button::new(
                                    RichText::new(format!(
                                        "{}  {:+.4}%/1h  {}",
                                        coin,
                                        rate * 100.0,
                                        pay
                                    ))
                                    .size(12.5)
                                    .color(if rate >= 0.0 {
                                        pal.up
                                    } else {
                                        pal.down
                                    }),
                                )
                                .min_size(Vec2::new(card_w - 24.0, 24.0)),
                            );
                            if resp.clicked() {
                                *jump = Some(coin.to_string());
                            }
                        };
                        for (coin, rate) in &pos {
                            row(ui, coin, *rate, &mut jump);
                        }
                        for (coin, rate) in &neg {
                            row(ui, coin, *rate, &mut jump);
                        }
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(if zh {
                                "預測費率，結算前會變；APR 假設費率不變。未計手續費／滑點／價差，唔係投資建議。"
                            } else {
                                "Predicted rate, can change before settlement; APR assumes it stays constant. Excludes fees/slippage/price move; not investment advice."
                            })
                            .size(11.0)
                            .color(pal.faint),
                        );
                    });
            });
        if let Some(coin) = jump {
            self.select_focus_coin(&coin);
            return;
        }
        // Click outside closes (the chip itself toggles).
        let card_rect = area.response.rect;
        let outside = ctx.input(|i| {
            i.pointer.button_pressed(egui::PointerButton::Primary)
                && i.pointer
                    .interact_pos()
                    .map(|p| !card_rect.contains(p) && !anchor.contains(p))
                    .unwrap_or(false)
        });
        if outside {
            self.funding_card_open = false;
        }
    }

}

impl App {
    /// Scope label for the header coin button: the true
    /// shared scope (2.10.57 -- Grid Ripple shows 1 HL
    /// as HL again, the real combined pool, never
    /// HL-read-as-Crypto); the Wall/Ripple watchlist
    /// pool reads as watchlist, matching the pool note.
    pub(crate) fn header_scope_label(&self) -> &'static str {
        if matches!(self.view, View::Wall | View::Ripple) && self.wall_watch {
            if self.settings.lang == Lang::Zh {
                "自選"
            } else {
                "Watchlist"
            }
        } else {
            self.scope.label()
        }
    }
}
