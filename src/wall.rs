//! Wall View cell: rank, coin, price, window % (points×TF), 24h % small,
//! line chart and volume bars at the bottom.

use crate::chart;
use crate::i18n::T;
use crate::theme::Palette;
use egui::{Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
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
    tz_min: Option<i32>,
    starred: bool,
    pal: &Palette,
    texts: &T,
) -> CellAction {
    let resp = ui.allocate_rect(rect, Sense::click());
    let painter = ui.painter_at(rect);
    if resp.hovered() {
        // soft shadow on hover (card-style lift, layout concept only)
        let shadow = rect.translate(egui::vec2(0.0, 2.0));
        painter.rect_filled(shadow, 8.0, egui::Color32::from_black_alpha(40));
    }
    let border = if resp.hovered() { pal.muted } else { pal.border };
    let border_w = if resp.hovered() { 1.5_f32 } else { 1.0_f32 };
    painter.rect(
        rect,
        8.0,
        pal.cell_bg,
        Stroke::new(border_w, border),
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
    child.label(RichText::new(format!("#{rank}")).color(pal.muted).size(12.0 * sc));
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
    if candles.len() >= 2 {
        chart::draw_mini(ui, chart_rect, candles, show_volume, pal);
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
    let mut action = if resp.clicked() { CellAction::Open } else { CellAction::None };
    resp.context_menu(|ui| {
        if ui.button(texts.open_single).clicked() {
            action = CellAction::Open;
            ui.close();
        }
        if ui
            .button(if starred { texts.remove_watch } else { texts.add_watch })
            .clicked()
        {
            action = CellAction::ToggleWatch;
            ui.close();
        }
        if ui.button(texts.pin_coin).clicked() {
            action = CellAction::Pin;
            ui.close();
        }
        if ui.button(texts.open_hl).clicked() {
            action = CellAction::OpenHl;
            ui.close();
        }
        if ui.button(texts.copy_coin).clicked() {
            action = CellAction::CopyCoin;
            ui.close();
        }
    });
    action
}
