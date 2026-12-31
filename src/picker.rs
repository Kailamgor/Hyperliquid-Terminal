//! Coin picker rows and picker overlay.
//! Split from main.rs in 2.10.0; behaviour unchanged.

use crate::*;

pub(crate) enum RowAction {
    /// Double click / Enter: open the K-line.
    Pick(String, Scope),
    /// Single click: select only (row index + coin),
    /// no page switch (2.10.31).
    Select(String, Scope, usize),
    ToggleWatch(String),
    MoveWatch(String, i32),
    Sort(SortMode),
    OpenHl(String),
}

/// Shared list rows (picker dropdown + List mode): star / rank /
/// rank move (List only, 2.10.38) / coin / mini sparkline +
/// window % / price / 24h % / 24h volume / source. Column
/// headers click to sort (arrow shows direction).
/// Rows are pre-filtered/sorted by the caller (search + sort live
/// in App::list_rows); sparkline uses the wall candle batch when
/// loaded. Watchlist tab in Custom order gets ↑/↓ reorder buttons.
#[allow(clippy::too_many_arguments)]
pub(crate) fn picker_rows(
    ui: &mut egui::Ui,
    pal: &theme::Palette,
    texts: &i18n::T,
    list: &[TickerItem],
    current_coin: Option<&str>,
    sel: Option<usize>,
    scroll_to_sel: bool,
    watchlist: &[String],
    sort_mode: SortMode,
    candles: &HashMap<String, Vec<Candle>>,
    points: usize,
    tf: &str,
    reorder: bool,
    volume_color: hyperliquid_terminal::settings::VolumeColor,
    sync_ts: Option<i64>,
    tz_min: Option<i32>,
    // True inside the picker overlay: the star tooltip
    // belongs to the top layer and still shows (2.10.30).
    in_picker: bool,
    // List page only (2.10.38): coin -> (rank delta vs ~1m
    // ago, 1m move %) -- the ticker_signals trunk itself, so
    // the List column, ticker tape and hover card can never
    // disagree. None in the picker overlay: no column there.
    rank_moves: Option<&HashMap<String, (i32, f32)>>,
) -> (Option<RowAction>, Option<i64>, std::ops::Range<usize>) {
    // Fixed-pixel columns (2.8.1): the old fraction-of-width
    // columns squeezed the window-% label into the price at
    // narrow widths ("60x15m -0$46915"). Numeric columns are
    // fixed width + right-aligned, the coin column flexes, and
    // secondary columns drop out as the row narrows
    // (model::list_columns) — text can never overlap.
    #[derive(Clone, Copy, PartialEq)]
    enum Col {
        Rank,
        RankMove,
        Coin,
        Spark,
        Window,
        Price,
        Change,
        Volume,
        Funding,
        Source,
    }
    // (column, width px, header, sort mode, right-aligned?)
    let layout = |width: f32| -> Vec<(Col, f32, f32)> {
        // returns (col, x offset, width)
        let show = list_columns(width);
        let mut right: Vec<(Col, f32)> = Vec::new();
        if show.sparkline {
            right.push((Col::Spark, 84.0));
        }
        right.push((Col::Window, 98.0));
        right.push((Col::Price, 98.0));
        right.push((Col::Change, 80.0));
        if show.volume {
            right.push((Col::Volume, 88.0));
        }
        if show.funding {
            right.push((Col::Funding, 80.0));
        }
        if show.source {
            right.push((Col::Source, 64.0));
        }
        let reserve = if reorder { 52.0 } else { 6.0 };
        let right_w: f32 = right.iter().map(|(_, w)| w).sum();
        // Rank-move column (2.10.38): fixed 52px beside the
        // rank (header "1m順位" measures ~41px at 12pt, value
        // triangle + 2 digits ~26px -- both fit untruncated).
        // It drops out under 560px row width (extreme font
        // scale at min window) before the coin name is ever
        // squeezed; secondary right columns drop first via
        // list_columns above.
        let move_w = if rank_moves.is_some() && width >= 560.0 { 52.0 } else { 0.0 };
        // 24h rank column (2.10.39): 64px so the header
        // "24h順位" + sort arrow and a full-market "#393"
        // both fit untruncated at 12-13pt; the coin column
        // flexes to absorb it. The number is the true
        // combined-market 24h-volume rank (item.rank, one
        // trunk from all_markets) on every row -- sorting,
        // filter, search and watchlist never renumber it --
        // while the 1m column beside it is only the Top-48
        // move vs ~1m ago. Position vs delta, side by side.
        let coin_x = 92.0 + move_w;
        let coin_w = (width - coin_x - right_w - reserve).max(70.0);
        let mut cols = vec![(Col::Rank, 28.0, 64.0)];
        if move_w > 0.0 {
            cols.push((Col::RankMove, 92.0, move_w));
        }
        cols.push((Col::Coin, coin_x, coin_w));
        let mut x = coin_x + coin_w;
        for (col, w) in right {
            cols.push((col, x, w));
            x += w;
        }
        cols
    };
    let header_of = |col: Col| -> (&str, Option<SortMode>, bool) {
        match col {
            Col::Rank => (texts.rank, Some(SortMode::Volume), false),
            // No sort of its own: the move is a signal beside
            // the rank, sorting stays on the rank/volume column.
            Col::RankMove => (texts.rank_move, None, false),
            Col::Coin => (texts.coin, Some(SortMode::Name), false),
            Col::Spark => ("", None, false),
            Col::Window => (texts.window, None, true),
            Col::Price => (texts.price, Some(SortMode::Price), true),
            Col::Change => (texts.change24, Some(SortMode::ChangeDesc), true),
            Col::Volume => (texts.volume24, Some(SortMode::Volume), true),
            Col::Funding => (texts.funding, Some(SortMode::Funding), true),
            Col::Source => (texts.source, None, false),
        }
    };
    let width = ui.available_width();
    let cols = layout(width);
    let (hrect, _) = ui.allocate_exact_size(Vec2::new(width, 22.0), egui::Sense::hover());
    let mut action: Option<RowAction> = None;
    let mut pill_hover: Option<i64> = None;
    for (ci, (col, xoff, w)) in cols.iter().enumerate() {
        let (label, mode, right_align) = header_of(*col);
        if label.is_empty() {
            continue;
        }
        let rect = Rect::from_min_size(
            Pos2::new(hrect.left() + xoff, hrect.top()),
            Vec2::new(*w, 22.0),
        );
        let resp = ui.interact(rect, ui.id().with(("sort_hdr", ci)), egui::Sense::click());
        // 2.9.10: every sortable header toggles asc/desc; the
        // arrow shows the live direction on the active column.
        let active = mode.map(|m| m.same_column(sort_mode)).unwrap_or(false);
        let arrow = if !active {
            ""
        } else if sort_mode.is_ascending() {
            " \u{25b2}"
        } else {
            " \u{25bc}"
        };
        let (pos, align) = if right_align {
            (Pos2::new(rect.right() - 4.0, hrect.center().y), egui::Align2::RIGHT_CENTER)
        } else {
            (Pos2::new(rect.left() + 2.0, hrect.center().y), egui::Align2::LEFT_CENTER)
        };
        ui.painter_at(rect).text(
            pos,
            align,
            format!("{label}{arrow}"),
            egui::FontId::proportional(12.0),
            if active { pal.accent } else { pal.muted },
        );
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            if let Some(m) = mode {
                // Re-clicking the active column flips direction;
                // a fresh column starts at its default direction.
                let next = if m.same_column(sort_mode) {
                    sort_mode.toggled()
                } else {
                    m
                };
                action = Some(RowAction::Sort(next));
            }
        }
    }
    ui.separator();
    // Virtualised rows (2.9.3): full-market list is ~393 rows;
    // only the visible slice is drawn.
    let viewport_h = ui.available_height();
    let mut scroll_area = egui::ScrollArea::vertical()
        .auto_shrink([false, false]);
    if scroll_to_sel {
        if let Some(s) = sel {
            scroll_area = scroll_area.vertical_scroll_offset(
                (s as f32 * 36.0 - viewport_h / 2.0).max(0.0));
        }
    }
    let mut visible_range = 0..0;
    scroll_area.show_rows(ui, 36.0, list.len().max(1), |ui, range| {
            visible_range = range.clone();
            let width = ui.available_width();
            let cols = layout(width);
            let col_rect = |rect: Rect, col: Col| -> Option<Rect> {
                cols.iter()
                    .find(|(c, _, _)| *c == col)
                    .map(|(_, xoff, w)| {
                        Rect::from_min_size(
                            Pos2::new(rect.left() + xoff, rect.top()),
                            Vec2::new(*w, rect.height()),
                        )
                    })
            };
            for this_idx in range {
                let Some(item) = list.get(this_idx) else {
                    ui.label(RichText::new(texts.no_match).color(pal.muted));
                    continue;
                };
                let m = &item.market;
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(width, 36.0), egui::Sense::click());
                let painter = ui.painter_at(rect);
                if this_idx % 2 == 1 && sel != Some(this_idx)
                    && current_coin != Some(m.coin.as_str()) {
                    painter.rect_filled(rect, 8.0, pal.inset_bg);
                }
                if sel == Some(this_idx) {
                    painter.rect(
                        rect,
                        8.0,
                        pal.active_bg,
                        egui::Stroke::new(1.5_f32, pal.accent),
                        egui::StrokeKind::Inside,
                    );
                } else if current_coin == Some(m.coin.as_str()) {
                    painter.rect_filled(rect, 8.0, pal.active_bg);
                    let bar = Rect::from_min_size(Pos2::new(rect.left(), rect.top() + 6.0), Vec2::new(3.0, (rect.height() - 12.0).max(0.0)));
                    painter.rect_filled(bar, 1.5, pal.accent);
                } else if resp.hovered() {
                    painter.rect_filled(rect, 8.0, pal.hover_bg);
                }
                let cy = rect.center().y;
                let ch = m.change_24h_pct();
                // Star toggle (watchlist) — its own click target.
                let starred = watchlist.iter().any(|c| c == &m.coin);
                let star_rect = Rect::from_center_size(
                    Pos2::new(rect.left() + 14.0, cy),
                    Vec2::splat(24.0),
                );
                // Hit area (2.10.64): star glyph stays
                // 24x24, hit rect grows to the full 36pt
                // row height and right to the rank text
                // (x+30) -- inside a clickable row the
                // interact radius never fires, so this is
                // the only way the star gets a real target.
                // Steals only row-select ring, no neighbour.
                let star_hit = anim::hit_rect(
                    star_rect,
                    Vec2::new(28.0, 44.0),
                    (0.0, 6.0, 4.0, 6.0),
                );
                let star_resp = ui.interact(
                    star_hit,
                    ui.id().with(("star", &m.coin)),
                    egui::Sense::click(),
                );
                painter.text(
                    star_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    if starred { "\u{2605}" } else { "\u{2606}" },
                    egui::FontId::proportional(16.0),
                    if starred { pal.accent } else { pal.muted },
                );
                let star_resp = star_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                let star_tip = if starred { texts.remove_watch } else { texts.add_watch };
                let star_resp = if in_picker {
                    star_resp.hover_text_top(star_tip)
                } else {
                    star_resp.hover_text(star_tip)
                };
                if star_resp.clicked()
                {
                    action = Some(RowAction::ToggleWatch(m.coin.clone()));
                }
                // Window % from the wall candle batch when loaded.
                let mut win_label = "\u{2014}".to_string();
                let mut win_col = pal.muted;
                let slice: Option<&[Candle]> =
                    candles.get(&m.coin).filter(|c| c.len() >= 2).map(|cs| {
                        if cs.len() > points {
                            &cs[cs.len() - points..]
                        } else {
                            &cs[..]
                        }
                    });
                if let Some(slice) = slice {
                    if let Some(p) = window_change_pct(slice) {
                        win_label = format!("{}\u{d7}{} {}", slice.len(), tf, fmt_pct(p));
                        win_col = if p >= 0.0 { pal.up } else { pal.down };
                    }
                    if let Some(sr) = col_rect(rect, Col::Spark) {
                        let spark_rect = sr.shrink2(Vec2::new(4.0, 5.0));
                        chart::draw_mini(ui, spark_rect, slice, false, pal, volume_color);
                        // Sparkline pill sync (2.10.8):
                        // hover one sparkline, every other
                        // chart shows the same-time pill.
                        let direct = resp.hover_pos()
                            .filter(|pos| spark_rect.contains(*pos));
                        if let Some(ts) = chart::draw_crosshair_pill(
                            ui, spark_rect, slice, false, pal, tf,
                            tz_min, direct, sync_ts, 9.5, true)
                        {
                            pill_hover = Some(ts);
                        }
                    }
                }
                // Text cells, each clipped to its own column rect.
                let cell = |col: Col, txt: String, color: egui::Color32, size: f32, right_align: bool| {
                    if let Some(cr) = col_rect(rect, col) {
                        let (pos, align) = if right_align {
                            (Pos2::new(cr.right() - 4.0, cy), egui::Align2::RIGHT_CENTER)
                        } else {
                            (Pos2::new(cr.left() + 2.0, cy), egui::Align2::LEFT_CENTER)
                        };
                        ui.painter_at(cr).text(
                            pos,
                            align,
                            txt,
                            egui::FontId::proportional(size),
                            color,
                        );
                    }
                };
                // 24h rank (2.10.39): full-market position
                // in primary text colour so it reads as the
                // row's standing, distinct from the coloured
                // 1m-move delta beside it; unranked
                // placeholder stays a faint honest dash.
                cell(
                    Col::Rank,
                    rank_label(item.rank),
                    if item.rank > 0 { pal.text } else { pal.faint },
                    13.0,
                    false,
                );
                // Rank move vs ~1m ago (2.10.38, List only):
                // Top 48 only -- outside renders nothing, no
                // baseline "—", flat "--", moved = hand-drawn
                // podium triangle + places (no emoji/glyph).
                // |delta| >= 3 full up/down colour, smaller
                // moves blend toward muted (ticker noise rule).
                if let Some(cr) = col_rect(rect, Col::RankMove) {
                    let delta = rank_moves
                        .and_then(|signals| signals.get(&m.coin))
                        .map(|s| s.0);
                    let p = ui.painter_at(cr);
                    match rank_move(item.rank, delta) {
                        RankMove::OutsideTop48 => {}
                        RankMove::NoBaseline => {
                            p.text(
                                Pos2::new(cr.left() + 2.0, cy),
                                egui::Align2::LEFT_CENTER,
                                "\u{2014}",
                                egui::FontId::proportional(12.5),
                                pal.faint,
                            );
                        }
                        RankMove::Flat => {
                            p.text(
                                Pos2::new(cr.left() + 2.0, cy),
                                egui::Align2::LEFT_CENTER,
                                "--",
                                egui::FontId::proportional(12.5),
                                pal.muted,
                            );
                        }
                        RankMove::Moved(d) => {
                            let base = if d > 0 { pal.up } else { pal.down };
                            let col = if rank_move_emphasised(d) {
                                base
                            } else {
                                anim::blend(base, pal.muted, 0.55)
                            };
                            // Podium triangle + rank baseline
                            // (2.10.36 icon language): up =
                            // triangle above the line, down =
                            // line above the triangle.
                            let cx = cr.left() + 8.0;
                            let (tri, line_y) = if d > 0 {
                                (
                                    vec![
                                        Pos2::new(cx, cy - 5.5),
                                        Pos2::new(cx + 4.5, cy + 2.0),
                                        Pos2::new(cx - 4.5, cy + 2.0),
                                    ],
                                    cy + 5.0,
                                )
                            } else {
                                (
                                    vec![
                                        Pos2::new(cx, cy + 5.5),
                                        Pos2::new(cx + 4.5, cy - 2.0),
                                        Pos2::new(cx - 4.5, cy - 2.0),
                                    ],
                                    cy - 5.0,
                                )
                            };
                            p.add(egui::Shape::convex_polygon(
                                tri,
                                col,
                                egui::Stroke::new(1.6_f32, col),
                            ));
                            p.line_segment(
                                [
                                    Pos2::new(cx - 4.5, line_y),
                                    Pos2::new(cx + 4.5, line_y),
                                ],
                                egui::Stroke::new(1.6_f32, col),
                            );
                            p.text(
                                Pos2::new(cr.left() + 17.0, cy),
                                egui::Align2::LEFT_CENTER,
                                format!("{}", d.abs()),
                                egui::FontId::proportional(12.5),
                                col,
                            );
                        }
                    }
                }
                cell(Col::Coin, m.coin.clone(), pal.text, 14.0, false);
                cell(Col::Window, win_label, win_col, 11.0, true);
                cell(Col::Price, fmt_price(m.price), pal.text, 13.0, true);
                cell(
                    Col::Change,
                    fmt_pct(ch),
                    if ch >= 0.0 { pal.up } else { pal.down },
                    13.0,
                    true,
                );
                cell(Col::Volume, fmt_usd(m.day_volume), pal.muted, 13.0, true);
                cell(
                    Col::Funding,
                    format!("{:.4}%", m.funding * 100.0),
                    if m.funding >= 0.0 { pal.up } else { pal.down },
                    12.0,
                    true,
                );
                if let Some(cr) = col_rect(rect, Col::Source) {
                    let dot_col = if item.source == Scope::Xyz {
                        egui::Color32::from_rgb(240, 160, 60)
                    } else {
                        pal.accent
                    };
                    let p = ui.painter_at(cr);
                    p.circle_filled(Pos2::new(cr.left() + 7.0, cy), 3.5, dot_col);
                    p.text(
                        Pos2::new(cr.left() + 16.0, cy),
                        egui::Align2::LEFT_CENTER,
                        item.source.label(),
                        egui::FontId::proportional(12.0),
                        pal.muted,
                    );
                }
                if reorder {
                    for (k, (glyph, dir)) in [("\u{2191}", -1i32), ("\u{2193}", 1i32)]
                        .iter()
                        .enumerate()
                    {
                        let r = Rect::from_center_size(
                            Pos2::new(rect.right() - 34.0 + k as f32 * 24.0, cy),
                            Vec2::splat(22.0),
                        );
                        // Hit area (2.10.64): glyph 22x22,
                        // hit grows to full row height;
                        // x stays (pair sits 2pt apart).
                        let r_hit = anim::hit_rect(
                            r,
                            Vec2::new(22.0, 44.0),
                            (0.0, 7.0, 0.0, 7.0),
                        );
                        let rr = ui.interact(
                            r_hit,
                            ui.id().with(("move_watch", &m.coin, dir)),
                            egui::Sense::click(),
                        );
                        painter.text(
                            r.center(),
                            egui::Align2::CENTER_CENTER,
                            *glyph,
                            egui::FontId::proportional(14.0),
                            if rr.hovered() { pal.accent } else { pal.muted },
                        );
                        if rr.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            action = Some(RowAction::MoveWatch(m.coin.clone(), *dir));
                        }
                    }
                }
                // Single click selects immediately,
                // double click opens the K-line
                // (2.10.31); no double-click wait.
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                match hyperliquid_terminal::model::click_intent(
                    resp.clicked(),
                    resp.double_clicked(),
                ) {
                    2 => action = Some(RowAction::Pick(m.coin.clone(), item.source)),
                    1 => {
                        action = Some(RowAction::Select(
                            m.coin.clone(),
                            item.source,
                            this_idx,
                        ))
                    }
                    _ => {}
                }
                // Preview hook: force row 2's real
                // context menu open for shots.
                let force_menu = this_idx == 1
                    && std::env::var("HLTERMINAL_CONTEXT_MENU").as_deref() == Ok("1");
                let menu = |ui: &mut egui::Ui| {
                    if wall::menu_item(ui, &pal, 0, texts.open_hl, true, true) {
                        action = Some(RowAction::OpenHl(m.coin.clone()));
                        ui.close();
                    }
                    if wall::menu_item(
                        ui,
                        &pal,
                        2,
                        if starred { texts.remove_watch } else { texts.add_watch },
                        false,
                        false,
                    ) {
                        action = Some(RowAction::ToggleWatch(m.coin.clone()));
                        ui.close();
                    }
                };
                if force_menu {
                    egui::Popup::context_menu(&resp)
                        .open(true)
                        .at_pointer()
                        .show(menu);
                } else {
                    resp.context_menu(menu);
                }
            }
        });
    (action, pill_hover, visible_range)
}

/// Sidebar theme button: painter-drawn sun/moon/monitor icon only
/// (no text label; hover tooltip explains), accent border + tint
/// when selected.

impl App {
    pub(crate) fn ui_picker(&mut self, ctx: &egui::Context, pal: &theme::Palette, texts: &i18n::T) {
        let Some(scope) = self.picker_open else { return };
        let (items, total) = self.picker_visible_items();
        if !items.is_empty() && self.picker_sel >= items.len() {
            self.picker_sel = items.len() - 1;
        }
        let searching = !self.picker_query.trim().is_empty();
        let mut action: Option<RowAction> = None;
        let mut close = false;
        let title = if self.picker_watch {
            format!("4 {}", texts.watchlist)
        } else {
            format!("{} {} · {}", scope.hotkey_digit(), scope.label(), items.len())
        };
        // Opens in the main screen area BELOW the header
        // (2.10.30, Yip: release Market/TF buttons): the
        // old fixed y=118 covered the Market/TF row, and
        // the coin tooltip drew over the picker title.
        // Top = measured header bottom + 8; height clamps
        // above the bottom bar at the 980x640 minimum.
        let screen = ctx.screen_rect().size();
        let top_y = picker_top_y(self.header_bottom_y, screen.y);
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .movable(false)
            .anchor(egui::Align2::LEFT_TOP, Vec2::new(206.0, top_y))
            .fixed_size(Vec2::new(
                640.0f32.min((screen.x - 216.0).max(420.0)),
                540.0f32.min((screen.y - top_y - 52.0).max(300.0)),
            ))
            .frame(
                egui::Frame::new()
                    .shadow(anim::frame_shadow(1.0))
                    .fill(pal.cell_bg)
                    .inner_margin(egui::Margin::same(10))
                    .stroke(egui::Stroke::new(1.0_f32, pal.border))
                    .corner_radius(8.0),
            )
            .show(ctx, |ui| {
                self.picker_rect = Some(ui.max_rect().expand(12.0));
                // Market selector on the picker header
                // (2.10.44): the title alone ("2 Crypto")
                // was not clickable -- pick HL / Crypto /
                // xyz / watchlist right here, counts and
                // all, same row as the List page header.
                self.ui_market_selector(ui, pal, texts);
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let edit = ui.add_sized(
                        Vec2::new(320.0, 36.0),
                        egui::TextEdit::singleline(&mut self.picker_query)
                            .hint_text(texts.search_all)
                            .font(egui::FontId::proportional(15.0))
                            .margin(egui::Margin::symmetric(10, 9)),
                    );
                    self.text_input_focused = true;
                    if !edit.has_focus() {
                        // Always: type-to-search opens with letters
                        // already in the box and the next letters
                        // must keep typing into it (2.9.2).
                        edit.request_focus();
                    }
                    if edit.changed() {
                        self.picker_sel = 0;
                        self.picker_scroll_to_sel = true;
                    }
                    if !self.picker_query.is_empty()
                        && ui.add_sized(Vec2::new(36.0, 36.0), egui::Button::new("×")).clicked()
                    {
                        self.picker_query.clear();
                    }
                    ui.label(
                        RichText::new(format!("{} / {}", items.len(), total))
                        .color(pal.muted)
                        .size(12.0),
                    );
                    for k in ["↑↓", "Enter", "1/2/3/4"] {
                        theme::keycap(ui, pal, k);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add_sized(Vec2::new(64.0, 36.0), egui::Button::new("× Esc")).clicked() {
                            close = true;
                        }
                    });
                });
                ui.add_space(6.0);
                if self.all_markets.is_empty() && items.is_empty() {
                    ui.label(texts.loading);
                    return;
                }
                let sel = self.picker_sel;
                let scroll = self.picker_scroll_to_sel;
                let (row_action, pill_hover, vis_range) = picker_rows(
                    ui,
                    pal,
                    texts,
                    &items,
                    None,
                    Some(sel),
                    scroll,
                    &self.settings.watchlist.clone(),
                    self.settings.sort_mode,
                    &self.candles,
                    self.settings.points,
                    &self.tf.clone(),
                    false,
                    self.settings.volume_color,
                    self.pill_sync_ts,
                    self.settings.clock_tz_min,
                    true,
                    // Picker overlay: no rank-move column
                    // (2.10.38 is List page only; the picker
                    // stays narrow and unchanged).
                    None,
                );
                action = row_action;
                self.queue_list_visible(&items, vis_range);
                // Picker owns sync while pointer is inside
                // it; outside, the page behind keeps owning
                // it (no per-frame clear flicker).
                let pointer_in_picker = ui.ctx().input(|i| i.pointer.hover_pos())
                    .map(|pos| self.picker_rect.map(|r| r.contains(pos)).unwrap_or(false))
                    .unwrap_or(false);
                if pill_hover.is_some() || pointer_in_picker {
                    if pill_hover != self.pill_sync_ts {
                        self.pill_sync_ts = pill_hover;
                        ui.ctx().request_repaint();
                    }
                }
                self.picker_scroll_to_sel = false;
            });
        if close {
            self.picker_open = None;
            self.picker_query.clear();
            self.picker_hover_armed = false;
        }
        self.handle_row_action(action, scope);
        // Hover-release (2.10.30): once the pointer has
        // been inside the picker, moving it out to the
        // header/main area releases (closes) the picker
        // so Market/TF etc. are immediately operable --
        // no click/Esc needed, no tooltip/layer in the
        // way. Unarmed (keyboard/click open, pointer not
        // yet inside) never auto-closes; a row context
        // menu holds it open. Query is kept for reopen.
        if self.picker_open.is_some() {
            let pointer = ctx.input(|i| i.pointer.hover_pos());
            let inside = pointer
                .map(|pos| {
                    self.picker_rect
                        // Top expansion covers the window
                        // title bar above the content rect.
                        .map(|r| r.expand2(Vec2::new(6.0, 28.0)).contains(pos))
                        .unwrap_or(false)
                })
                .unwrap_or(false);
            if inside {
                self.picker_hover_armed = true;
            } else if picker_hover_release(
                self.picker_hover_armed,
                inside,
                egui::Popup::is_any_open(ctx),
            ) {
                self.picker_open = None;
                self.picker_hover_armed = false;
                ctx.request_repaint();
            }
        }
    }

    // Top ticker tape: 3 markets combined (Crypto + xyz = HL pool),
    // top 48 by 24h volume, coin / price / 24h % red-green, source
    // marked by dot colour + xyz: prefix. Smooth scroll, hover
    // pauses, click opens that coin's K-line Single Chart.
}

