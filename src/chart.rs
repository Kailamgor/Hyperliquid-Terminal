//! Self-written candle / line renderer on egui's painter (wgpu GPU backend).
//! Both chart types have a volume pane at the bottom.
//!
//! Rendering is batched: volume bars, candle bodies+wicks and polylines are
//! each built as ONE egui::Mesh (vertices+indices) instead of one Shape per
//! bar/candle, so a 20-cell wall submits ~40 shapes instead of ~1,200.
//! Interaction logic (crosshair snap-to-candle, cursor-centred zoom,
//! clamped drag pan, double-click reset, in-bounds tooltip) follows common
//! open-source chart UX patterns, implemented here from scratch.

use crate::theme::Palette;
use egui::{Color32, Mesh, Pos2, Rect, Sense, Shape, Stroke, Ui};
use hyperliquid_terminal::model::Candle;

/// Zoom/pan state for the focus chart: visible candle count + right offset.
#[derive(Clone, Copy)]
pub struct ViewState {
    pub visible: usize, // 0 = all
    pub offset: usize,  // candles hidden at the right edge
}

/// Default Single Chart view: most recent ~100 candles of the loaded
/// window (300 in candle mode), zoom out to see the rest.
pub const FOCUS_DEFAULT_VISIBLE: usize = 100;
/// Candles fetched on demand when candle mode is switched on.
pub const FOCUS_CANDLES: usize = 300;

impl Default for ViewState {
    fn default() -> Self {
        ViewState { visible: FOCUS_DEFAULT_VISIBLE, offset: 0 }
    }
}

/// Visible [start, end) range for `total` loaded candles under `view`.
pub fn visible_range(total: usize, view: &ViewState) -> (usize, usize) {
    if total == 0 {
        return (0, 0);
    }
    let visible = if view.visible == 0 { total } else { view.visible.min(total) };
    let end = total - view.offset.min(total.saturating_sub(visible));
    (end.saturating_sub(visible), end)
}

fn price_range(candles: &[Candle]) -> (f64, f64) {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for c in candles {
        lo = lo.min(c.low);
        hi = hi.max(c.high);
    }
    if !lo.is_finite() || hi <= lo {
        return (0.0, 1.0);
    }
    let pad = (hi - lo) * 0.06;
    (lo - pad, hi + pad)
}

/// Append an axis-aligned quad to a mesh (2 triangles, 4 vertices).
fn push_quad(mesh: &mut Mesh, rect: Rect, color: Color32) {
    let i = mesh.vertices.len() as u32;
    for p in [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()] {
        mesh.vertices.push(egui::epaint::Vertex { pos: p, uv: Pos2::ZERO, color });
    }
    mesh.indices.extend_from_slice(&[i, i + 1, i + 2, i, i + 2, i + 3]);
}

/// Thick polyline as a triangle-strip mesh (one quad per segment).
fn polyline_mesh(pts: &[Pos2], width: f32, color: Color32) -> Mesh {
    let mut mesh = Mesh::default();
    mesh.vertices.reserve(pts.len() * 2);
    let half = width / 2.0;
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let d = b - a;
        let len = d.length().max(0.001);
        let n = egui::vec2(-d.y / len, d.x / len) * half;
        let i = mesh.vertices.len() as u32;
        for p in [a + n, a - n, b - n, b + n] {
            mesh.vertices.push(egui::epaint::Vertex { pos: p, uv: Pos2::ZERO, color });
        }
        mesh.indices.extend_from_slice(&[i, i + 1, i + 2, i, i + 2, i + 3]);
    }
    mesh
}

/// Volume bars in `rect` — red/green following each candle
/// (close >= open green, else red; same hues as the candles,
/// alpha scales with bar size so big bars read stronger).
/// One mesh total.
pub fn draw_volume(ui: &Ui, rect: Rect, candles: &[Candle], pal: &Palette, mode: hyperliquid_terminal::settings::VolumeColor) {
    if candles.is_empty() || rect.height() < 4.0 {
        return;
    }
    let max_v = candles.iter().map(|c| c.volume).fold(0.0f64, f64::max);
    if max_v <= 0.0 {
        return;
    }
    let step = rect.width() / candles.len() as f32;
    let bw = (step * 0.7).max(1.0);
    let mut mesh = Mesh::default();
    mesh.vertices.reserve(candles.len() * 4);
    mesh.indices.reserve(candles.len() * 6);
    for (i, c) in candles.iter().enumerate() {
        let x = rect.left() + step * (i as f32 + 0.5);
        // Sqrt scaling (2.9.47): height =
        // sqrt(volume / window max) x 1000, normalised to
        // the pane -- small bars stay visible next to spikes.
        let frac = (c.volume / max_v) as f32;
        let h = frac.sqrt() * rect.height();
        let alpha = (80.0 + 150.0 * frac.sqrt()) as u8; // 80..=230
        let up = c.close >= c.open;
        let base = match mode {
            hyperliquid_terminal::settings::VolumeColor::RedGreen => if up { pal.up } else { pal.down },
            hyperliquid_terminal::settings::VolumeColor::RedBlue => {
                if up { Color32::from_rgb(64, 140, 255) } else { pal.down }
            }
            hyperliquid_terminal::settings::VolumeColor::Theme => pal.accent,
        };
        let col = Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), alpha);
        push_quad(
            &mut mesh,
            Rect::from_min_max(
                Pos2::new(x - bw / 2.0, rect.bottom() - h),
                Pos2::new(x + bw / 2.0, rect.bottom()),
            ),
            col,
        );
    }
    ui.painter_at(rect).add(Shape::mesh(mesh));
}

/// Small wall-cell line chart with volume bars at the bottom (2 meshes).
/// Mini candles for ticker hover card (2.10.12).
pub fn draw_mini_candles(painter: &egui::Painter, rect: Rect, candles: &[Candle], pal: &Palette) {
    if candles.len() < 2 { return; }
    let hi = candles.iter().map(|c| c.high).fold(f64::MIN, f64::max);
    let lo = candles.iter().map(|c| c.low).fold(f64::MAX, f64::min);
    if !(hi > lo) { return; }
    // Caller passes the card's Foreground painter (2.10.14):
    // drawing on the base ui layer put candles UNDER the
    // opaque card fill, so the hover card showed no candles.
    let p = painter.with_clip_rect(rect);
    let step = rect.width() / candles.len() as f32;
    let y = |v: f64| rect.bottom() - ((v - lo) / (hi - lo)) as f32 * rect.height();
    for (i, c) in candles.iter().enumerate() {
        let cx = rect.left() + step * (i as f32 + 0.5);
        let col = if c.close >= c.open { pal.up } else { pal.down };
        p.line_segment([Pos2::new(cx, y(c.high)), Pos2::new(cx, y(c.low))],
            Stroke::new(1.0_f32, col));
        let (yt, yb) = (y(c.open.max(c.close)), y(c.open.min(c.close)));
        let body = Rect::from_min_max(
            Pos2::new(cx - step * 0.32, yt),
            Pos2::new(cx + step * 0.32, yb.max(yt + 1.0)));
        p.rect_filled(body, 0.0, col);
    }
}

pub fn draw_mini(ui: &mut Ui, rect: Rect, candles: &[Candle], show_volume: bool, pal: &Palette, mode: hyperliquid_terminal::settings::VolumeColor) {
    if candles.len() < 2 {
        return;
    }
    let vol_h = if show_volume { rect.height() * 0.20 } else { 0.0 };
    let line_rect = Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.bottom() - vol_h));
    let (lo, hi) = price_range(candles);
    let up = candles.last().unwrap().close >= candles.first().unwrap().open;
    let col = if up { pal.up } else { pal.down };
    let n = candles.len();
    let mut pts: Vec<Pos2> = Vec::with_capacity(n);
    for (i, c) in candles.iter().enumerate() {
        let x = line_rect.left() + line_rect.width() * i as f32 / (n - 1) as f32;
        let y = line_rect.bottom() - ((c.close - lo) / (hi - lo)) as f32 * line_rect.height();
        pts.push(Pos2::new(x, y));
    }
    ui.painter_at(rect).add(Shape::mesh(polyline_mesh(&pts, 1.8, col)));
    if show_volume {
        let vol_rect = Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - vol_h), rect.max);
        draw_volume(ui, vol_rect, candles, pal, mode);
    }
}


/// Synchronised crosshair + time/price pill (2.10.8).
/// One drawing point for every mini chart (Wall cells, Dock
/// 1/4/8, List / picker sparklines): hovering one chart
/// returns that candle's timestamp; the caller stores it as
/// the app-wide sync time and every other chart draws the
/// same-time vertical dashed line, close dot and pill with
/// its own close. Direct hover also draws the horizontal
/// dashed line at the mouse; synced charts draw it at the
/// close. Returns Some(ts) only for the directly hovered
/// chart, so the caller can update / clear the sync time.
#[allow(clippy::too_many_arguments)]
pub fn draw_crosshair_pill(
    ui: &Ui,
    rect: Rect,
    candles: &[Candle],
    show_volume: bool,
    pal: &Palette,
    tf: &str,
    tz_min: Option<i32>,
    direct_pos: Option<Pos2>,
    sync_ts: Option<i64>,
    font_pt: f32,
    time_only: bool,
) -> Option<i64> {
    if candles.len() < 2 || rect.width() < 24.0 || rect.height() < 18.0 {
        return None;
    }
    let n = candles.len();
    let direct_idx = direct_pos
        .filter(|pos| rect.contains(*pos))
        .map(|pos| {
            let u = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            (u * (n - 1) as f32).round() as usize
        });
    let sync_idx = sync_ts.and_then(|ts| {
        // Nearest candle to the sync time; only show it when
        // that candle really is the synced bar (within half a
        // bar step), never clamp an out-of-window time onto
        // the edge candle and label it with a different time.
        let pos = candles.partition_point(|c| c.ts < ts);
        let cand = [pos.checked_sub(1), (pos < n).then_some(pos)]
            .into_iter()
            .flatten()
            .min_by_key(|&i| (candles[i].ts - ts).abs())?;
        let step = (candles[n - 1].ts - candles[0].ts).abs() / (n - 1) as i64;
        ((candles[cand].ts - ts).abs() * 2 <= step.max(1)).then_some(cand)
    });
    let idx = direct_idx.or(sync_idx)?;
    let c = &candles[idx];
    let x = rect.left() + rect.width() * idx as f32 / (n - 1) as f32;
    let vol_h = if show_volume { rect.height() * 0.20 } else { 0.0 };
    let line_bottom = rect.bottom() - vol_h;
    let (lo, hi) = price_range(candles);
    let y = if hi > lo {
        line_bottom - ((c.close - lo) / (hi - lo)) as f32 * (line_bottom - rect.top())
    } else {
        rect.center().y
    };
    let painter = ui.painter_at(rect);
    let line_col = Color32::from_rgba_unmultiplied(
        pal.muted.r(), pal.muted.g(), pal.muted.b(), 190);
    crate::anim::dashed_line(&painter,
        Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom()), line_col);
    // Vertical only (2.10.9): no horizontal dashed line.
    painter.circle_filled(Pos2::new(x, y), 3.0, pal.accent);
    painter.circle_stroke(Pos2::new(x, y), 3.0, Stroke::new(1.0_f32, pal.bg));
    // Time + close pill at the chart bottom, clamped inside
    // the chart; font shrinks so narrow sparklines still fit
    // the whole label without truncation.
    let span_ms = candles[n - 1].ts - candles[0].ts;
    let fmt = if tf == "1d" { "%m-%d" }
        else if span_ms >= 2 * 24 * 3600 * 1000 { "%m-%d %H:%M" }
        else { "%H:%M" };
    // List sparkline pill shows time only (2.10.9):
    // narrow row, price already in its own column —
    // a short pill occludes far less of the line.
    let label = if time_only {
        crate::fmt_ts_tz(c.ts, tz_min, fmt)
    } else {
        format!("{}  {}",
            crate::fmt_ts_tz(c.ts, tz_min, fmt),
            hyperliquid_terminal::model::fmt_price(c.close))
    };
    let mut pt = font_pt;
    let mut tw = ui.fonts(|f| f.layout_no_wrap(
        label.clone(), egui::FontId::proportional(pt), pal.text).size().x) + 14.0;
    while tw > rect.width() - 4.0 && pt > 8.0 {
        pt *= 0.9;
        tw = ui.fonts(|f| f.layout_no_wrap(
            label.clone(), egui::FontId::proportional(pt), pal.text).size().x) + 14.0;
    }
    let th = (pt + 7.0).min(rect.height() - 4.0).max(14.0);
    let px = (x - tw / 2.0).clamp(
        rect.left() + 2.0,
        (rect.right() - tw - 2.0).max(rect.left() + 2.0));
    let py = (rect.bottom() - th - 2.0).max(rect.top() + 2.0);
    let pill = Rect::from_min_size(Pos2::new(px, py), egui::vec2(tw, th));
    painter.rect(pill, 6.0, pal.raised_bg,
        Stroke::new(1.0_f32, pal.accent), egui::StrokeKind::Inside);
    painter.text(pill.center(), egui::Align2::CENTER_CENTER,
        label, egui::FontId::proportional(pt), pal.text);
    direct_idx.map(|_| c.ts)
}

/// Focus chart: pure candles (2.6, line mode removed — mini
/// exchange K-line), volume pane, crosshair snapped to the nearest
/// candle with an in-bounds OHLCV tooltip, clamped drag pan,
/// double-click resets the shown count. The wheel is handled by
/// the caller (shown candle count 60..=180, ±1 per notch).
/// Returns hovered candle index if any.
pub fn draw_focus(
    ui: &mut Ui,
    rect: Rect,
    candles: &[Candle],
    show_volume: bool,
    pal: &Palette,
    mode: hyperliquid_terminal::settings::VolumeColor,
    view: &mut ViewState,
    sync_ts: Option<i64>,
    tf: &str,
    tz_min: Option<i32>,
) -> (Option<usize>, Option<i64>) {
    if candles.len() < 2 {
        return (None, None);
    }
    let resp = ui.allocate_rect(rect, Sense::click_and_drag());
    let total = candles.len();
    let mut visible = if view.visible == 0 { total } else { view.visible.min(total) };
    // double-click resets zoom/pan
    if resp.double_clicked() {
        *view = ViewState::default();
        visible = view.visible.min(total);
    }
    // Wheel (shown-count 60..=180) is applied by the caller before
    // drawing; drag pans here.
    // drag pan, clamped so the chart can never be dragged away
    if resp.dragged() {
        let dx = resp.drag_delta().x;
        let step = rect.width() / visible as f32;
        let shift = (dx / step) as i64;
        let max_off = total.saturating_sub(visible);
        view.offset = (view.offset as i64 + shift).clamp(0, max_off as i64) as usize;
    }
    let end = total - view.offset.min(total.saturating_sub(visible));
    let start = end.saturating_sub(visible);
    let slice = &candles[start..end];
    if slice.len() < 2 {
        return (None, None);
    }

    let vol_h = if show_volume { rect.height() * 0.18 } else { 0.0 };
    let price_rect = Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.bottom() - vol_h));
    let (lo, hi) = price_range(slice);
    let painter = ui.painter_at(rect);
    let n = slice.len();
    let step = price_rect.width() / n as f32;
    let x_at = |i: usize| price_rect.left() + step * (i as f32 + 0.5);
    let y_at = |p: f64| price_rect.bottom() - ((p - lo) / (hi - lo)) as f32 * price_rect.height();
    // gridlines + price labels
    for k in 0..=4 {
        let p = lo + (hi - lo) * k as f64 / 4.0;
        let y = y_at(p);
        painter.line_segment(
            [Pos2::new(price_rect.left(), y), Pos2::new(price_rect.right(), y)],
            Stroke::new(0.5_f32, pal.hairline),
        );
        painter.text(
            Pos2::new(price_rect.right() - 4.0, y.clamp(price_rect.top() + 8.0, price_rect.bottom() - 8.0)),
            egui::Align2::RIGHT_CENTER,
            hyperliquid_terminal::model::fmt_price(p),
            egui::FontId::proportional(11.0),
            pal.muted,
        );
    }
    {
        // bodies + wicks in ONE mesh
        let bw = (step * 0.65).max(1.0);
        let mut mesh = Mesh::default();
        mesh.vertices.reserve(n * 8);
        mesh.indices.reserve(n * 12);
        for (i, c) in slice.iter().enumerate() {
            // Every candle state uses the same red/green hue: body and
            // wick share `col`; the still-forming last candle is the
            // same hue at reduced alpha, never a different colour.
            let base = if c.close >= c.open { pal.up } else { pal.down };
            let forming = start + i + 1 == total;
            let col = if forming {
                Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), 190)
            } else {
                base
            };
            let x = x_at(i);
            // wick as a 1px quad
            push_quad(
                &mut mesh,
                Rect::from_min_max(Pos2::new(x - 0.5, y_at(c.high)), Pos2::new(x + 0.5, y_at(c.low))),
                col,
            );
            let (yt, yb) = (y_at(c.open.max(c.close)), y_at(c.open.min(c.close)));
            push_quad(
                &mut mesh,
                Rect::from_min_max(Pos2::new(x - bw / 2.0, yt), Pos2::new(x + bw / 2.0, yb.max(yt + 1.0))),
                col,
            );
        }
        painter.add(Shape::mesh(mesh));
    }
    if show_volume {
        let vol_rect = Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - vol_h), rect.max);
        draw_volume(ui, vol_rect, slice, pal, mode);
    }
    // crosshair snapped to nearest candle + tooltip kept inside the chart
    let mut hovered = None;
    if let Some(pos) = resp.hover_pos() {
        if rect.contains(pos) {
            let idx = (((pos.x - price_rect.left()) / step).floor() as i64).clamp(0, n as i64 - 1) as usize;
            hovered = Some(start + idx);
            let x = x_at(idx);
            {
                // Hover only outlines the candle; its red/green fill
                // stays exactly as drawn (no hover recolour).
                let c = &slice[idx];
                let bw = (step * 0.65).max(1.0);
                let hl = Rect::from_min_max(
                    Pos2::new(x - bw / 2.0 - 1.5, y_at(c.high) - 1.5),
                    Pos2::new(x + bw / 2.0 + 1.5, y_at(c.low) + 1.5),
                );
                painter.rect_stroke(hl, 8.0, Stroke::new(1.0_f32, pal.text), egui::StrokeKind::Outside);
            }
            let line_col = Color32::from_rgba_unmultiplied(
                pal.muted.r(), pal.muted.g(), pal.muted.b(), 190);
            crate::anim::dashed_line(&painter,
                Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom()), line_col);
            // OHLCV tooltip following the cursor, clamped
            // in-bounds. While panning (2.10.18) the big
            // tooltip steps aside for the small drag label
            // below -- same following-the-hand idea as the
            // slider knob label, one drawing point.
            let c = &slice[idx];
            if !resp.dragged() {
            let when = chrono::DateTime::from_timestamp_millis(c.ts)
                .map(|d| d.with_timezone(&chrono::Local).format("%m-%d %H:%M").to_string())
                .unwrap_or_default();
            let lines = [
                when,
                format!("O {}  H {}", hyperliquid_terminal::model::fmt_price(c.open), hyperliquid_terminal::model::fmt_price(c.high)),
                format!("L {}  C {}", hyperliquid_terminal::model::fmt_price(c.low), hyperliquid_terminal::model::fmt_price(c.close)),
                format!("Vol {:.2}", c.volume),
            ];
            let font = egui::FontId::proportional(11.0);
            let tw = 168.0;
            let th = 66.0;
            let mut tx = pos.x + 14.0;
            if tx + tw > rect.right() {
                tx = pos.x - tw - 14.0;
            }
            let ty = (pos.y + 12.0).min(rect.bottom() - th - 4.0).max(rect.top() + 4.0);
            let tip = Rect::from_min_size(Pos2::new(tx, ty), egui::vec2(tw, th));
            painter.rect(tip, 8.0, pal.raised_bg, Stroke::new(1.0_f32, pal.border), egui::StrokeKind::Inside);
            for (i, line) in lines.iter().enumerate() {
                painter.text(
                    Pos2::new(tip.left() + 8.0, tip.top() + 12.0 + i as f32 * 15.0),
                    egui::Align2::LEFT_CENTER,
                    line,
                    font.clone(),
                    pal.text,
                );
            }
            } else {
                // Drag label (2.10.18): small bubble follows
                // the pointer with the snapped candle's
                // time + close, clamped inside the chart.
                let span_ms = slice[slice.len() - 1].ts - slice[0].ts;
                let fmt = if tf == "1d" { "%m-%d" }
                    else if span_ms >= 2 * 24 * 3600 * 1000 { "%m-%d %H:%M" }
                    else { "%H:%M" };
                let label = format!("{}  {}",
                    crate::fmt_ts_tz(c.ts, tz_min, fmt),
                    hyperliquid_terminal::model::fmt_price(c.close));
                crate::anim::drag_label(&painter, pos, &label, rect, pal);
            }
        }
    }
    // Time/price pill (2.10.8), synchronised with Wall /
    // Dock / List: direct hover sets the sync time; with
    // no direct hover, a sync time carried in from another
    // chart draws the same-time dashed line + pill here.
    let draw_pill = |x: f32, c: &Candle| {
        let span_ms = slice[slice.len() - 1].ts - slice[0].ts;
        let fmt = if tf == "1d" { "%m-%d" }
            else if span_ms >= 2 * 24 * 3600 * 1000 { "%m-%d %H:%M" }
            else { "%H:%M" };
        let label = format!("{}  {}",
            crate::fmt_ts_tz(c.ts, tz_min, fmt),
            hyperliquid_terminal::model::fmt_price(c.close));
        let font = egui::FontId::proportional(11.5);
        let tw = ui.fonts(|f| f.layout_no_wrap(
            label.clone(), font.clone(), pal.text).size().x) + 14.0;
        let th = 19.0;
        let px = (x - tw / 2.0).clamp(
            rect.left() + 2.0,
            (rect.right() - tw - 2.0).max(rect.left() + 2.0));
        let pill = Rect::from_min_size(
            Pos2::new(px, rect.bottom() - th - 2.0), egui::vec2(tw, th));
        painter.rect(pill, 6.0, pal.raised_bg,
            Stroke::new(1.0_f32, pal.accent), egui::StrokeKind::Inside);
        painter.text(pill.center(), egui::Align2::CENTER_CENTER,
            label, font, pal.text);
    };
    let mut direct_ts: Option<i64> = None;
    if let Some(idx) = hovered {
        let local = idx - start;
        direct_ts = Some(slice[local].ts);
        draw_pill(x_at(local), &slice[local]);
    } else if let Some(ts) = sync_ts {
        let pos = slice.partition_point(|c| c.ts < ts);
        let cand = [pos.checked_sub(1), (pos < n).then_some(pos)]
            .into_iter().flatten()
            .min_by_key(|&i| (slice[i].ts - ts).abs());
        if let Some(local) = cand {
            let step = (slice[n - 1].ts - slice[0].ts).abs() / (n - 1) as i64;
            if (slice[local].ts - ts).abs() * 2 <= step.max(1) {
                let x = x_at(local);
                let y = y_at(slice[local].close);
                let line_col = Color32::from_rgba_unmultiplied(
                    pal.muted.r(), pal.muted.g(), pal.muted.b(), 190);
                crate::anim::dashed_line(&painter,
                    Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom()), line_col);
                painter.circle_filled(Pos2::new(x, y), 3.0, pal.accent);
                painter.circle_stroke(Pos2::new(x, y), 3.0,
                    Stroke::new(1.0_f32, pal.bg));
                draw_pill(x, &slice[local]);
            }
        }
    }
    (hovered, direct_ts)
}
