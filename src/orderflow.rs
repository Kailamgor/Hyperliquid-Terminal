//! Data-page orderflow panels (2.10.27 MVP, moved from
//! Single to the Data page in 2.10.28 with multi-source
//! mixing BN/OKX/LIT/HYPE; 2.10.29 strict grid alignment,
//! purple big-cluster blocks, capped heatmap alpha):
//! footprint (left), orderbook/DOM ladder (right-top),
//! live heatmap (right-bottom). Generic orderflow visual
//! language written from scratch; no cryexc code/assets
//! (proprietary, checked 2.10.28 -- see NOTICE.md).
//! Drawing only here; aggregation maths lives in model.rs
//! (unit-tested). No fake history: candles without trade
//! prints stay empty and fill as live trades accumulate.

use crate::*;
use hyperliquid_terminal::model::{
    aggregate_footprint, big_block_threshold, book_imbalance, bucket_idx, fmt_delta,
    fmt_notional, fp_cell_alpha, heat_alpha, heat_intensity, is_big_block, log_intensity, nice_bucket,
    of_alpha, BookLevel, FpGrid, TradePrint,
};

/// Heatmap bubble edge colour per source (2.10.28):
/// BN gold, OKX blue, LIT purple, HYPE white. The fill
/// stays semantic green/red (taker buy/sell).
pub(crate) fn src_edge_color(src: u8) -> egui::Color32 {
    match src {
        0 => egui::Color32::from_rgb(240, 185, 11),
        1 => egui::Color32::from_rgb(80, 160, 255),
        2 => egui::Color32::from_rgb(190, 120, 255),
        _ => egui::Color32::WHITE,
    }
}
use std::collections::VecDeque;

/// One heatmap column: book snapshot bucketed at insert
/// time (bucket width fixed per coin from mid price), so
/// drawing never re-aggregates history.
pub(crate) struct HeatCol {
    pub ts: i64,
    /// (bucket_idx, bid_notional, ask_notional)
    pub cells: Vec<(i64, f64, f64)>,
}

pub(crate) fn heat_bucket(mid: f64) -> f64 {
    nice_bucket(mid * 0.00025)
}

pub(crate) fn make_heat_col(
    ts: i64,
    bids: &[BookLevel],
    asks: &[BookLevel],
    bucket: f64,
) -> HeatCol {
    let mut map: std::collections::BTreeMap<i64, (f64, f64)> =
        std::collections::BTreeMap::new();
    for l in bids {
        map.entry(bucket_idx(l.px, bucket)).or_default().0 += l.px * l.sz;
    }
    for l in asks {
        map.entry(bucket_idx(l.px, bucket)).or_default().1 += l.px * l.sz;
    }
    HeatCol {
        ts,
        cells: map.into_iter().map(|(k, (b, a))| (k, b, a)).collect(),
    }
}

fn panel_frame(painter: &egui::Painter, rect: Rect, pal: &theme::Palette) {
    painter.rect(
        rect,
        egui::Rounding::same(8),
        pal.cell_bg,
        egui::Stroke::new(1.0, pal.hairline),
        egui::StrokeKind::Inside,
    );
}

fn panel_title(
    painter: &egui::Painter,
    rect: Rect,
    text: &str,
    pal: &theme::Palette,
) {
    painter.text(
        rect.left_top() + Vec2::new(10.0, 7.0),
        egui::Align2::LEFT_TOP,
        text,
        egui::FontId::proportional(12.0),
        pal.muted,
    );
}

fn mix_alpha(base: egui::Color32, alpha: u8) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), alpha)
}

/// Purple big-cluster colour (2.10.29): generic
/// orderflow visual language, written from scratch --
/// no cryexc code/assets (see NOTICE.md).
pub(crate) fn purple_block(dark: bool) -> egui::Color32 {
    if dark {
        egui::Color32::from_rgb(147, 51, 234)
    } else {
        egui::Color32::from_rgb(126, 34, 206)
    }
}

/// Monospace label auto-fit (2.10.29): shrink the font
/// until the measured text fits `max_w`; never truncate,
/// never overflow the cell. Returns the font size used,
/// or None when even the floor size cannot fit.
fn fit_mono(painter: &egui::Painter, text: &str, max_w: f32, start: f32) -> Option<f32> {
    let mut size = start;
    loop {
        let w = painter
            .layout_no_wrap(text.to_string(), egui::FontId::monospace(size), egui::Color32::WHITE)
            .size()
            .x;
        if w <= max_w {
            return Some(size);
        }
        if size <= 7.5 {
            return None;
        }
        size -= 0.5;
    }
}

/// Footprint: columns = last candles that fit, rows =
/// absolute price buckets, cell = signed delta notional.
/// 2.10.29 grid discipline: every rect comes from
/// model::FpGrid (column + absolute bucket index), fixed
/// 2px/1px gaps, wick spine under the cells, POC stroke
/// inside its cell, hover frame inside the column -- so
/// nothing overlaps cell text. Purple cells = big traded
/// clusters (>= 8x median cell total, uncalibrated).
/// Returns hovered candle index (global).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_footprint(
    ui: &mut egui::Ui,
    rect: Rect,
    cs: &[Candle],
    vis_end: usize,
    trades: &[TradePrint],
    tf: &str,
    pal: &theme::Palette,
    zh: bool,
    alpha_pct: u8,
    combo: &str,
    tz_min: Option<i32>,
) -> Option<usize> {
    let painter = ui.painter_at(rect);
    panel_frame(&painter, rect, pal);
    if cs.is_empty() || vis_end == 0 {
        panel_title(&painter, rect, &format!("Footprint · {combo}"), pal);
        return None;
    }
    let axis_w = 62.0;
    let stats_h = 58.0;
    let title_h = 26.0;
    let plot = Rect::from_min_max(
        rect.left_top() + Vec2::new(6.0, title_h),
        rect.right_bottom() - Vec2::new(axis_w + 4.0, stats_h + 4.0),
    );
    if plot.width() < 120.0 || plot.height() < 80.0 {
        return None;
    }
    // Deep-black plot ground in dark mode (generic
    // orderflow language); light mode keeps the inset
    // surface so red/green cells stay readable.
    let ground = if pal.dark {
        egui::Color32::from_rgb(5, 6, 9)
    } else {
        pal.inset_bg
    };
    painter.rect_filled(plot, egui::Rounding::same(4), ground);
    let cols_fit = ((plot.width() / 68.0).floor() as usize).clamp(4, 24);
    let end = vis_end.min(cs.len());
    let start = end.saturating_sub(cols_fit);
    let cols = &cs[start..end];
    if cols.is_empty() {
        return None;
    }
    // Range from bodies, not wick extremes: one long wick
    // would squash every footprint row (seen in preview).
    let mut hi = cols.iter().map(|c| c.open.max(c.close)).fold(f64::MIN, f64::max);
    let mut lo = cols.iter().map(|c| c.open.min(c.close)).fold(f64::MAX, f64::min);
    let pad = (hi - lo).max(1.0) * 0.22;
    hi += pad;
    lo -= pad;
    if !(hi > lo) {
        return None;
    }
    let bucket = nice_bucket((hi - lo) / 18.0);
    let grid = FpGrid {
        left: plot.left(),
        top: plot.top(),
        col_w: plot.width() / cols.len() as f32,
        row_h: plot.height() / ((bucket_idx(hi, bucket) - bucket_idx(lo, bucket) + 1).max(1) as f32),
        top_idx: bucket_idx(hi, bucket),
        bot_idx: bucket_idx(lo, bucket),
        bucket,
    };
    let tf_ms = tf_millis(tf);
    let from_ts = cols.first().map(|c| c.ts).unwrap_or(0);
    let to_ts = cols.last().map(|c| c.ts + tf_ms).unwrap_or(0);
    let trade_vec: Vec<TradePrint> = trades
        .iter()
        .filter(|t| t.ts >= from_ts && t.ts < to_ts)
        .copied()
        .collect();
    let fp = aggregate_footprint(&trade_vec, tf_ms, bucket, from_ts, to_ts);
    let max_cell = fp
        .values()
        .map(|(b, s)| (b - s).abs())
        .fold(0.0f64, f64::max);
    let totals: Vec<f64> = fp.values().map(|(b, s)| b + s).collect();
    let big_th = big_block_threshold(&totals);
    let title = format!(
        "Footprint · {} · {} · ${} · delta $",
        combo,
        tf,
        trim_num(bucket)
    );
    panel_title(&painter, rect, &title, pal);
    // Legend in the title row (never over data): purple
    // swatch = big cluster, accent frame = POC.
    let legend = if zh {
        "紫=大單聚集 ≥8×中位（未校準）· 框=POC"
    } else {
        "purple = big cluster >=8x median (uncalibrated) · frame = POC"
    };
    let title_w = painter
        .layout_no_wrap(title.clone(), egui::FontId::proportional(12.0), pal.muted)
        .size()
        .x;
    let legend_w = painter
        .layout_no_wrap(legend.to_string(), egui::FontId::proportional(9.5), pal.faint)
        .size()
        .x;
    if rect.left() + 10.0 + title_w + 18.0 + legend_w + 10.0 < rect.right() {
        let lx = rect.right() - 10.0 - legend_w;
        painter.rect_filled(
            Rect::from_min_size(egui::pos2(lx - 16.0, rect.top() + 8.0), Vec2::new(12.0, 9.0)),
            egui::Rounding::same(2),
            purple_block(pal.dark),
        );
        painter.text(
            egui::pos2(lx, rect.top() + 7.0),
            egui::Align2::LEFT_TOP,
            legend,
            egui::FontId::proportional(9.5),
            pal.faint,
        );
    }
    if fp.is_empty() {
        painter.text(
            plot.center(),
            egui::Align2::CENTER_CENTER,
            if zh {
                "累積成交中…（live trades）"
            } else {
                "Accumulating live trades…"
            },
            egui::FontId::proportional(12.0),
            pal.faint,
        );
    }
    // Grid hairlines under everything: column and row
    // boundaries, so cell <-> (candle, bucket) reading
    // is unambiguous even where buckets are empty.
    let grid_col = mix_alpha(pal.hairline, if pal.dark { 70 } else { 110 });
    for i in 0..=cols.len() {
        let x = plot.left() + i as f32 * grid.col_w;
        painter.line_segment(
            [egui::pos2(x, plot.top()), egui::pos2(x, plot.bottom())],
            egui::Stroke::new(1.0, grid_col),
        );
    }
    for r in 0..=grid.rows() {
        let y = plot.top() + r as f32 * grid.row_h;
        painter.line_segment(
            [egui::pos2(plot.left(), y), egui::pos2(plot.right(), y)],
            egui::Stroke::new(1.0, mix_alpha(pal.hairline, if pal.dark { 44 } else { 80 })),
        );
    }
    // Price axis: label = bucket lower bound, centred on
    // its row, tick on the row's top boundary -- the
    // label, tick and cell row always correspond.
    let label_every = ((grid.rows() as f32 / 8.0).ceil() as i64).max(1);
    for r in 0..grid.rows() {
        let idx = grid.top_idx - r;
        if r % label_every != 0 && r != grid.rows() - 1 {
            continue;
        }
        let (blo, _bhi) = grid.bucket_range(idx);
        let y = plot.top() + (r as f32 + 0.5) * grid.row_h;
        painter.line_segment(
            [
                egui::pos2(plot.right(), plot.top() + r as f32 * grid.row_h),
                egui::pos2(plot.right() + 4.0, plot.top() + r as f32 * grid.row_h),
            ],
            egui::Stroke::new(1.0, pal.faint),
        );
        painter.text(
            egui::pos2(plot.right() + 7.0, y),
            egui::Align2::LEFT_CENTER,
            fmt_price(blo),
            egui::FontId::monospace(10.0),
            pal.faint,
        );
    }
    // Per-column aggregates first (POC, value area,
    // delta), so drawing order is spine -> cells -> text.
    struct ColAgg {
        poc: Option<i64>,
        vah: Option<i64>,
        val: Option<i64>,
        delta: f64,
        has: bool,
    }
    let col_ts: Vec<i64> = cols.iter().map(|c| c.ts).collect();
    let mut aggs: Vec<ColAgg> = (0..cols.len())
        .map(|_| ColAgg { poc: None, vah: None, val: None, delta: 0.0, has: false })
        .collect();
    for i in 0..cols.len() {
        let mut cells: Vec<(i64, f64)> = Vec::new(); // (bucket, total)
        for ((cts, bidx), (buy, sell)) in fp.iter() {
            if *cts != cols[i].ts {
                continue;
            }
            aggs[i].has = true;
            aggs[i].delta += buy - sell;
            cells.push((*bidx, buy + sell));
        }
        if cells.is_empty() {
            continue;
        }
        cells.sort_by_key(|(b, _)| *b);
        let total: f64 = cells.iter().map(|(_, t)| t).sum();
        let poc_pos = cells
            .iter()
            .enumerate()
            .max_by(|a, b| a.1 .1.partial_cmp(&b.1 .1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(p, _)| p)
            .unwrap_or(0);
        aggs[i].poc = Some(cells[poc_pos].0);
        // Value area: expand from POC until 70% of the
        // column volume is inside (standard definition,
        // computed from the same cells -- no invented
        // data). VAH/VAL drawn as edge ticks only.
        let (mut lo_p, mut hi_p) = (poc_pos, poc_pos);
        let mut inside = cells[poc_pos].1;
        while inside < total * 0.70 && (lo_p > 0 || hi_p + 1 < cells.len()) {
            let down = if lo_p > 0 { cells[lo_p - 1].1 } else { -1.0 };
            let up = if hi_p + 1 < cells.len() { cells[hi_p + 1].1 } else { -1.0 };
            if up >= down {
                hi_p += 1;
                inside += cells[hi_p].1;
            } else {
                lo_p -= 1;
                inside += cells[lo_p].1;
            }
        }
        aggs[i].vah = Some(cells[hi_p].0);
        aggs[i].val = Some(cells[lo_p].0);
    }
    // Wick + body spine UNDER the cells (2.10.29 fix:
    // it used to cross the delta text). Visible in empty
    // rows, faint through translucent cells.
    for (i, c) in cols.iter().enumerate() {
        let cx = grid.col_center(i);
        let up = c.close >= c.open;
        let col = if up { pal.up } else { pal.down };
        painter.line_segment(
            [egui::pos2(cx, grid.y_of_price(c.high)), egui::pos2(cx, grid.y_of_price(c.low))],
            egui::Stroke::new(1.0, mix_alpha(col, 150)),
        );
        painter.line_segment(
            [egui::pos2(cx, grid.y_of_price(c.open)), egui::pos2(cx, grid.y_of_price(c.close))],
            egui::Stroke::new(3.0, mix_alpha(col, 170)),
        );
    }
    // Cells: rect strictly from the grid; text auto-fit
    // inside the rect; purple for big clusters.
    for ((cts, bidx), (buy, sell)) in fp.iter() {
        let Ok(i) = col_ts.binary_search(cts) else { continue };
        let Some((x, y, w, h)) = grid.cell_rect(i, *bidx) else { continue };
        let r = Rect::from_min_size(egui::pos2(x, y), Vec2::new(w, h));
        let delta = buy - sell;
        let total = buy + sell;
        let big = is_big_block(total, big_th);
        let inten = log_intensity(delta.abs(), max_cell);
        if big {
            let alpha = fp_cell_alpha(inten.max(0.8), alpha_pct);
            painter.rect_filled(r, egui::Rounding::same(2), mix_alpha(purple_block(pal.dark), alpha));
            painter.rect_stroke(
                r,
                egui::Rounding::same(2),
                egui::Stroke::new(1.0, egui::Color32::from_rgb(216, 180, 254)),
                egui::StrokeKind::Inside,
            );
            let label = fmt_notional(total);
            if let Some(size) = fit_mono(&painter, &label, w - 6.0, 11.0) {
                if size <= h - 3.0 {
                    painter.text(
                        r.center(),
                        egui::Align2::CENTER_CENTER,
                        label,
                        egui::FontId::monospace(size),
                        egui::Color32::WHITE,
                    );
                }
            }
            continue;
        }
        let base = if delta >= 0.0 { pal.up } else { pal.down };
        painter.rect_filled(
            r,
            egui::Rounding::same(2),
            mix_alpha(base, fp_cell_alpha(inten, alpha_pct)),
        );
        // Imbalance edge marker inside the cell: bright
        // bar on the dominant side (>=3x the other side).
        if *buy >= 3.0 * *sell && *buy > 0.0 {
            painter.rect_filled(
                Rect::from_min_size(r.min, Vec2::new(2.0, h)),
                egui::Rounding::ZERO,
                mix_alpha(pal.up, 255),
            );
        } else if *sell >= 3.0 * *buy && *sell > 0.0 {
            painter.rect_filled(
                Rect::from_min_size(egui::pos2(r.right() - 2.0, r.top()), Vec2::new(2.0, h)),
                egui::Rounding::ZERO,
                mix_alpha(pal.down, 255),
            );
        }
        if delta.abs() >= 100.0 {
            let label = fmt_delta(delta);
            if let Some(size) = fit_mono(&painter, &label, w - 8.0, 10.5) {
                if size <= h - 3.0 {
                    painter.text(
                        r.center(),
                        egui::Align2::CENTER_CENTER,
                        label,
                        egui::FontId::monospace(size),
                        if inten > 0.5 || pal.dark {
                            egui::Color32::WHITE
                        } else {
                            pal.text
                        },
                    );
                }
            }
        }
    }
    // POC frame inside its cell rect + VAH/VAL edge ticks
    // at the column's left edge (never over cell text).
    for (i, agg) in aggs.iter().enumerate() {
        if let Some(pidx) = agg.poc {
            if let Some((x, y, w, h)) = grid.cell_rect(i, pidx) {
                painter.rect_stroke(
                    Rect::from_min_size(egui::pos2(x, y), Vec2::new(w, h)),
                    egui::Rounding::same(2),
                    egui::Stroke::new(1.2, pal.accent),
                    egui::StrokeKind::Inside,
                );
            }
        }
        let x0 = plot.left() + i as f32 * grid.col_w;
        for (idx, top_edge) in [(agg.vah, true), (agg.val, false)] {
            if let Some(idx) = idx {
                if let Some((_, y, _, h)) = grid.cell_rect(i, idx) {
                    let ty = if top_edge { y - 0.5 } else { y + h + 0.5 };
                    painter.line_segment(
                        [egui::pos2(x0 + 1.0, ty), egui::pos2(x0 + 8.0, ty)],
                        egui::Stroke::new(1.2, mix_alpha(pal.muted, 200)),
                    );
                }
            }
        }
    }
    // Bottom stats: Volume / Delta / CVD, centred on the
    // same column centres as the cells, monospace
    // auto-fit so narrow columns shrink instead of
    // colliding with neighbours.
    let sy = rect.bottom() - stats_h + 8.0;
    painter.line_segment(
        [
            egui::pos2(plot.left(), rect.bottom() - stats_h + 1.0),
            egui::pos2(plot.right(), rect.bottom() - stats_h + 1.0),
        ],
        egui::Stroke::new(1.0, pal.hairline),
    );
    let mut cvd = 0.0f64;
    for (i, c) in cols.iter().enumerate() {
        cvd += aggs[i].delta;
        let cx = grid.col_center(i);
        let vol_notional = c.volume * c.close;
        let rows_txt = [
            (fmt_notional(vol_notional), pal.muted),
            (
                if aggs[i].has { fmt_delta(aggs[i].delta) } else { "—".into() },
                if aggs[i].delta >= 0.0 { pal.up } else { pal.down },
            ),
            (
                if fp.is_empty() { "—".into() } else { fmt_delta(cvd) },
                if cvd >= 0.0 { pal.up } else { pal.down },
            ),
        ];
        for (ri, (txt, color)) in rows_txt.iter().enumerate() {
            if let Some(size) = fit_mono(&painter, txt, grid.col_w - 4.0, 10.5) {
                painter.text(
                    egui::pos2(cx, sy + ri as f32 * 16.0),
                    egui::Align2::CENTER_CENTER,
                    txt,
                    egui::FontId::monospace(size),
                    *color,
                );
            }
        }
    }
    for (ri, label) in ["Volume", "Delta", "CVD"].iter().enumerate() {
        painter.text(
            egui::pos2(plot.right() + 7.0, sy + ri as f32 * 16.0),
            egui::Align2::LEFT_CENTER,
            *label,
            egui::FontId::proportional(10.0),
            pal.faint,
        );
    }
    // Hover: column frame inside the column, cell frame
    // inside the cell, readout naming the exact
    // (candle time, bucket range, delta, total).
    let hover = ui.ctx().input(|i| i.pointer.hover_pos());
    if let Some(p) = hover {
        if plot.contains(p) {
            if let (Some(i), Some(bidx)) = (grid.col_at_x(p.x, cols.len()), grid.bucket_at_y(p.y)) {
                let x0 = plot.left() + i as f32 * grid.col_w;
                painter.rect_stroke(
                    Rect::from_min_size(
                        egui::pos2(x0 + 0.5, plot.top() + 0.5),
                        Vec2::new(grid.col_w - 1.0, plot.height() - 1.0),
                    ),
                    egui::Rounding::same(4),
                    egui::Stroke::new(1.0, mix_alpha(pal.accent, 170)),
                    egui::StrokeKind::Inside,
                );
                if let Some((x, y, w, h)) = grid.cell_rect(i, bidx) {
                    painter.rect_stroke(
                        Rect::from_min_size(egui::pos2(x, y), Vec2::new(w, h)),
                        egui::Rounding::same(2),
                        egui::Stroke::new(1.2, pal.text),
                        egui::StrokeKind::Inside,
                    );
                }
                let (blo, bhi) = grid.bucket_range(bidx);
                let when = crate::fmt_ts_tz(cols[i].ts, tz_min, "%m-%d %H:%M");
                let cell = fp.get(&(cols[i].ts, bidx));
                let line2 = match cell {
                    Some((buy, sell)) => {
                        let total = buy + sell;
                        let big = if is_big_block(total, big_th) {
                            if zh { " · 紫大單" } else { " · purple big" }
                        } else {
                            ""
                        };
                        format!(
                            "Δ {} · {} {}{}",
                            fmt_delta(buy - sell),
                            if zh { "量" } else { "vol" },
                            fmt_notional(total),
                            big
                        )
                    }
                    None => {
                        if zh {
                            "無成交（空桶）".to_string()
                        } else {
                            "no trades (empty bucket)".to_string()
                        }
                    }
                };
                let poc_txt = match aggs[i].poc {
                    Some(pidx) => {
                        let (plo, _) = grid.bucket_range(pidx);
                        format!(" · POC {}", fmt_price(plo))
                    }
                    None => String::new(),
                };
                let lines = [
                    format!("{when} · {}–{}", fmt_price(blo), fmt_price(bhi)),
                    format!("{line2}{poc_txt}"),
                ];
                let font = egui::FontId::monospace(10.5);
                let tw = lines
                    .iter()
                    .map(|l| painter.layout_no_wrap(l.clone(), font.clone(), pal.text).size().x)
                    .fold(0.0f32, f32::max);
                let card = Vec2::new(tw + 16.0, 40.0);
                let mut cx = p.x + 14.0;
                if cx + card.x > plot.right() {
                    cx = p.x - 14.0 - card.x;
                }
                let mut cy = p.y + 14.0;
                if cy + card.y > plot.bottom() {
                    cy = p.y - 14.0 - card.y;
                }
                let card_rect = Rect::from_min_size(
                    egui::pos2(cx.max(plot.left()), cy.max(plot.top())),
                    card,
                );
                painter.rect(
                    card_rect,
                    egui::Rounding::same(8),
                    mix_alpha(pal.raised_bg, 242),
                    egui::Stroke::new(1.0, pal.hairline),
                    egui::StrokeKind::Inside,
                );
                for (li, line) in lines.iter().enumerate() {
                    painter.text(
                        card_rect.left_top() + Vec2::new(8.0, 6.0 + li as f32 * 15.0),
                        egui::Align2::LEFT_TOP,
                        line,
                        font.clone(),
                        if li == 0 { pal.text } else { pal.muted },
                    );
                }
                return Some(start + i);
            }
        }
    }
    None
}

fn trim_num(v: f64) -> String {
    if v >= 1.0 {
        format!("{v:.0}")
    } else if v >= 0.01 {
        format!("{v:.2}")
    } else {
        format!("{v:.4}")
    }
}

/// Orderbook / DOM ladder (right-top).
pub(crate) fn draw_dom(
    ui: &mut egui::Ui,
    rect: Rect,
    book: &Option<(Vec<BookLevel>, Vec<BookLevel>, i64)>,
    pal: &theme::Palette,
    zh: bool,
    alpha_pct: u8,
    combo: &str,
    depth_note: &str,
    stale: bool,
) {
    let painter = ui.painter_at(rect);
    panel_frame(&painter, rect, pal);
    panel_title(
        &painter,
        rect,
        &format!(
            "Orderbook/DOM · {combo} · {depth_note}{}",
            if stale {
                if zh { " · STALE 舊數據" } else { " · STALE" }
            } else {
                ""
            }
        ),
        pal,
    );
    let Some((bids, asks, _)) = book else {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            if zh { "等 book…" } else { "Waiting book…" },
            egui::FontId::proportional(12.0),
            pal.faint,
        );
        return;
    };
    if bids.is_empty() || asks.is_empty() {
        return;
    }
    let imb = book_imbalance(bids, asks);
    // Imbalance bar under the title.
    let bar = Rect::from_min_size(
        rect.left_top() + Vec2::new(10.0, 26.0),
        Vec2::new(rect.width() - 20.0, 6.0),
    );
    painter.rect_filled(bar, egui::Rounding::same(3), mix_alpha(pal.down, of_alpha(120, alpha_pct)));
    let bw = bar.width() * imb as f32;
    painter.rect_filled(
        Rect::from_min_size(bar.min, Vec2::new(bw, bar.height())),
        egui::Rounding::same(3),
        mix_alpha(pal.up, of_alpha(255, alpha_pct)),
    );
    painter.text(
        egui::pos2(rect.right() - 10.0, 40.0 + rect.top()),
        egui::Align2::RIGHT_CENTER,
        format!("bid {:.0}%", imb * 100.0),
        egui::FontId::proportional(10.0),
        pal.faint,
    );
    let top = rect.top() + 52.0;
    let avail_h = rect.bottom() - top - 6.0;
    let per_side = (((avail_h - 18.0) / 2.0) / 15.0).floor() as usize;
    let per_side = per_side.clamp(4, 20);
    let row_h = ((avail_h - 18.0) / 2.0) / per_side as f32;
    let max_cum = |levels: &[BookLevel]| -> f64 {
        levels.iter().take(per_side).map(|l| l.sz).sum::<f64>().max(1e-9)
    };
    let max_c = max_cum(bids).max(max_cum(asks));
    let draw_side = |levels: &[BookLevel], y_start: f32, reverse: bool, color: egui::Color32| {
        let mut cum = 0.0f64;
        let shown: Vec<&BookLevel> = levels.iter().take(per_side).collect();
        let mut cums: Vec<f64> = Vec::new();
        for l in &shown {
            cum += l.sz;
            cums.push(cum);
        }
        for (i, l) in shown.iter().enumerate() {
            let row = if reverse { shown.len() - 1 - i } else { i };
            let y = y_start + row as f32 * row_h;
            // 2.10.29: depth bar lives strictly between
            // the price column and the size/cum columns,
            // so it never sits under any number; alpha
            // capped like the heatmap.
            let frac = (cums[i] / max_c) as f32;
            let bar_right = rect.right() - 178.0;
            let bar_max = (bar_right - (rect.left() + 82.0)).max(0.0);
            let depth = Rect::from_min_size(
                egui::pos2(bar_right - frac * bar_max, y + 1.0),
                Vec2::new(frac * bar_max, row_h - 2.0),
            );
            if bar_max > 4.0 {
                painter.rect_filled(depth, egui::Rounding::same(2), mix_alpha(color, of_alpha(72, alpha_pct)));
            }
            let big = l.sz >= 3.0 * median_sz(levels);
            if big {
                // Purple tick = outsized level (>=3x
                // median size); size only, no spoof call.
                painter.rect_filled(
                    Rect::from_min_size(egui::pos2(rect.left() + 2.0, y + 1.0), Vec2::new(3.0, row_h - 2.0)),
                    egui::Rounding::same(1),
                    purple_block(pal.dark),
                );
            }
            let tc = if big { pal.text } else { pal.muted };
            painter.text(
                egui::pos2(rect.left() + 10.0, y + row_h / 2.0),
                egui::Align2::LEFT_CENTER,
                fmt_price(l.px),
                egui::FontId::monospace(11.0),
                color,
            );
            painter.text(
                egui::pos2(rect.right() - 92.0, y + row_h / 2.0),
                egui::Align2::RIGHT_CENTER,
                format!("{:.3}", l.sz),
                egui::FontId::monospace(11.0),
                tc,
            );
            painter.text(
                egui::pos2(rect.right() - 18.0, y + row_h / 2.0),
                egui::Align2::RIGHT_CENTER,
                format!("{:.2}·{}", cums[i], l.n),
                egui::FontId::monospace(10.0),
                pal.faint,
            );
        }
    };
    draw_side(asks, top, true, pal.down);
    let mid_y = top + per_side as f32 * row_h + 9.0;
    let spread = asks[0].px - bids[0].px;
    let mid = (asks[0].px + bids[0].px) / 2.0;
    painter.line_segment(
        [
            egui::pos2(rect.left() + 8.0, mid_y),
            egui::pos2(rect.right() - 8.0, mid_y),
        ],
        egui::Stroke::new(1.0, pal.hairline),
    );
    painter.text(
        egui::pos2(rect.center().x, mid_y),
        egui::Align2::CENTER_CENTER,
        if spread > 0.0 {
                format!("{} · spread {}", fmt_price(mid), trim_num(spread))
            } else if zh {
                format!("{} · spread ≤1桶", fmt_price(mid))
            } else {
                format!("{} · spread <1 bucket", fmt_price(mid))
            },
        egui::FontId::proportional(11.0),
        pal.text,
    );
    draw_side(bids, mid_y + 9.0, false, pal.up);
}

fn median_sz(levels: &[BookLevel]) -> f64 {
    if levels.is_empty() {
        return 0.0;
    }
    let mut v: Vec<f64> = levels.iter().map(|l| l.sz).collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    v[v.len() / 2]
}

/// Live heatmap (right-bottom): book columns + trade bubbles.
pub(crate) fn draw_heatmap(
    ui: &mut egui::Ui,
    rect: Rect,
    heat: &VecDeque<HeatCol>,
    trades: &[TradePrint],
    book: &Option<(Vec<BookLevel>, Vec<BookLevel>, i64)>,
    pal: &theme::Palette,
    zh: bool,
    alpha_pct: u8,
    combo: &str,
    depth_note: &str,
) {
    let painter = ui.painter_at(rect);
    panel_frame(&painter, rect, pal);
    let secs = heat
        .front()
        .zip(heat.back())
        .map(|(a, b)| ((b.ts - a.ts) as f64 / 1000.0).max(0.0))
        .unwrap_or(0.0);
    let heat_title = format!(
        "{} · {} · {:.0}s · {}",
        if zh { "Heatmap 流動性" } else { "Heatmap" },
        combo,
        secs,
        depth_note
    );
    panel_title(&painter, rect, &heat_title, pal);
    // Bubble edge legend (2.10.28), right of the title
    // row; skipped when the panel is too narrow to fit
    // it without touching the title (control row above
    // the panels repeats the same legend).
    // Title-width estimate (11pt title ~6px/char,
    // CJK ~11px): legend only if it cannot touch it.
    let title_w: f32 = heat_title
        .chars()
        .map(|c| if (c as u32) > 0x2E7F { 11.0 } else { 6.0 })
        .sum();
    if rect.width() >= 360.0 && title_w + 250.0 < rect.width() {
        let legend = if zh {
            "氣泡邊 BN金 OKX藍 LIT紫 HYPE白 · 紫邊=大單"
        } else {
            "bubble edge BN gold OKX blue LIT purple HYPE white · purple edge = big print"
        };
        painter.text(
            egui::pos2(rect.right() - 10.0, rect.top() + 7.0),
            egui::Align2::RIGHT_TOP,
            legend,
            egui::FontId::proportional(9.5),
            pal.faint,
        );
    }
    let plot = Rect::from_min_max(
        rect.left_top() + Vec2::new(6.0, 26.0),
        rect.right_bottom() - Vec2::new(62.0, 6.0),
    );
    // Deep-black ground in dark mode: the book stays a
    // narrow translucent band, never a solid wall.
    painter.rect_filled(
        plot,
        egui::Rounding::same(4),
        if pal.dark { egui::Color32::from_rgb(5, 6, 9) } else { pal.inset_bg },
    );
    if heat.len() < 2 || plot.width() < 60.0 || plot.height() < 50.0 {
        painter.text(
            plot.center(),
            egui::Align2::CENTER_CENTER,
            if zh {
                "採樣中…（100ms/列）"
            } else {
                "Sampling… (100ms/col)"
            },
            egui::FontId::proportional(11.0),
            pal.faint,
        );
        return;
    }
    let Some((bids, asks, _)) = book else { return };
    if bids.is_empty() || asks.is_empty() {
        return;
    }
    let mid = (bids[0].px + asks[0].px) / 2.0;
    let bucket = heat_bucket(mid);
    let lo_px = bids.last().map(|l| l.px).unwrap_or(mid);
    let hi_px = asks.last().map(|l| l.px).unwrap_or(mid);
    let pad = (hi_px - lo_px).max(bucket * 4.0) * 0.15;
    let (lo, hi) = (lo_px - pad, hi_px + pad);
    let top_idx = bucket_idx(hi, bucket);
    let bot_idx = bucket_idx(lo, bucket);
    let rows = (top_idx - bot_idx + 1).max(1) as f32;
    let row_h = plot.height() / rows;
    let max_cell = heat
        .iter()
        .flat_map(|c| c.cells.iter().map(|(_, b, a)| b.max(*a)))
        .fold(0.0f64, f64::max);
    let n = heat.len();
    // Exact column slices from the plot rect (2.10.29):
    // slice i owns [left + i*slice_w, left+(i+1)*slice_w)
    // with a hairline gap; no +0.5 overdraw fusing
    // neighbouring columns into a solid wall.
    let slice_w = plot.width() / n as f32;
    let step = ((n as f32 / plot.width()).ceil() as usize).max(1);
    for (i, col) in heat.iter().enumerate().step_by(step) {
        let x = plot.left() + i as f32 * slice_w;
        let w = slice_w * step as f32;
        let w = if w > 2.0 { w - 0.5 } else { w };
        for (bidx, bid_n, ask_n) in &col.cells {
            if *bidx > top_idx || *bidx < bot_idx {
                continue;
            }
            let y = plot.top() + (top_idx - bidx) as f32 * row_h;
            let (val, base) = if bid_n >= ask_n {
                (*bid_n, pal.up)
            } else {
                (*ask_n, pal.down)
            };
            let inten = heat_intensity(val, max_cell);
            if inten < 0.15 {
                continue;
            }
            let h = if row_h > 2.0 { row_h - 0.5 } else { row_h.max(1.0) };
            painter.rect_filled(
                Rect::from_min_size(egui::pos2(x, y), Vec2::new(w, h)),
                egui::Rounding::ZERO,
                mix_alpha(base, heat_alpha(inten, alpha_pct)),
            );
        }
    }
    // Right-edge volume profile from the latest sampled
    // column (behind bubbles, low alpha, inside plot).
    if let Some(last) = heat.back() {
        for (bidx, bid_n, ask_n) in &last.cells {
            if *bidx > top_idx || *bidx < bot_idx {
                continue;
            }
            let y = plot.top() + (top_idx - bidx) as f32 * row_h;
            let (val, base) = if bid_n >= ask_n {
                (*bid_n, pal.up)
            } else {
                (*ask_n, pal.down)
            };
            let inten = heat_intensity(val, max_cell);
            if inten < 0.15 {
                continue;
            }
            let pw = 34.0 * inten;
            painter.rect_filled(
                Rect::from_min_size(
                    egui::pos2(plot.right() - pw, y),
                    Vec2::new(pw, (row_h - 0.5).max(1.0)),
                ),
                egui::Rounding::ZERO,
                mix_alpha(base, of_alpha(56, alpha_pct)),
            );
        }
    }
    // Trade bubbles inside the sampled window.
    let t0 = heat.front().map(|c| c.ts).unwrap_or(0);
    let t1 = heat.back().map(|c| c.ts).unwrap_or(t0 + 1).max(t0 + 1);
    let max_trade = trades
        .iter()
        .filter(|t| t.ts >= t0)
        .map(|t| t.px * t.sz)
        .fold(0.0f64, f64::max);
    // Big-print threshold for purple bubble edges: same
    // adaptive rule as footprint blocks (8x median,
    // uncalibrated; marks size only, no intent call).
    let print_totals: Vec<f64> = trades
        .iter()
        .filter(|t| t.ts >= t0)
        .map(|t| t.px * t.sz)
        .collect();
    let big_print_th = big_block_threshold(&print_totals);
    for t in trades.iter().filter(|t| t.ts >= t0 && t.ts <= t1) {
        let fx = (t.ts - t0) as f32 / (t1 - t0) as f32;
        let x = plot.left() + fx * plot.width();
        let fy = ((hi - t.px) / (hi - lo)) as f32;
        if !(0.0..=1.0).contains(&fy) {
            continue;
        }
        let y = plot.top() + fy * plot.height();
        let notional = t.px * t.sz;
        let inten = log_intensity(notional, max_trade);
        let big = is_big_block(notional, big_print_th);
        let r = (1.5 + 5.5 * inten).min(if big { 9.0 } else { 7.0 });
        let base = if t.buy { pal.up } else { pal.down };
        // Translucent fill + source-coloured edge; the
        // price line drawn after stays visible through.
        painter.circle_filled(
            egui::pos2(x, y),
            r,
            mix_alpha(base, of_alpha((84.0 + 66.0 * inten).min(150.0) as u8, alpha_pct)),
        );
        if big {
            painter.circle_stroke(
                egui::pos2(x, y),
                r + 1.5,
                egui::Stroke::new(2.0, purple_block(pal.dark)),
            );
        }
        painter.circle_stroke(
            egui::pos2(x, y),
            r,
            egui::Stroke::new(1.1, mix_alpha(src_edge_color(t.src), 220)),
        );
    }
    // Current price dashed line + label.
    let fy = ((hi - mid) / (hi - lo)) as f32;
    let y = plot.top() + fy * plot.height();
    let mut x = plot.left();
    while x < plot.right() {
        painter.line_segment(
            [egui::pos2(x, y), egui::pos2((x + 6.0).min(plot.right()), y)],
            egui::Stroke::new(1.0, mix_alpha(pal.text, 160)),
        );
        x += 10.0;
    }
    let mid_label = fmt_price(mid);
    let lw = painter
        .layout_no_wrap(mid_label.clone(), egui::FontId::monospace(10.5), pal.text)
        .size()
        .x;
    painter.rect_filled(
        Rect::from_min_size(
            egui::pos2(plot.right() + 4.0, y - 8.0),
            Vec2::new(lw + 8.0, 16.0),
        ),
        egui::Rounding::same(4),
        mix_alpha(pal.raised_bg, 235),
    );
    painter.text(
        egui::pos2(plot.right() + 8.0, y),
        egui::Align2::LEFT_CENTER,
        mid_label,
        egui::FontId::monospace(10.5),
        pal.text,
    );
    painter.text(
        egui::pos2(plot.right() + 8.0, plot.top() + 6.0),
        egui::Align2::LEFT_CENTER,
        fmt_price((top_idx + 1) as f64 * bucket),
        egui::FontId::monospace(10.0),
        pal.faint,
    );
    painter.text(
        egui::pos2(plot.right() + 8.0, plot.bottom() - 6.0),
        egui::Align2::LEFT_CENTER,
        fmt_price(bot_idx as f64 * bucket),
        egui::FontId::monospace(10.0),
        pal.faint,
    );
}
