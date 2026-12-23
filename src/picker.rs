//! Coin picker rows and picker overlay.
//! Split from main.rs in 2.10.0; behaviour unchanged.

use crate::*;

pub(crate) enum RowAction {
    Pick(String, Scope),
    ToggleWatch(String),
    MoveWatch(String, i32),
    Sort(SortMode),
    OpenHl(String),
    Pin(String),
}

/// Shared list rows (picker dropdown + List mode): star / rank /
/// coin / mini sparkline + window % / price / 24h % / 24h volume /
/// source. Column headers click to sort (arrow shows direction).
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
        let coin_w = (width - 72.0 - right_w - reserve).max(70.0);
        let mut cols = vec![(Col::Rank, 28.0, 44.0), (Col::Coin, 72.0, coin_w)];
        let mut x = 72.0 + coin_w;
        for (col, w) in right {
            cols.push((col, x, w));
            x += w;
        }
        cols
    };
    let header_of = |col: Col| -> (&str, Option<SortMode>, bool) {
        match col {
            Col::Rank => (texts.rank, Some(SortMode::Volume), false),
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
                let star_resp = ui.interact(
                    star_rect,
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
                if star_resp
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(if starred {
                        texts.remove_watch
                    } else {
                        texts.add_watch
                    })
                    .clicked()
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
                cell(
                    Col::Rank,
                    if item.rank > 0 {
                        format!("#{}", item.rank)
                    } else {
                        "\u{2014}".into()
                    },
                    pal.muted,
                    13.0,
                    false,
                );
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
                        let rr = ui.interact(
                            r,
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
                if resp
                    .clone()
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    action = Some(RowAction::Pick(m.coin.clone(), item.source));
                }
                resp.context_menu(|ui| {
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
                    if wall::menu_item(ui, &pal, 1, texts.open_single, false, false) {
                        action = Some(RowAction::Pick(m.coin.clone(), item.source));
                        ui.close();
                    }
                    if wall::menu_item(ui, &pal, 3, texts.pin_coin, false, false) {
                        action = Some(RowAction::Pin(m.coin.clone()));
                        ui.close();
                    }
                });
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
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .movable(false)
            .anchor(egui::Align2::LEFT_TOP, Vec2::new(206.0, 118.0))
            // Clamped inside the window (2.8.1): at the 980x640
            // minimum the old fixed 640x540 spilled off the bottom.
            .fixed_size({
                let screen = ctx.screen_rect().size();
                Vec2::new(
                    640.0f32.min((screen.x - 216.0).max(420.0)),
                    540.0f32.min((screen.y - 130.0).max(320.0)),
                )
            })
            .frame(
                egui::Frame::new()
                    .fill(pal.cell_bg)
                    .inner_margin(egui::Margin::same(10))
                    .stroke(egui::Stroke::new(1.0_f32, pal.border))
                    .corner_radius(8.0),
            )
            .show(ctx, |ui| {
                self.picker_rect = Some(ui.max_rect().expand(12.0));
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
        }
        self.handle_row_action(action, scope);
    }

    // Top ticker tape: 3 markets combined (Crypto + xyz = HL pool),
    // top 48 by 24h volume, coin / price / 24h % red-green, source
    // marked by dot colour + xyz: prefix. Smooth scroll, hover
    // pauses, click opens that coin's K-line Single Chart.
}

