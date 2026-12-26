//! Wall View cell: rank, coin, price, window % (points×TF), 24h % small,
//! line chart and volume bars at the bottom.

use crate::anim;
use crate::chart;
use crate::i18n::T;
use crate::theme::Palette;
use egui::{Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use hyperliquid_terminal::model::{fmt_pct, fmt_price, fmt_usd, window_change_pct, Candle, Market};

#[derive(PartialEq, Clone, Copy)]
pub enum CellAction {
    None,
    /// Single click: select only (2.10.31).
    Select,
    /// Double click: open the K-line (Single).
    Open,
    CopyCoin,
    ToggleWatch,
    OpenHl,
    OpenData,
}


/// Context-menu item with a drawn icon (2.9.44): fixed
/// 196x30 row, 18px icon slot, label, optional external
/// arrow at the right. Icons are painter-drawn, no emoji:
/// 0 external, 1 chart, 2 star, 3 pin (retired
/// 2.10.31), 4 copy, 5 data (footprint bars).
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
        5 => {
            // Data: footprint-style stacked bars.
            for (dx, dy, h) in [(-6.0, -2.0, 8.0), (0.0, -6.0, 12.0), (6.0, -4.0, 10.0)] {
                painter.rect_filled(
                    Rect::from_min_size(
                        Pos2::new(c.x + dx - 2.0, c.y + dy),
                        Vec2::new(4.0, h),
                    ),
                    1.0,
                    icon_col,
                );
            }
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


/// Draw one wall cell inside `rect`. Single click
/// selects, double click opens the K-line (2.10.31);
/// right-click menu: Open on Hyperliquid / watchlist /
/// Open Data / copy coin name.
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
    // Corner bubbles (2.10.33, floating row 2.10.35):
    // (24h-volume rank delta vs ~1m ago, 1m-anomaly count
    // in 90m, history warming). Rank None = no baseline
    // yet (—; a true no-move is --), count None = no
    // coverage yet (—; a true zero hides the flame bubble
    // entirely, 2.10.34). The bubbles themselves are drawn
    // by draw_corner_bubbles AFTER the whole grid (see
    // wall_ui) so they float over the frame, the selection
    // cursor and the anomaly glow; this cell only reports
    // whether they show (third return value).
    badge: (Option<i32>, Option<usize>, bool),
    // Selection-frame alpha (2.10.24): 0 when mouse and
    // keyboard have been still -- hover frame hidden,
    // surface lift and crosshair pill unchanged.
    selection_alpha: f32,
    // Badge selection (2.10.34): true only for the
    // keyboard-cursor / single-click-selected cell while
    // its selection frame is visible. Badges show on the
    // hovered cell or this cell, nowhere else.
    badge_selected: bool,
    // Rank-change trigger (2.10.35): true inside the
    // 15-minute window after this coin's rank position
    // changed -- bubbles stay up without hover, flame
    // follows. Expired/false folds back to hover/selected.
    badge_triggered: bool,
) -> (CellAction, Option<i64>, bool) {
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

    // Corner bubbles (2.10.35, Yip: floating bubbles
    // straddling the top frame at the top-right corner,
    // rank left, flame right, hover/selected only): they
    // float OVER the frame line, half above the cell, so
    // the header and price rows keep their full width --
    // no reserved pill slot, window % / 24h % / volume
    // never move when the bubbles appear. The bubble
    // bottom ends 8 below the top frame, clear of the
    // header glyphs. Drawing happens after the grid in
    // draw_corner_bubbles; here we only decide visibility
    // (gate: hovered, selected, or inside the 15-minute
    // rank-change trigger; a faded selection frame alone
    // no longer keeps them up).
    let show_badges = hyperliquid_terminal::model::wall_badge_visible(
        resp.hovered(),
        badge_selected,
        badge_triggered,
    );
    let ctx = ui.ctx().clone();
    let measure = move |text: &str, size: f32| -> f32 {
        ctx.fonts(|f| {
            f.layout_no_wrap(text.to_string(), egui::FontId::proportional(size), pal.text)
                .size()
                .x
        })
    };
    let gap = 6.0 * sc.clamp(0.7, 1.4);

    // Header row: #rank COIN [xyz]   60×15m +0.88% (full width;
    // the corner bubbles float over the frame above it)
    let rank_text = format!("#{rank}");
    let coin_text = market.short_name().to_string();
    // Window label: points×TF — the whole chart window, NOT one TF period.
    let win_text = match win_pct {
        Some(p) => format!("{}×{} {}", points, tf, fmt_pct(p)),
        None => format!("{}×{} —", points, tf),
    };
    let xyz_w = if market.is_xyz() && inner.width() > 200.0 {
        measure("xyz", 11.0 * sc) + gap
    } else {
        0.0
    };
    // (font factor, with xyz) attempts, fullest first; the
    // xyz tag drops only when no attempt fits with it.
    let mut row1: Option<(f32, bool)> = None;
    for with_xyz in [true, false] {
        for f in [1.0f32, 0.9, 0.82] {
            let need = measure(&rank_text, 11.5 * sc * f)
                + gap
                + measure(&coin_text, 15.0 * sc * f)
                + if with_xyz { xyz_w } else { 0.0 }
                + gap
                + measure(&win_text, 13.0 * sc * f);
            if need <= inner.width() {
                row1 = Some((f, with_xyz && xyz_w > 0.0));
                break;
            }
        }
        if row1.is_some() {
            break;
        }
    }
    let (f1, show_xyz) = row1.unwrap_or((0.82, false));
    let cy1 = inner.top() + head_h / 2.0;
    let painter = ui.painter_at(rect);
    let mut x = inner.left();
    painter.text(
        Pos2::new(x, cy1),
        egui::Align2::LEFT_CENTER,
        &rank_text,
        egui::FontId::proportional(11.5 * sc * f1),
        pal.faint,
    );
    x += measure(&rank_text, 11.5 * sc * f1) + gap;
    painter.text(
        Pos2::new(x, cy1),
        egui::Align2::LEFT_CENTER,
        &coin_text,
        egui::FontId::proportional(15.0 * sc * f1),
        pal.text,
    );
    x += measure(&coin_text, 15.0 * sc * f1);
    if show_xyz {
        painter.text(
            Pos2::new(x + gap, cy1),
            egui::Align2::LEFT_CENTER,
            "xyz",
            egui::FontId::proportional(11.0 * sc),
            pal.accent,
        );
    }
    let win_right = inner.right();
    painter.text(
        Pos2::new(win_right, cy1),
        egui::Align2::RIGHT_CENTER,
        &win_text,
        egui::FontId::proportional(13.0 * sc * f1),
        win_col,
    );

    // Price row: $153.0  24h +10.12%  1m +0.42% (full
    // width; the flame bubble floats on the top frame,
    // not here). The 1m % text and the anomaly glow frame
    // are unchanged.
    let price_text = fmt_price(market.price);
    let ch24_text = format!("24h {}", fmt_pct(ch24));
    let anomaly = signal.1.abs() >= hyperliquid_terminal::model::ANOMALY_MOVE_PCT;
    let m1_text = if anomaly && inner.width() >= 190.0 {
        Some(format!("1m {:+.2}%", signal.1))
    } else {
        None
    };
    // (show 24h%, font factor) attempts; 1m % stays in
    // every attempt, 24h% drops on narrow cells.
    let mut row2: Option<(bool, f32)> = None;
    for (show24, f) in [
        (true, 1.0f32),
        (true, 0.9),
        (false, 1.0),
        (false, 0.85),
        (false, 0.78),
    ] {
        let show24 = show24 && inner.width() >= 135.0;
        let mut need = measure(&price_text, 16.0 * sc * f);
        if show24 {
            need += measure(&ch24_text, 11.0 * sc * f) + gap;
        }
        if let Some(m1) = &m1_text {
            need += measure(m1, 11.0 * sc * f) + gap;
        }
        if need <= inner.width() {
            row2 = Some((show24, f));
            break;
        }
    }
    let (show24, f2) = row2.unwrap_or((false, 0.78));
    let cy2 = inner.top() + head_h * 1.5;
    let mut x = inner.left();
    painter.text(
        Pos2::new(x, cy2),
        egui::Align2::LEFT_CENTER,
        &price_text,
        egui::FontId::proportional(16.0 * sc * f2),
        pal.text,
    );
    x += measure(&price_text, 16.0 * sc * f2) + gap;
    if show24 {
        painter.text(
            Pos2::new(x, cy2),
            egui::Align2::LEFT_CENTER,
            &ch24_text,
            egui::FontId::proportional(11.0 * sc * f2),
            ch24_col,
        );
        x += measure(&ch24_text, 11.0 * sc * f2) + gap;
    }
    if let Some(m1) = &m1_text {
        painter.text(
            Pos2::new(x, cy2),
            egui::Align2::LEFT_CENTER,
            m1,
            egui::FontId::proportional(11.0 * sc * f2),
            if signal.1 >= 0.0 { pal.up } else { pal.down },
        );
        x += measure(m1, 11.0 * sc * f2) + gap;
    }
    let vol_right = inner.right();
    if inner.width() >= 300.0 {
        // 24h volume keeps its wide-cell slot at the
        // right edge of the price row.
        let vol_text = format!("{} {}", texts.vol24, fmt_usd(market.day_volume));
        let vol_w = measure(&vol_text, 11.0 * sc);
        if x + vol_w <= vol_right {
            painter.text(
                Pos2::new(vol_right, cy2),
                egui::Align2::RIGHT_CENTER,
                &vol_text,
                egui::FontId::proportional(11.0 * sc),
                pal.muted,
            );
        }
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
    if signal.1.abs() >= hyperliquid_terminal::model::ANOMALY_MOVE_PCT {
        let col = if signal.1 >= 0.0 { pal.up } else { pal.down };
        crate::anim::anomaly_frame(
            &painter, rect, ui.ctx().input(|i| i.time), col, pal.dark);
        ui.ctx().request_repaint();
    }
    // Single click selects, double click opens the
    // K-line (2.10.31); selection is immediate, no
    // double-click wait.
    let mut action = match hyperliquid_terminal::model::click_intent(
        resp.clicked(),
        resp.double_clicked(),
    ) {
        2 => CellAction::Open,
        1 => CellAction::Select,
        _ => CellAction::None,
    };
    // Preview hook (HLTERMINAL_CONTEXT_MENU=1): force
    // this cell's real context menu open for shots
    // (synthetic X11 clicks do not reach winit).
    let force_menu = rank == 2
        && std::env::var("HLTERMINAL_CONTEXT_MENU").as_deref() == Ok("1");
    let menu = |ui: &mut Ui| {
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
        // Item 3 = Open Data (2.10.31, Yip "3open data
        // del pin"): focus this coin on the Data page.
        // K-line opens by double click / Enter; the Pin
        // item is deleted.
        if menu_item(ui, pal, 5, texts.open_data, false, false) {
            action = CellAction::OpenData;
            ui.close();
        }
        if menu_item(ui, pal, 4, texts.copy_coin, false, false) {
            action = CellAction::CopyCoin;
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
    (action, hover_ts, show_badges)
}

/// Floating corner bubbles (2.10.35, Yip: "泡泡懸浮在
/// 框線右上角 ... 右上角排序 左到右 排名 🔼xx 🔽xx"):
/// one row straddling the cell's top frame at the
/// top-right corner -- rank bubble left (drawn triangle +
/// move, or -- / —), flame bubble right (drawn flame +
/// ×N) -- drawn AFTER the whole grid so the bubbles float
/// over the cell frame, the selection cursor and the 1m
/// anomaly glow, with a soft drop shadow for the lifted
/// look. Radius 8 (the app frame radius, and half the
/// 16px bubble height, so a full pill). Geometry comes
/// from model::corner_bubble_rects: half the bubble (8)
/// floats above the cell, exactly filling the 8px grid
/// gap without covering the cell above; the group
/// overhangs the right frame by 4, inside the gap, never
/// reaching the neighbour. A zero anomaly count hides
/// the flame bubble and the rank bubble right-aligns
/// alone. Icons are hand-drawn vectors (theme), never
/// emoji or font glyphs. Widths are measured with real
/// font metrics; narrow cells use a compact font/pad.
pub fn draw_corner_bubbles(
    ui: &Ui,
    rect: Rect,
    badge: (Option<i32>, Option<usize>, bool),
    pal: &Palette,
) {
    let (dir, rank_text, rank_tier) =
        hyperliquid_terminal::model::rank_bubble(badge.0);
    let flame = hyperliquid_terminal::model::flame_bubble(badge.1, badge.2);
    let compact = rect.width() < 170.0;
    let font = if compact { 9.5 } else { 10.5 };
    let pad = if compact { 5.5 } else { 7.0 };
    let icon_slot = 10.0;
    let icon_gap = 3.0;
    let measure = |text: &str| -> f32 {
        ui.ctx().fonts(|f| {
            f.layout_no_wrap(text.to_string(), egui::FontId::proportional(font), pal.text)
                .size()
                .x
        })
    };
    let tier_col = |tier: hyperliquid_terminal::model::PillTier| match tier {
        hyperliquid_terminal::model::PillTier::Up => pal.up,
        hyperliquid_terminal::model::PillTier::Down => pal.down,
        hyperliquid_terminal::model::PillTier::Accent => pal.accent,
        hyperliquid_terminal::model::PillTier::Text => pal.text,
        hyperliquid_terminal::model::PillTier::Muted => pal.muted,
    };
    // (has icon, text, tier) left-to-right: rank, flame.
    let mut items: Vec<(bool, String, hyperliquid_terminal::model::PillTier)> =
        vec![(dir.is_some(), rank_text, rank_tier)];
    if let Some((text, tier)) = &flame {
        items.push((true, text.clone(), *tier));
    }
    let widths: Vec<f32> = items
        .iter()
        .map(|(icon, text, _)| {
            pad * 2.0
                + if *icon { icon_slot + icon_gap } else { 0.0 }
                + measure(text)
        })
        .collect();
    let rects = hyperliquid_terminal::model::corner_bubble_rects(
        rect.left(),
        rect.top(),
        rect.width(),
        &widths,
    );
    // Painter clipped to the bubble row's neighbourhood
    // (the row straddles the frame, so the cell clip would
    // cut the floating half off).
    let clip = Rect::from_min_max(
        Pos2::new(rect.left(), rect.top() - 12.0),
        Pos2::new(rect.right() + 8.0, rect.top() + 12.0),
    );
    let painter = ui.painter_at(clip);
    for (i, (x, y, w, h)) in rects.iter().enumerate() {
        let bubble = Rect::from_min_size(Pos2::new(*x, *y), Vec2::new(*w, *h));
        // Soft shadow, offset down only: the bubble lifts
        // off the frame without darkening the cell above.
        for (dy, alpha) in [(2.5f32, 46u8), (1.2, 70)] {
            painter.rect_filled(
                bubble.translate(Vec2::new(0.0, dy)),
                8.0,
                Color32::from_rgba_unmultiplied(0, 0, 0, if pal.dark { alpha } else { alpha / 2 }),
            );
        }
        painter.rect(
            bubble,
            8.0,
            pal.raised_bg,
            Stroke::new(1.0_f32, pal.border),
            egui::StrokeKind::Inside,
        );
        let (icon, text, tier) = &items[i];
        let mut cx = bubble.left() + pad;
        if *icon {
            let center = Pos2::new(cx + icon_slot / 2.0, bubble.center().y);
            if i == 0 {
                if let Some(up) = dir {
                    crate::theme::draw_rank_triangle(
                        &painter, center, up, tier_col(*tier));
                }
            } else {
                crate::theme::draw_flame(&painter, center, pal.dark);
            }
            cx += icon_slot + icon_gap;
        }
        painter.text(
            Pos2::new(cx, bubble.center().y),
            egui::Align2::LEFT_CENTER,
            text,
            egui::FontId::proportional(font),
            tier_col(*tier),
        );
    }
}
