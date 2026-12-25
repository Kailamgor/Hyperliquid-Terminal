//! Wall View cell: rank, coin, price, window % (points×TF), 24h % small,
//! line chart and volume bars at the bottom.

use crate::anim;
use crate::chart;
use crate::i18n::T;
use crate::theme::Palette;
use egui::{Color32, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use hyperliquid_terminal::model::{fmt_pct, fmt_price, fmt_usd, window_change_pct, Candle, Market};

#[derive(PartialEq, Clone, Copy)]
pub enum CellAction {
    None,
    Open,
    CopyCoin,
    ToggleWatch,
    OpenHl,
    Pin,
}


/// Context-menu item with a drawn icon (2.9.44): fixed
/// 196x30 row, 18px icon slot, label, optional external
/// arrow at the right. Icons are painter-drawn, no emoji:
/// 0 external, 1 chart, 2 star, 3 pin, 4 copy.
pub fn menu_item(
    ui: &mut Ui,
    pal: &Palette,
    icon: u8,
    label: &str,
    accent: bool,
    external: bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(196.0, 30.0), Sense::click());
    let painter = ui.painter_at(rect);
    // Hover fill fades in/out (2.10.19) instead of snapping.
    let ht = anim::hover_t(ui.ctx(), resp.id.with("menu-hover"), resp.hovered());
    if ht > 0.01 {
        let c = pal.active_bg;
        painter.rect_filled(rect.shrink(2.0), 6.0,
            Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (255.0 * ht) as u8));
    }
    let col = if accent { pal.accent } else { pal.text };
    let icon_col = if accent { pal.accent } else { pal.muted };
    let c = Pos2::new(rect.left() + 16.0, rect.center().y);
    let stroke = Stroke::new(1.6_f32, icon_col);
    match icon {
        0 => {
            // External: box with arrow leaving top-right.
            painter.rect_stroke(
                Rect::from_center_size(Pos2::new(c.x - 1.0, c.y + 1.0), Vec2::splat(11.0)),
                2.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.line_segment([Pos2::new(c.x - 1.0, c.y + 1.0), Pos2::new(c.x + 6.0, c.y - 6.0)], stroke);
            painter.line_segment([Pos2::new(c.x + 1.0, c.y - 6.0), Pos2::new(c.x + 6.0, c.y - 6.0)], stroke);
            painter.line_segment([Pos2::new(c.x + 6.0, c.y - 6.0), Pos2::new(c.x + 6.0, c.y - 1.0)], stroke);
        }
        1 => {
            // Chart: axes + polyline.
            painter.line_segment([Pos2::new(c.x - 6.0, c.y - 6.0), Pos2::new(c.x - 6.0, c.y + 6.0)], stroke);
            painter.line_segment([Pos2::new(c.x - 6.0, c.y + 6.0), Pos2::new(c.x + 7.0, c.y + 6.0)], stroke);
            let pts = [
                Pos2::new(c.x - 4.0, c.y + 3.0),
                Pos2::new(c.x - 1.0, c.y - 1.0),
                Pos2::new(c.x + 2.0, c.y + 1.0),
                Pos2::new(c.x + 6.0, c.y - 5.0),
            ];
            for w in pts.windows(2) {
                painter.line_segment([w[0], w[1]], Stroke::new(1.8_f32, icon_col));
            }
        }
        2 => {
            painter.text(c, egui::Align2::CENTER_CENTER, "\u{2605}",
                egui::FontId::proportional(14.0), icon_col);
        }
        3 => {
            // Pin: head circle + stem.
            painter.circle_stroke(Pos2::new(c.x, c.y - 3.0), 4.5, stroke);
            painter.line_segment([Pos2::new(c.x, c.y + 1.0), Pos2::new(c.x, c.y + 7.0)], stroke);
        }
        _ => {
            // Copy: two overlapping sheets.
            painter.rect_stroke(
                Rect::from_center_size(Pos2::new(c.x + 2.0, c.y - 2.0), Vec2::splat(10.0)),
                2.0, stroke, egui::StrokeKind::Inside);
            painter.rect_stroke(
                Rect::from_center_size(Pos2::new(c.x - 2.0, c.y + 2.0), Vec2::splat(10.0)),
                2.0, stroke, egui::StrokeKind::Inside);
        }
    }
    painter.text(
        Pos2::new(rect.left() + 32.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.0),
        col,
    );
    if external {
        // Drawn north-east arrow at the right edge.
        let a = Pos2::new(rect.right() - 16.0, rect.center().y);
        let s = Stroke::new(1.8_f32, pal.accent);
        painter.line_segment([Pos2::new(a.x - 4.0, a.y + 4.0), Pos2::new(a.x + 4.0, a.y - 4.0)], s);
        painter.line_segment([Pos2::new(a.x - 1.0, a.y - 4.0), Pos2::new(a.x + 4.0, a.y - 4.0)], s);
        painter.line_segment([Pos2::new(a.x + 4.0, a.y - 4.0), Pos2::new(a.x + 4.0, a.y + 1.0)], s);
    }
    resp.clicked()
}


/// Draw one wall cell inside `rect`. Left-click opens the single chart;
/// right-click opens a small context menu (open / copy coin name).
pub fn draw_cell(
    ui: &mut Ui,
    rect: Rect,
    rank: usize,
    market: &Market,
    candles: &[Candle],
    tf: &str,
    points: usize,
    show_volume: bool,
    volume_color: hyperliquid_terminal::settings::VolumeColor,
    tz_min: Option<i32>,
    starred: bool,
    pal: &Palette,
    texts: &T,
    sync_ts: Option<i64>,
    signal: (i32, f32), // (1m rank delta, 1m price move %)
    // Selection-frame alpha (2.10.24): 0 when mouse and
    // keyboard have been still -- hover frame hidden,
    // surface lift and pill unchanged.
    selection_alpha: f32,
) -> (CellAction, Option<i64>) {
    let resp = ui.allocate_rect(rect, Sense::click());
    let painter = ui.painter_at(rect);
    // 2.9.45: hover lifts the surface one step (cell ->
    // raised) with an accent frame exactly on the rect;
    // no drop shadow (one flat surface ladder everywhere).
    // Hover lift eases (2.10.19): surface, frame colour and
    // frame width all travel together over 140ms; the frame
    // stays exactly on the cell rect throughout.
    let ht = anim::hover_t(ui.ctx(), resp.id.with("cell-hover"), resp.hovered());
    // Frame follows input recency (2.10.24); the raised
    // surface lift stays as plain hover feedback.
    let ft = ht * selection_alpha.clamp(0.0, 1.0);
    painter.rect(
        rect,
        8.0,
        anim::blend(pal.cell_bg, pal.raised_bg, ht),
        Stroke::new(1.0 + 0.5 * ft, anim::blend(pal.hairline, pal.accent, ft)),
        egui::StrokeKind::Inside,
    );
    let inner = rect.shrink(8.0);
    // Text scales with the cell both ways: big-cell modes scale up,
    // narrow cells scale DOWN (to 0.62) so coin/window%/price/24h%
    // never overlap; secondary labels drop out when very narrow.
    let sc = (rect.height() / 190.0).min(rect.width() / 215.0).clamp(0.62, 2.4);
    let head_h = 20.0 * sc;
    let win_pct = window_change_pct(candles);
    let win_col = match win_pct {
        Some(p) if p >= 0.0 => pal.up,
        Some(_) => pal.down,
        None => pal.muted,
    };
    let ch24 = market.change_24h_pct();
    let ch24_col = if ch24 >= 0.0 { pal.up } else { pal.down };

    // header line: #rank COIN [xyz]        60×15m -0.88%
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(Rect::from_min_size(inner.min, Vec2::new(inner.width(), head_h)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.label(RichText::new(format!("#{rank}")).color(pal.faint).size(11.5 * sc));
    child.label(
        RichText::new(market.short_name())
            .color(pal.text)
            .size(15.0 * sc)
            .strong(),
    );
    if market.is_xyz() && inner.width() > 200.0 {
        child.label(RichText::new("xyz").color(pal.accent).size(11.0 * sc));
    }
    child.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        // Window label: points×TF — the whole chart window, NOT one TF period.
        let label = match win_pct {
            Some(p) => format!("{}×{} {}", points, tf, fmt_pct(p)),
            None => format!("{}×{} —", points, tf),
        };
        ui.label(RichText::new(label).color(win_col).size(13.0 * sc).strong());
    });

    // price line: $153.0   24h +10.12%
    let mut child2 = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(Rect::from_min_size(
                Pos2::new(inner.left(), inner.top() + head_h),
                Vec2::new(inner.width(), head_h),
            ))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child2.label(
        RichText::new(fmt_price(market.price))
            .color(pal.text)
            .size(16.0 * sc)
            .strong(),
    );
    if inner.width() >= 135.0 {
        child2.label(
            RichText::new(format!("24h {}", fmt_pct(ch24)))
                .color(ch24_col)
                .size(11.0 * sc),
        );
    }
    // 1m anomaly + rank move right of price (2.10.12).
    if inner.width() >= 190.0 && (signal.0.abs() >= 3 || signal.1.abs() >= 0.30) {
        // Flame icon removed (Yip): 1m anomaly is the
        // border-beam glow frame + this 1m% text only.
        let mut label = format!("1m {:+.2}%", signal.1);
        if signal.0.abs() >= 3 {
            label += &format!(" {}{}", if signal.0 > 0 { "\u{25b2}" } else { "\u{25bc}" },
                signal.0.abs());
        }
        child2.label(RichText::new(label)
            .color(if signal.1 >= 0.0 { pal.up } else { pal.down })
            .size(11.0 * sc));
    }
    if inner.width() >= 300.0 {
        child2.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(format!("{} {}", texts.vol24, fmt_usd(market.day_volume)))
                    .color(pal.muted)
                    .size(11.0 * sc),
            );
        });
    }

    // chart area (line + volume bars)
    let chart_rect = Rect::from_min_max(
        Pos2::new(inner.left(), inner.top() + head_h * 2.0 + 4.0),
        Pos2::new(inner.right(), inner.bottom() - 16.0 * sc),
    );
    let mut hover_ts: Option<i64> = None;
    if candles.len() >= 2 {
        chart::draw_mini(ui, chart_rect, candles, show_volume, pal, volume_color);
        // Hover crosshair + pill (2.10.5), synchronised
        // across every chart (2.10.8): direct hover on this
        // cell returns its candle time; otherwise the sync
        // time from another chart draws the same-time pill.
        // Dev screenshot hook: HLTERMINAL_CROSSHAIR=1 forces
        // the crosshair on the #3 cell for preview shots.
        let fx_pos = resp.hover_pos().or_else(|| {
            if rank == 3 && std::env::var("HLTERMINAL_CROSSHAIR").as_deref() == Ok("1") {
                Some(Pos2::new(
                    chart_rect.left() + chart_rect.width() * 0.62,
                    chart_rect.top() + chart_rect.height() * 0.42,
                ))
            } else { None }
        });
        hover_ts = chart::draw_crosshair_pill(
            ui, chart_rect, candles, show_volume, pal, tf,
            tz_min, fx_pos, sync_ts, 11.0 * sc.max(0.85), false);
    } else {
        ui.painter_at(chart_rect).text(
            chart_rect.center(),
            egui::Align2::CENTER_CENTER,
            texts.loading,
            egui::FontId::proportional(12.0 * sc),
            pal.muted,
        );
    }

    // Footer time axis (2.9.37): three points under the chart
    // at their true x positions — start (first candle, left
    // edge), middle (centre candle, chart centre), now
    // (current time, right edge). Previously start and mid
    // were printed together at the left, so neither sat under
    // its point and there was no now. Times use the clock
    // timezone setting; format follows the window span.
    // Narrow cells keep start + now. Hidden on short cells.
    if rect.height() >= 105.0 && candles.len() >= 2 {
        let first = candles.first().unwrap();
        let mid = &candles[(candles.len() - 1) / 2];
        let span_ms = candles.last().unwrap().ts - first.ts;
        let fmt = if tf == "1d" {
            "%m-%d"
        } else if span_ms >= 2 * 24 * 3600 * 1000 {
            "%m-%d %H:%M"
        } else {
            "%H:%M"
        };
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or_else(|_| candles.last().unwrap().ts);
        let start_s = crate::fmt_ts_tz(first.ts, tz_min, fmt);
        let mid_s = crate::fmt_ts_tz(mid.ts, tz_min, fmt);
        let now_s = crate::fmt_ts_tz(now_ms, tz_min, fmt);
        let painter = ui.painter_at(rect);
        let y = inner.bottom() - 7.0 * sc;
        let font = egui::FontId::proportional(10.5 * sc);
        painter.text(
            Pos2::new(inner.left(), y),
            egui::Align2::LEFT_CENTER,
            start_s,
            font.clone(),
            pal.muted,
        );
        if inner.width() >= 165.0 {
            painter.text(
                Pos2::new(inner.center().x, y),
                egui::Align2::CENTER_CENTER,
                mid_s,
                font.clone(),
                pal.muted,
            );
        }
        let now_x = if starred { inner.right() - 16.0 } else { inner.right() };
        painter.text(
            Pos2::new(now_x, y),
            egui::Align2::RIGHT_CENTER,
            now_s,
            font,
            pal.muted,
        );
    } else if rect.height() >= 105.0 {
        ui.painter_at(rect).text(
            Pos2::new(inner.left(), inner.bottom() - 7.0 * sc),
            egui::Align2::LEFT_CENTER,
            format!("{} {}", texts.vol24, fmt_usd(market.day_volume)),
            egui::FontId::proportional(11.0 * sc),
            pal.muted,
        );
    }
    if starred {
        // Watchlist marker, bottom-right corner (top-right would
        // sit on the window-% label, 2.8.1).
        ui.painter_at(rect).text(
            Pos2::new(rect.right() - 12.0, rect.bottom() - 12.0),
            egui::Align2::CENTER_CENTER,
            "★",
            egui::FontId::proportional(13.0),
            pal.accent,
        );
    }
    // 1m anomaly frame (2.10.23, Yip: glowing/flashing
    // frame, NOT flowing light): whole frame flashes in
    // the move colour -- neon glow in dark, inverse matte
    // frame in light. No travelling beam head.
    if signal.1.abs() >= 0.30 {
        let col = if signal.1 >= 0.0 { pal.up } else { pal.down };
        crate::anim::anomaly_frame(
            &painter, rect, ui.ctx().input(|i| i.time), col, pal.dark);
        ui.ctx().request_repaint();
    }
    let mut action = if resp.clicked() { CellAction::Open } else { CellAction::None };
    resp.context_menu(|ui| {
        // Open on Hyperliquid first, accent + arrow (2.9.44).
        if menu_item(ui, pal, 0, texts.open_hl, true, true) {
            action = CellAction::OpenHl;
            ui.close();
        }
        if menu_item(
            ui,
            pal,
            2,
            if starred { texts.remove_watch } else { texts.add_watch },
            false,
            false,
        ) {
            action = CellAction::ToggleWatch;
            ui.close();
        }
        if menu_item(ui, pal, 1, texts.open_single, false, false) {
            action = CellAction::Open;
            ui.close();
        }
        if menu_item(ui, pal, 3, texts.pin_coin, false, false) {
            action = CellAction::Pin;
            ui.close();
        }
        if menu_item(ui, pal, 4, texts.copy_coin, false, false) {
            action = CellAction::CopyCoin;
            ui.close();
        }
    });
    (action, hover_ts)
}
