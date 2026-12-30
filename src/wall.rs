//! Wall View cell: rank, coin, price, window % (points×TF), 24h % small,
//! line chart and volume bars at the bottom.

use crate::anim;
use crate::chart;
use crate::i18n::T;
use crate::theme::Palette;
use egui::{Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use hyperliquid_terminal::model::{
    fmt_pct, fmt_price, fmt_usd, fmt_vol_share, rank_label, vol_share_pct,
    wall_badge_visible, wall_bubble_compact, wall_vol_tier, window_change_pct, Candle,
    Market, PillTier, WallVolTier,
};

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


/// Draw one wall cell inside `rect`. Hover is preview
/// only (2.10.37): surface lift + crosshair pill, never
/// selection. Single click selects, double click opens
/// the K-line (2.10.31); right-click menu: Open on
/// Hyperliquid / watchlist / Open Data / copy coin name.
pub fn draw_cell(
    ui: &mut Ui,
    rect: Rect,
    slot: usize,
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
    move_1m: f32, // 1m price move % (ticker signal)
    vol_total: f64, // combined-universe 24h volume total
    // (share denominator; 0 = not loaded, share dashes)
    badge_delta: Option<i32>, // rank move vs long-window
    // baseline (~24h, 2.10.43; None = no baseline yet)
    badge_selected: bool,
    badge_triggered: bool,
    // Skeleton status (2.10.50): faint queue / 429
    // label while the cell has no candles yet; None
    // once data is in. Never the old big loading text.
    load_label: Option<&str>,
    // Violent-move shake amplitude (2.10.51): 0 = still.
    // Content inside the frame shakes; the frame, glow
    // and hit rect stay exactly on the cell rect.
    shake_amp: f32,
    // Light ripple (2.10.53 tier, 2.10.54 cell pulse):
    // (up, age secs, strength) when this cell's 1m
    // violent move fired the light pulse. Own cell
    // frame + fill only, never spreads to neighbours,
    // drawn over the cell background under every number
    // and the chart; the 1m% text, anomaly glow frame
    // and shake are unchanged.
    light_ripple: Option<(bool, f32, f64)>,
) -> (CellAction, Option<i64>, bool) {
    let resp = ui.allocate_rect(rect, Sense::click());
    let painter = ui.painter_at(rect);
    // 2.9.45: hover lifts the surface one step (cell ->
    // raised) with an accent frame exactly on the rect;
    // no drop shadow (one flat surface ladder everywhere).
    // Hover lift eases (2.10.19): surface, frame colour and
    // frame width all travel together over 140ms; the frame
    // stays exactly on the cell rect throughout.
    // Hover preview pin for shots (HLTERMINAL_CROSSHAIR=1
    // pins the hover state on the #3 cell: surface lift +
    // crosshair pill, labelled synthetic in reports).
    let preview_pin = slot == 2
        && std::env::var("HLTERMINAL_CROSSHAIR").as_deref() == Ok("1");
    let ht = anim::hover_t(
        ui.ctx(), resp.id.with("cell-hover"), resp.hovered() || preview_pin);
    // Hover is preview only (2.10.37): the surface lifts
    // one step, but no accent frame follows the hovered
    // cell -- the selection frame stays on the selected
    // cell (drawn by wall_ui, input-timed per 2.10.24).
    painter.rect(
        rect,
        8.0,
        anim::blend(pal.cell_bg, pal.raised_bg, ht),
        Stroke::new(1.0_f32, pal.hairline),
        egui::StrokeKind::Inside,
    );
    if let Some((up, age, strength)) = light_ripple {
        let col = if up { pal.up } else { pal.down };
        crate::anim::ripple_cell_glow(
            &painter,
            rect,
            age,
            col,
            hyperliquid_terminal::model::RippleTier::Light,
            strength,
            0,
        );
        ui.ctx().request_repaint();
    }
    let shake = crate::anim::shake_offset(
        ui.ctx().input(|i| i.time),
        shake_amp,
        slot as f32 * 1.37,
    );
    if shake_amp > 0.0 {
        ui.ctx().request_repaint();
    }
    let inner = rect.shrink(8.0).translate(shake);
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

    let ctx = ui.ctx().clone();
    let measure = move |text: &str, size: f32| -> f32 {
        ctx.fonts(|f| {
            f.layout_no_wrap(text.to_string(), egui::FontId::proportional(size), pal.text)
                .size()
                .x
        })
    };
    let gap = 6.0 * sc.clamp(0.7, 1.4);

    // Header row: #rank COIN [xyz]   60×15m +0.88% (full width)
    let rank_text = rank_label(rank);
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

    // Price row (2.10.41, Yip: "在價錢% +- 隔壁右邊
    // 直接 vol $ %"): $153.0  24h +10.12%  vol $1.23B ·
    // 18.4%  [1m +0.42%] -- the 24h volume USD + HL share
    // sits directly right of the 24h % on the SAME line;
    // the separate vol row under the price (2.10.40) is
    // gone and the chart reclaims its height below.
    // Amount = coin 24h notional volume USD (fmt_usd);
    // share = coin / combined Crypto+xyz universe total
    // (same denominator as the combined rank, zero extra
    // fetch), "<0.1%" under 0.1, honest dash while the
    // total is unloaded. Measured tiers shed decoration
    // before data (Full "vol $1.23B · 18.4%" -> Compact
    // "$1.23B · 18.4%" -> Tight "$1.23B 18.4%"), then the
    // row font shrinks, then the 24h label sheds (value
    // stays) -- never truncated, never over coin/window%
    // (header row above) or price/24h%. The 1m % warning
    // text + anomaly glow frame stay (2.10.37), after vol
    // so vol is directly beside the 24h %. Pure text: no
    // hover/click of its own.
    let price_text = fmt_price(market.price);
    let ch24_text = format!("24h {}", fmt_pct(ch24));
    let ch24_bare = fmt_pct(ch24);
    let vol_amount = fmt_usd(market.day_volume);
    let vol_share = vol_share_pct(market.day_volume, vol_total)
        .map(fmt_vol_share)
        .unwrap_or_else(|| "\u{2014}".to_string());
    let anomaly = move_1m.abs() >= hyperliquid_terminal::model::ANOMALY_MOVE_PCT;
    let m1_text = if anomaly && inner.width() >= 190.0 {
        Some(format!("1m {:+.2}%", move_1m))
    } else {
        None
    };
    let seg_gap = (gap * 0.75).max(3.5);
    // Width of the vol segment at a font size, per tier.
    let vol_widths = |font: f32| -> (f32, f32, f32) {
        let label = measure(texts.vol_inline, font) + 3.0;
        let amount = measure(&vol_amount, font);
        let dot = 3.0 + measure("\u{00b7}", font) + 3.0;
        let share = measure(&vol_share, font);
        (
            label + amount + dot + share,
            amount + dot + share,
            amount + 4.0 + share,
        )
    };
    // Attempts: (24h label shown, 1m shown, font factor).
    // Fullest vol tier at each attempt via wall_vol_tier.
    let mut attempts: Vec<(bool, bool, f32)> = Vec::new();
    for f in [1.0f32, 0.95, 0.9, 0.85, 0.8, 0.75] {
        attempts.push((true, true, f));
    }
    for f in [0.85f32, 0.8, 0.75, 0.7] {
        attempts.push((false, true, f));
    }
    attempts.push((false, false, 0.7));
    let mut row2: Option<(bool, bool, f32, WallVolTier)> = None;
    for (label24, show_m1, f) in attempts {
        let small = (11.0 * sc * f).clamp(8.0, 13.0);
        let mut need = measure(&price_text, 16.0 * sc * f) + seg_gap;
        need += measure(if label24 { &ch24_text } else { &ch24_bare }, small)
            + seg_gap;
        if show_m1 {
            if let Some(m1) = &m1_text {
                need += measure(m1, small) + seg_gap;
            }
        }
        let (full_w, compact_w, tight_w) = vol_widths(small);
        if let Some(tier) =
            wall_vol_tier(inner.width() - need, full_w, compact_w, tight_w)
        {
            row2 = Some((label24, show_m1, f, tier));
            break;
        }
    }
    // Last resort (extremely narrow): smallest font, Tight
    // vol, bare 24h % -- still measured, still one line.
    let (label24, show_m1, f2, vol_tier) =
        row2.unwrap_or((false, false, 0.7, WallVolTier::Tight));
    let small = (11.0 * sc * f2).clamp(8.0, 13.0);
    let cy2 = inner.top() + head_h * 1.5;
    let mut x = inner.left();
    let seg = |x: &mut f32, text: &str, size: f32, col: Color32| {
        painter.text(
            Pos2::new(*x, cy2),
            egui::Align2::LEFT_CENTER,
            text,
            egui::FontId::proportional(size),
            col,
        );
        *x += measure(text, size);
    };
    seg(&mut x, &price_text, 16.0 * sc * f2, pal.text);
    x += seg_gap;
    seg(
        &mut x,
        if label24 { &ch24_text } else { &ch24_bare },
        small,
        ch24_col,
    );
    x += seg_gap;
    // Vol $ + share, directly right of the 24h %.
    if vol_tier == WallVolTier::Full {
        seg(&mut x, texts.vol_inline, small, pal.faint);
        x += 3.0;
    }
    seg(&mut x, &vol_amount, small, pal.text);
    if vol_tier == WallVolTier::Tight {
        x += 4.0;
    } else {
        x += 3.0;
        seg(&mut x, "\u{00b7}", small, pal.muted);
        x += 3.0;
    }
    seg(&mut x, &vol_share, small, pal.text);
    if show_m1 {
        if let Some(m1) = &m1_text {
            x += seg_gap;
            seg(
                &mut x,
                m1,
                small,
                if move_1m >= 0.0 { pal.up } else { pal.down },
            );
        }
    }
    let _ = x;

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
            if preview_pin {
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
        // Silent skeleton (2.10.49, user: 「不想看見」
        // 載入緊…): no loading text in Wall cells. The
        // header already shows the real coin/price from
        // meta or cache; the chart area stays a quiet
        // empty frame -- faint grid lines only, no
        // animation, no fake data -- until candles land
        // (cache paints instantly when present).
        let painter = ui.painter_at(chart_rect);
        let grid = egui::Color32::from_rgba_unmultiplied(
            pal.muted.r(), pal.muted.g(), pal.muted.b(), 36,
        );
        for frac in [0.25f32, 0.5, 0.75] {
            let y = chart_rect.top() + chart_rect.height() * frac;
            painter.line_segment(
                [
                    Pos2::new(chart_rect.left(), y),
                    Pos2::new(chart_rect.right(), y),
                ],
                egui::Stroke::new(1.0_f32, grid),
            );
        }
        let base = egui::Color32::from_rgba_unmultiplied(
            pal.muted.r(), pal.muted.g(), pal.muted.b(), 64,
        );
        painter.line_segment(
            [
                Pos2::new(chart_rect.left(), chart_rect.bottom() - 1.0),
                Pos2::new(chart_rect.right(), chart_rect.bottom() - 1.0),
            ],
            egui::Stroke::new(1.0_f32, base),
        );
        if let Some(label) = load_label {
            painter.text(
                chart_rect.center(),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(10.5 * sc.max(0.85)),
                pal.faint,
            );
        }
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
    if move_1m.abs() >= hyperliquid_terminal::model::ANOMALY_MOVE_PCT {
        let col = if move_1m >= 0.0 { pal.up } else { pal.down };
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
    let force_menu = slot == 1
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
    // Bubble gate (2.10.40): hover is pure preview --
    // showing the bubble never selects or moves focus.
    let show_bubble = wall_badge_visible(
        resp.hovered() || preview_pin,
        badge_selected,
        badge_triggered,
        badge_delta,
    );
    (action, hover_ts, show_bubble)
}

/// Floating rank-change bubble (2.10.40, window fixed
/// 2.10.43): one pill straddling the cell's top frame
/// at the top-right corner -- podium triangle + window
/// label ("24h", or true younger age while the rank
/// history builds) + places moved vs that baseline
/// (compact on narrow cells: icon + places) --
/// drawn AFTER the whole grid + selection cursor so it
/// floats over the frame line with a soft drop shadow.
/// Radius 8 (app frame radius, half the 16px height, so
/// a full pill); geometry from model::corner_bubble_rect
/// (half above the cell filling the 8px grid gap, right
/// edge overhanging 4 into the gap, never covering the
/// cell above, the neighbour, or the header row). The
/// icon is hand-drawn vector (theme::draw_rank_triangle),
/// never an emoji or font glyph. Widths are measured
/// with real font metrics; the tier is chosen by
/// model::wall_bubble_compact, never truncated.
pub fn draw_rank_bubble(ui: &Ui, rect: Rect, delta: Option<i32>, window_label: &str, age_secs: f32, pal: &Palette) {
    let compact_font = rect.width() < 170.0;
    let font = if compact_font { 9.5 } else { 10.5 };
    let pad = if compact_font { 5.5 } else { 7.0 };
    let icon_slot = 10.0;
    let icon_gap = 3.0;
    let seg_gap = 3.0;
    let measure = |text: &str| -> f32 {
        ui.ctx().fonts(|f| {
            f.layout_no_wrap(text.to_string(), egui::FontId::proportional(font), pal.text)
                .size()
                .x
        })
    };
    let width_of = |compact: bool| -> f32 {
        let (dir, label, value, _) =
            hyperliquid_terminal::model::rank_bubble(delta, compact, window_label);
        pad * 2.0
            + if dir.is_some() { icon_slot + icon_gap } else { 0.0 }
            + label.as_deref().map(|l| measure(l) + seg_gap).unwrap_or(0.0)
            + measure(&value)
    };
    let compact = wall_bubble_compact(rect.width(), width_of(false));
    let (dir, label, value, tier) =
        hyperliquid_terminal::model::rank_bubble(delta, compact, window_label);
    let width = width_of(compact);
    let (x, y, w, h) = hyperliquid_terminal::model::corner_bubble_rect(
        rect.left(),
        rect.top(),
        rect.width(),
        width,
    );
    // Spring arrival (2.10.50): a freshly triggered
    // bubble pops from 85% on anim::spring_pop (damping
    // 26, ~3% overshoot); settled bubbles (age large)
    // are exactly full size, geometry unchanged.
    let pop = 0.85 + 0.15 * crate::anim::spring_pop(age_secs);
    let bubble = Rect::from_center_size(
        Pos2::new(x + w / 2.0, y + h / 2.0),
        Vec2::new(w * pop, h * pop),
    );
    // Painter clipped to the bubble's neighbourhood (the
    // bubble straddles the frame, so the cell clip would
    // cut the floating half off).
    let clip = Rect::from_min_max(
        Pos2::new(rect.left(), rect.top() - 12.0),
        Pos2::new(rect.right() + 8.0, rect.top() + 12.0),
    );
    let painter = ui.painter_at(clip);
    // Soft shadow, offset down only: the bubble lifts off
    // the frame without darkening the cell above.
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
    let tier_col = match tier {
        PillTier::Up => pal.up,
        PillTier::Down => pal.down,
        PillTier::Muted => pal.muted,
    };
    let mut cx = bubble.left() + pad;
    if let Some(up) = dir {
        let center = Pos2::new(cx + icon_slot / 2.0, bubble.center().y);
        crate::theme::draw_rank_triangle(&painter, center, up, tier_col);
        cx += icon_slot + icon_gap;
    }
    if let Some(label) = &label {
        painter.text(
            Pos2::new(cx, bubble.center().y),
            egui::Align2::LEFT_CENTER,
            label.as_str(),
            egui::FontId::proportional(font),
            pal.faint,
        );
        cx += measure(label.as_str()) + seg_gap;
    }
    painter.text(
        Pos2::new(cx, bubble.center().y),
        egui::Align2::LEFT_CENTER,
        &value,
        egui::FontId::proportional(font),
        tier_col,
    );
}
