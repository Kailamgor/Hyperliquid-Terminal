//! Data page (2.10.28): footprint + DOM + heatmap with
//! multi-source mixing (BN/OKX/LIT/HYPE). Shares the
//! Single focus coin + TF -- one trunk, no fork: coin/TF
//! changed here is the same state Single reads, and
//! vice versa (header coin/TF buttons are shared).

use crate::*;
use hyperliquid_terminal::model::{
    clamp_of_alpha_pct, merge_books_bucket, nice_bucket, of_down_reason, of_source_combo_label,
    toggle_of_source, BookLevel,
    OfSource, TradePrint,
};

impl App {
    pub(crate) fn of_mask(&self) -> [bool; 4] {
        [
            self.of_sources[0].enabled,
            self.of_sources[1].enabled,
            self.of_sources[2].enabled,
            self.of_sources[3].enabled,
        ]
    }

    /// Clear every source's book/trades + heat history
    /// (coin change). Enabled flags and statuses reset
    /// by the ensure loop that follows.
    pub(crate) fn clear_of_all(&mut self) {
        for s in self.of_sources.iter_mut() {
            s.clear_data();
            s.note.clear();
            if s.enabled {
                s.status = 0;
            }
        }
        self.of_heat.clear();
        // Coin change also clears the card session
        // state: OI samples and liquidation prints are
        // per-coin, never carried across.
        self.oi_hist.clear();
        self.oi_coin.clear();
        self.oi_last_sample = None;
        self.liq_prints.clear();
        self.liq_last_at = None;
    }

    /// Merged book for DOM/heatmap. Fresh books only
    /// (status live and updated within 5s); if every
    /// enabled book is stale/down, the last merged book
    /// is returned flagged stale instead of pretending
    /// it is live. One fresh source = its raw book,
    /// identical to 2.10.27. Several = price-bucket
    /// merge (quantities add, venue prices uncorrected).
    pub(crate) fn merged_of_book(
        &self,
    ) -> (Option<(Vec<BookLevel>, Vec<BookLevel>, i64)>, bool) {
        let fresh = |s: &OfSourceState| {
            s.enabled
                && s.status == 1
                && s.book.is_some()
                && s.last_at.map(|t| t.elapsed() < Duration::from_secs(5)).unwrap_or(false)
        };
        let any_book = |s: &OfSourceState| s.enabled && s.book.is_some();
        let pick = |pred: &dyn Fn(&OfSourceState) -> bool| -> Vec<(&Vec<BookLevel>, &Vec<BookLevel>, i64)> {
            self.of_sources
                .iter()
                .filter(|s| pred(s))
                .filter_map(|s| s.book.as_ref().map(|(b, a, ts)| (b, a, *ts)))
                .collect()
        };
        let mut books = pick(&fresh);
        let mut stale = false;
        if books.is_empty() {
            books = pick(&any_book);
            stale = !books.is_empty();
        }
        if books.is_empty() {
            return (None, false);
        }
        let ts = books.iter().map(|(_, _, t)| *t).max().unwrap_or(0);
        if books.len() == 1 {
            let (b, a, _) = books[0];
            return (Some((b.clone(), a.clone(), ts)), stale);
        }
        let mid = {
            let (b, a, _) = books[0];
            match (b.first(), a.first()) {
                (Some(bid), Some(ask)) => (bid.px + ask.px) / 2.0,
                _ => 0.0,
            }
        };
        if mid <= 0.0 {
            return (None, stale);
        }
        let bucket = nice_bucket(mid * 0.0001);
        let refs: Vec<(&[BookLevel], &[BookLevel])> =
            books.iter().map(|(b, a, _)| (b.as_slice(), a.as_slice())).collect();
        let (bids, asks) = merge_books_bucket(&refs, bucket);
        if bids.is_empty() || asks.is_empty() {
            (None, stale)
        } else {
            (Some((bids, asks, ts)), stale)
        }
    }

    pub(crate) fn ui_data(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, texts: &i18n::T) {
        let zh = matches!(self.settings.lang, Lang::Zh);
        if self.markets.is_empty() {
            ui.label(texts.loading);
            return;
        }
        self.focus_idx = self.focus_idx.min(self.markets.len() - 1);
        let m = self.markets[self.focus_idx].clone();
        self.ensure_focus_candles(&m.coin.clone());
        self.request_daily(&m.coin);
        let empty: Vec<Candle> = Vec::new();
        let cs_all: Vec<Candle> = self
            .focus_candles
            .get(&m.coin)
            .filter(|c| !c.is_empty())
            .or_else(|| self.candles.get(&m.coin))
            .unwrap_or(&empty)
            .clone();
        let cs: &[Candle] = &cs_all;
        self.chart_view.visible = clamp_points(self.chart_view.visible);
        let (vis_start, vis_end) = chart::visible_range(cs.len(), &self.chart_view);
        let _ = vis_start;

        // ---- Control row: source chips + opacity + mix note.
        let avail_w = ui.available_width();
        let two_line = avail_w < 1080.0 || (!zh && avail_w < 1420.0);
        let row_h = if two_line { 76.0 } else { 46.0 };
        let (row, _) = ui.allocate_exact_size(Vec2::new(avail_w, row_h), egui::Sense::hover());
        self.ui_data_controls(ui, row, pal, zh, two_line);
        ui.add_space(8.0);
        self.sample_oi(&m);

        // ---- Panels: footprint ~68% left, heatmap
        // right-top, DOM right-bottom (2.10.30 swap at
        // Yip's request; each panel keeps its height).
        // 2.10.32: the trio owns the full main height
        // again -- the six cards left the layout and
        // live in the bottom hover strip (46px), so
        // nothing shrinks the trio any more. The old
        // module row (preset / chips / density) is
        // gone with the in-layout card grid.
        let avail = ui.available_size();
        let full_area = Rect::from_min_size(
            ui.min_rect().min + Vec2::new(0.0, ui.cursor().top() - ui.min_rect().top()),
            Vec2::new(avail.x, avail.y.max(120.0)),
        );
        let gap = 8.0;
        let strip_h = 46.0;
        let trio_h = (full_area.height() - strip_h - gap).max(160.0);
        let strip_area = Rect::from_min_size(
            egui::pos2(full_area.left(), full_area.top() + trio_h + gap),
            Vec2::new(full_area.width(), strip_h),
        );
        let area = Rect::from_min_size(full_area.min, Vec2::new(full_area.width(), trio_h));
        let right_w = (area.width() * 0.32).clamp(280.0, 420.0);
        let fp_rect = Rect::from_min_size(
            area.min,
            Vec2::new((area.width() - right_w - gap).max(240.0), area.height()),
        );
        let right_x = fp_rect.right() + gap;
        let right_rect_w = (area.right() - right_x).max(200.0);
        let dom_h = (area.height() * 0.54).max(180.0);
        let heat_h = (area.height() - dom_h - gap).max(120.0);
        let heat_rect = Rect::from_min_size(egui::pos2(right_x, area.top()), Vec2::new(right_rect_w, heat_h));
        let dom_rect = Rect::from_min_size(
            egui::pos2(right_x, heat_rect.bottom() + gap),
            Vec2::new(right_rect_w, (area.bottom() - heat_rect.bottom() - gap).max(120.0)),
        );

        let mask = self.of_mask();
        let combo = of_source_combo_label(mask);
        // Compact depth note: full labels for a single
        // source, short forms when several must fit the
        // ~390px right panels without truncation.
        let n_src = mask.iter().filter(|b| **b).count();
        let depth_note = OfSource::ALL
            .iter()
            .filter(|s| mask[s.index()])
            .map(|s| {
                if n_src > 1 {
                    s.depth_label_compact(zh)
                } else {
                    s.depth_label(zh)
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        // Sigma trades: every enabled source's prints in
        // one vec; footprint aggregation sums notionals
        // into the same candle/bucket cells.
        let mut merged_trades: Vec<TradePrint> = Vec::new();
        for s in self.of_sources.iter() {
            if s.enabled {
                merged_trades.extend(s.trades.iter().copied());
            }
        }
        let (merged_book, stale) = self.merged_of_book();
        let alpha = self.of_alpha_pct;
        let fp_hover = orderflow::draw_footprint(
            ui, fp_rect, cs, vis_end, &merged_trades, &self.tf.clone(), pal, zh, alpha, &combo,
            self.settings.clock_tz_min,
        );
        orderflow::draw_heatmap(
            ui, heat_rect, &self.of_heat, &merged_trades, &merged_book, pal, zh, alpha, &combo,
            &depth_note,
        );
        orderflow::draw_dom(ui, dom_rect, &merged_book, pal, zh, alpha, &combo, &depth_note, stale);
        // Bottom six-cell strip + floating hover card
        // (2.10.32). Drawn after the trio so the float
        // overlays it; the trio rects above never move.
        self.ui_data_card_strip(
            ui, strip_area, full_area, pal, zh, &m, &merged_trades, &combo,
        );
        // Pill sync with the other charts, like Single.
        let pointer_over = ui
            .ctx()
            .input(|i| i.pointer.hover_pos())
            .map(|p| area.contains(p))
            .unwrap_or(false);
        self.hovered = fp_hover;
        let pill_hover = fp_hover.and_then(|i| cs.get(i).map(|c| c.ts));
        let next_sync = if pill_hover.is_some() {
            pill_hover
        } else if pointer_over {
            self.pill_sync_ts
        } else {
            None
        };
        if next_sync != self.pill_sync_ts {
            self.pill_sync_ts = next_sync;
            ui.ctx().request_repaint();
        }
    }

    fn ui_data_controls(
        &mut self,
        ui: &mut egui::Ui,
        row: Rect,
        pal: &theme::Palette,
        zh: bool,
        two_line: bool,
    ) {
        let painter = ui.painter_at(row.expand(2.0));
        // Panel surface for the whole control row: one
        // frame, radius 8, like every other panel.
        painter.rect(row, egui::Rounding::same(8), pal.cell_bg, egui::Stroke::new(1.0, pal.hairline), egui::StrokeKind::Inside);
        let line1_y = row.top() + 23.0;
        let mut x = row.left() + 12.0;
        let src_label = if zh { "來源" } else { "Sources" };
        painter.text(
            egui::pos2(x, line1_y),
            egui::Align2::LEFT_CENTER,
            src_label,
            egui::FontId::proportional(12.5),
            pal.muted,
        );
        x += if zh { 36.0 } else { 58.0 };
        // Source chips: multi-select toggle, at least one
        // stays on. Face = status dot + name + trade
        // count (or connecting/down); full note in tooltip.
        let chip_w = if row.width() < 900.0 { 104.0 } else { 112.0 };
        let mut toggle: Option<usize> = None;
        for src in OfSource::ALL {
            let i = src.index();
            let chip = Rect::from_min_size(egui::pos2(x, line1_y - 15.0), Vec2::new(chip_w, 30.0));
            let resp = ui.interact(chip, ui.id().with(("of-chip", i)), egui::Sense::click());
            let st = &self.of_sources[i];
            let (fill, border, name_col) = if st.enabled {
                (pal.active_bg, pal.accent, pal.text)
            } else if resp.hovered() {
                (pal.hover_bg, pal.border, pal.muted)
            } else {
                (pal.inset_bg, pal.hairline, pal.faint)
            };
            painter.rect(chip, egui::Rounding::same(8), fill, egui::Stroke::new(1.0, border), egui::StrokeKind::Inside);
            // Stale is not live (2.10.30): status live but
            // no data for >15s shows amber + age, never a
            // green dot over old numbers.
            let stale_secs = if st.enabled && st.status == 1 {
                st.last_at
                    .map(|t| t.elapsed().as_secs())
                    .filter(|s| *s > 15)
            } else {
                None
            };
            let dot_col = if !st.enabled {
                pal.faint
            } else if stale_secs.is_some() {
                egui::Color32::from_rgb(240, 185, 11)
            } else {
                match st.status {
                    1 => pal.up,
                    0 => egui::Color32::from_rgb(240, 185, 11),
                    _ => pal.down,
                }
            };
            painter.circle_filled(egui::pos2(chip.left() + 13.0, chip.center().y), 4.0, dot_col);
            painter.text(
                egui::pos2(chip.left() + 23.0, chip.center().y),
                egui::Align2::LEFT_CENTER,
                src.label(),
                egui::FontId::proportional(13.0),
                name_col,
            );
            let sub = if !st.enabled {
                if zh { "關" } else { "off" }.to_string()
            } else if let Some(s) = stale_secs {
                if zh { format!("舊{s}s") } else { format!("stale {s}s") }
            } else {
                match st.status {
                    1 => fmt_count(st.trade_count),
                    0 => if zh { "連緊…" } else { "conn." }.to_string(),
                    // Down face names the reason category
                    // (geo-block / timeout / no market...);
                    // full note in the tooltip.
                    _ => of_down_reason(&st.note, zh),
                }
            };
            painter.text(
                egui::pos2(chip.right() - 9.0, chip.center().y),
                egui::Align2::RIGHT_CENTER,
                &sub,
                egui::FontId::proportional(10.5),
                if st.enabled && st.status == 2 { pal.down } else { pal.muted },
            );
            let full_name = match src {
                OfSource::Bn => "Binance Futures",
                OfSource::Okx => "OKX",
                OfSource::Lit => "Lighter",
                OfSource::Hype => "Hyperliquid",
            };
            let age = st
                .last_at
                .map(|t| format!("{}s", t.elapsed().as_secs()))
                .unwrap_or_else(|| "—".to_string());
            let tip = format!(
                "{full_name} · {}\n{}: {} · {}: {} · {}: {age}{}",
                src.depth_label(zh),
                if zh { "狀態" } else { "status" },
                match (st.enabled, st.status) {
                    (false, _) => if zh { "關" } else { "off" },
                    (true, 1) => if zh { "已連線" } else { "live" },
                    (true, 0) => if zh { "連緊" } else { "connecting" },
                    _ => if zh { "斷線" } else { "down" },
                },
                if zh { "成交筆數" } else { "trades" },
                st.trade_count,
                if zh { "最後更新" } else { "last update" },
                if st.note.is_empty() {
                    String::new()
                } else {
                    format!("\n{}", st.note)
                },
            );
            let _ = resp.clone().hover_text(tip);
            if resp.clicked() {
                toggle = Some(i);
            }
            x += chip_w + 8.0;
        }
        if let Some(i) = toggle {
            match toggle_of_source(self.of_mask(), i) {
                Some(mask) => {
                    self.of_notice.clear();
                    for (j, on) in mask.iter().enumerate() {
                        if self.of_sources[j].enabled != *on {
                            self.of_sources[j].enabled = *on;
                            // Source change: drop its old data
                            // and the mixed heat history; the
                            // ensure loop resubscribes.
                            self.of_sources[j].clear_data();
                            self.of_sources[j].note.clear();
                            self.of_sources[j].status = if *on { 0 } else { 3 };
                            self.of_heat.clear();
                        }
                    }
                    let key = mask
                        .iter()
                        .map(|on| if *on { "1" } else { "0" })
                        .collect::<Vec<_>>()
                        .join(",");
                    self.db.set_setting("of_sources", &key);
                }
                None => {
                    self.of_notice = if zh {
                        "至少要開一個來源".to_string()
                    } else {
                        "Keep at least one source on".to_string()
                    };
                }
            }
        }
        // Red/green opacity slider 20..=100%, default 85,
        // applies instantly and persists to DB.
        x += 6.0;
        let slider_label = if zh { "紅綠透明度" } else { "Opacity" };
        painter.text(
            egui::pos2(x, line1_y),
            egui::Align2::LEFT_CENTER,
            slider_label,
            egui::FontId::proportional(12.5),
            pal.muted,
        );
        x += if zh { 66.0 } else { 52.0 };
        let track_w = if row.width() < 900.0 { 100.0 } else { 120.0 };
        let track = Rect::from_min_size(egui::pos2(x, line1_y - 3.0), Vec2::new(track_w, 6.0));
        let hit = Rect::from_min_size(egui::pos2(x, line1_y - 15.0), Vec2::new(track_w, 30.0));
        let resp = ui.interact(hit, ui.id().with("of-alpha"), egui::Sense::click_and_drag())
            .hover_text(if zh { "紅綠透明度 20–100%" } else { "Red/green opacity 20-100%" });
        if (resp.dragged() || resp.clicked()) && track_w > 0.0 {
            if let Some(pos) = resp.interact_pointer_pos() {
                let frac = ((pos.x - track.left()) / track_w).clamp(0.0, 1.0);
                let pct = clamp_of_alpha_pct((20.0 + frac * 80.0).round() as i64);
                if pct != self.of_alpha_pct {
                    self.of_alpha_pct = pct;
                    self.db.set_setting("of_alpha_pct", &pct.to_string());
                }
            }
        }
        painter.rect_filled(track, egui::Rounding::same(3), pal.inset_bg);
        let frac = (self.of_alpha_pct as f32 - 20.0) / 80.0;
        let filled = Rect::from_min_size(track.min, Vec2::new(track_w * frac, track.height()));
        painter.rect_filled(filled, egui::Rounding::same(3), pal.accent);
        let knob = egui::pos2(track.left() + track_w * frac, line1_y);
        painter.circle_filled(knob, 8.0, pal.raised_bg);
        painter.circle_stroke(knob, 8.0, egui::Stroke::new(1.5, pal.accent));
        painter.text(
            egui::pos2(track.right() + 10.0, line1_y),
            egui::Align2::LEFT_CENTER,
            format!("{}%", self.of_alpha_pct),
            egui::FontId::proportional(12.5),
            pal.text,
        );
        // Mix explanation + notice. One line right of the
        // slider when wide, second line when narrow.
        let mix = if zh {
            "Σ成交相加·簿按桶合併（原價）·紫=大單聚集·氣泡邊 BN金 OKX藍 LIT紫 HYPE白"
        } else {
            "Σ notionals add · books bucket-merge · purple = big cluster · bubble edge BN/OKX/LIT/HYPE"
        };
        let (mix_pos, mix_align) = if two_line {
            (egui::pos2(row.left() + 12.0, row.top() + 58.0), egui::Align2::LEFT_CENTER)
        } else {
            (egui::pos2(row.right() - 12.0, line1_y), egui::Align2::RIGHT_CENTER)
        };
        if !self.of_notice.is_empty() {
            painter.text(mix_pos, mix_align, &self.of_notice.clone(), egui::FontId::proportional(12.5), pal.down);
        } else {
            // Only draw when it fits without touching the
            // slider value; narrow two-line always fits
            // by construction of the breakpoint.
            let mix_w = painter
                .layout_no_wrap(mix.to_string(), egui::FontId::proportional(11.0), pal.faint)
                .size()
                .x;
            let fits = two_line || row.right() - 12.0 - mix_w > track.right() + 58.0;
            if fits {
                painter.text(mix_pos, mix_align, mix, egui::FontId::proportional(11.0), pal.faint);
            }
        }
    }
}

fn fmt_count(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}
