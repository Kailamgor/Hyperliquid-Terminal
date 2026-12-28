//! Focus frame, cheatsheet, ticker strip.
//! Split from main.rs in 2.10.0; behaviour unchanged.

use crate::*;

impl App {
    pub(crate) fn draw_focus_frame(&self, ctx: &egui::Context, pal: &theme::Palette, texts: &i18n::T) {
        let Some(zone) = self.focus_zone else { return };
        if self.mini {
            return;
        }
        let t = ctx.input(|i| i.time) as f32;
        let alpha = (170.0 + 70.0 * (t * 3.2).sin()) as u8;
        let c = pal.accent;
        let stroke = egui::Stroke::new(
            2.0_f32,
            egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha),
        );
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("focus_frame"),
        ));
        let zi = FocusZone::ALL.iter().position(|z| *z == zone).unwrap_or(0);
        if let Some(rect) = self.zone_rects[zi] {
            let r = rect;
            painter.rect_stroke(r, 8.0, stroke, egui::StrokeKind::Inside);
            // Zone label chip, top-left corner.
            let label = if self.settings.lang == Lang::Zh {
                zone.label_zh()
            } else {
                zone.label_en()
            };
            // Chip straddles the top border like a tab, so it
            // never covers zone content.
            let chip_w = 18.0 + label.chars().count() as f32 * 13.0;
            // Sidebar chip centres on the top border so it does
            // not cover the logo / LIVE mark (2.9.3 hunt).
            let chip_x = if zone == FocusZone::Sidebar {
                r.center().x - chip_w / 2.0
            } else {
                r.left() + 8.0
            };
            let chip = Rect::from_min_size(
                Pos2::new(chip_x, r.top() - 9.0),
                Vec2::new(chip_w, 18.0),
            );
            painter.rect(chip, 8.0, pal.active_bg,
                egui::Stroke::new(1.0_f32, pal.accent),
                egui::StrokeKind::Inside);
            painter.text(
                chip.center(),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(12.0),
                pal.accent,
            );
            let _ = texts;
        }
        if zone == FocusZone::Sidebar {
            if let Some(r) = self.sidebar_item_rects.get(self.sidebar_sel) {
                painter.rect_stroke(
                    *r,
                    8.0,
                    egui::Stroke::new(2.0_f32, pal.accent),
                    egui::StrokeKind::Inside,
                );
            }
        }
        ctx.request_repaint_after(Duration::from_millis(50));
    }


    /// Settings leave popup: REMOVED in 2.10.23 (Yip:
    /// changes apply immediately, no leave confirmation /
    /// scrim blocking exit). Kept as a no-op so the two
    /// draw call sites (Dashboard + Dock) stay harmless;
    /// the state flags are forced off here every frame.
    pub(crate) fn ui_settings_return_popup(&mut self, _ctx: &egui::Context, _pal: &theme::Palette) {
        self.settings_return_popup = false;
        self.settings_popup_restore = false;
    }

    /// Cheatsheet overlay: shown while Tab is held
    /// (>=400ms), hides on release. Non-interactive, never
    /// traps the UI; Esc also clears it via panel precedence
    /// (it simply follows the Tab key state).
    pub(crate) fn ui_cheatsheet(&self, ctx: &egui::Context, pal: &theme::Palette, texts: &i18n::T) {
        if !self.cheatsheet {
            return;
        }
        let zh = self.settings.lang == Lang::Zh;
        let rows: [(&str, &str, &str); 16] = [
            ("↑↓←→", "多圖牆揀格（跨頁跟住）", "Wall: select cell (page follows)"),
            ("PgUp/PgDn", "多圖牆翻頁（24格一頁）", "Wall: page 24 cells"),
            ("Enter", "入單圖", "Open Single"),
            ("T / Shift+T", "TF 轉換 / 反向（兩端停）", "TF step / back (ends stop)"),
            ("G / Shift+G", "格數轉換 / 反向（兩端停）", "Grid step / back (ends stop)"),
            ("1/2/3/4", "牆直接切市場/自選；列表轉清單；單圖/數據開選幣", "Wall switch / List tabs / Single+Data picker"),
            ("打字母", "搜尋；功能鍵連打第二字搜尋", "Search; 2nd letter searches"),
            ("L / P", "多圖牆↔列表 / 自動滾動", "Wall/List / auto scroll"),
            ("Space / M", "Dock／Dashboard", "Dock / Dashboard"),
            ("Tab / Shift+Tab", "切頁 Wall/List/Single/數據/設定", "Cycle Wall/List/Single/Data/Settings"),
            ("Ctrl+Esc", "入設定頁（Tab/F4/長按 Esc 亦可）", "Settings (Tab/F4/hold Esc too)"),
            ("F1–F6", "多圖牆/列表/單圖/設定/數據（F5）/聰明錢（F6）", "Wall/List/Single/Settings/Data (F5)/Smart Money (F6)"),
            ("+ / −", "折點 ±10（60–180）", "Points +/-10 (60-180)"),
            ("滾輪", "多圖牆折點上−10下+10 / 單圖縮放", "Wall points up-10/down+10 / zoom"),
            ("滾輪/側滾輪", "停留分區控制；單圖側鍵切幣", "Hover zone wheel; Single side-button coin"),
            ("Esc / Esc Esc", "退一層 / 返多圖牆", "Back / Wall"),
        ];
        egui::Area::new(egui::Id::new("cheatsheet"))
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(pal.cell_bg)
                    .inner_margin(egui::Margin::same(16))
                    .stroke(egui::Stroke::new(1.5_f32, pal.border))
                    .corner_radius(8.0)
                    .show(ui, |ui| {
                        ui.set_width(500.0);
                        ui.label(RichText::new(texts.shortcuts).strong().color(pal.accent).size(16.0));
                        ui.add_space(6.0);
                        for pair in rows.chunks(2) {
                            ui.horizontal(|ui| {
                                for (key, z, e) in pair {
                                    ui.allocate_ui(Vec2::new(246.0, 24.0), |ui| {
                                        ui.horizontal(|ui| {
                                            let (rect, _) = ui.allocate_exact_size(
                                                Vec2::new(86.0, 22.0), egui::Sense::hover());
                                            theme::draw_keycap(&ui.painter_at(rect), rect, pal, key);
                                            ui.label(RichText::new(if zh { *z } else { *e })
                                                .color(pal.text).size(12.5));
                                        });
                                    });
                                }
                            });
                        }
                        ui.add_space(4.0);
                        ui.label(RichText::new(if zh { "鬆開 Tab 消失" } else { "Release Tab to hide" })
                            .color(pal.muted).size(11.0));
                    });
            });
    }

    // Exchange-style coin picker dropdown: one market's Top 48,
    // typing searches the FULL universe across both dexes (2.7).
    // Click a row (or ↑/↓ + Enter) to open its Single K-Line;
    // ☆ toggles the watchlist without closing. Opened by 1/2/3
    // keys or the header market buttons; Esc or ✕ closes it.
}

impl App {
    pub(crate) fn ui_ticker(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, texts: &i18n::T) {
        let rect = ui.max_rect();
        let resp = ui.allocate_rect(rect, egui::Sense::click());
        self.ticker_hovered = resp.hovered();
        if self.ticker.is_empty() {
            ui.painter_at(rect).text(
                rect.left_center() + Vec2::new(12.0, 0.0),
                egui::Align2::LEFT_CENTER,
                texts.loading,
                egui::FontId::proportional(12.0),
                pal.muted,
            );
            return;
        }
        // Capsule width is derived from measured text (2.10.13):
        // the old fixed 280 with price right-aligned at +212 and
        // 24h% right-aligned at +266 overlapped whenever the %
        // text was wider than ~54px (e.g. $715.1 / +19.10%).
        // Layout per item, left to right, all measured:
        //   dot+coin | rank signal | 1m% (no flame icon) | >=14 gap |
        //   price | 10 gap | 24h% | 14 right pad
        // Width = max(280, needed) so short items keep the old
        // uniform look and long ones grow -- never overlap,
        // never truncate, at any font scale.
        struct TickLayout {
            width: f32,
            coin_w: f32,
            drank: Option<(String, f32)>,
            flame: Option<(String, f32)>,
            price: String,
            pct: String,
            pct_w: f32,
        }
        let measure = |text: &str, size: f32| {
            ui.painter()
                .layout_no_wrap(
                    text.to_string(),
                    egui::FontId::proportional(size),
                    egui::Color32::WHITE,
                )
                .size()
                .x
        };
        let layouts: Vec<TickLayout> = self
            .ticker
            .iter()
            .map(|item| {
                let m = &item.market;
                let coin_w = measure(&m.coin, 13.0);
                let mut cursor = 26.0 + coin_w;
                let mut drank = None;
                let mut flame = None;
                if let Some((d, move1m)) = self.ticker_signals.get(&m.coin) {
                    if d.abs() >= 3 {
                        let text = format!(
                            "{}{}",
                            if *d > 0 { "\u{25b2}" } else { "\u{25bc}" },
                            d.abs()
                        );
                        let w = measure(&text, 10.5);
                        cursor += 10.0 + w;
                        drank = Some((text, w));
                    }
                    if move1m.abs() >= 0.30 {
                        let text = format!("1m{:+.2}%", move1m);
                        let w = measure(&text, 10.5);
                        cursor += 10.0 + w;
                        flame = Some((text, w));
                    }
                }
                let price = fmt_price(m.price);
                let price_w = measure(&price, 12.0);
                let pct = format!("24h {}", fmt_pct(m.change_24h_pct())); // labelled (2.10.23: Yip asked is it 24h?)
                let pct_w = measure(&pct, 11.5);
                let needed = cursor + 14.0 + price_w + 10.0 + pct_w + 14.0;
                TickLayout {
                    width: needed.max(280.0).ceil(),
                    coin_w,
                    drank,
                    flame,
                    price,
                    pct,
                    pct_w,
                }
            })
            .collect();
        let mut starts: Vec<f32> = Vec::with_capacity(layouts.len());
        let mut total_w = 0.0f32;
        for l in &layouts {
            starts.push(total_w);
            total_w += l.width;
        }
        let idx_at = |rel: f32| -> usize {
            if layouts.is_empty() || total_w <= 0.0 {
                return 0;
            }
            let r = rel.rem_euclid(total_w);
            starts
                .partition_point(|&s| s <= r)
                .saturating_sub(1)
                .min(layouts.len() - 1)
        };
        // Side (tilt) wheel over the tape scrolls it manually;
        // Shift+wheel is the fallback for mice without tilt.
        // Horizontal events belong to the ticker only — vertical
        // wheel over the Wall still fine-tunes points. Auto-scroll
        // is paused while hovered, resumes on leave.
        if self.ticker_hovered && total_w > rect.width() {
            // Smooth wheel (2.10.23): manual tape scroll
            // follows the smooth delta, no notch jumps.
            let (raw_x, raw_y, shift) = ui.ctx().input(|i| {
                (
                    i.smooth_scroll_delta.x,
                    i.smooth_scroll_delta.y,
                    i.modifiers.shift,
                )
            });
            // Hover + plain wheel scrolls the tape too (2.9.4),
            // same direction as side wheel: down/right = forward.
            let dx = if raw_x != 0.0 {
                raw_x
            } else if shift {
                raw_y
            } else {
                raw_y
            };
            if dx != 0.0 {
                self.ticker_offset =
                    (self.ticker_offset - dx).rem_euclid(total_w);
            }
        }
        if !self.ticker_hovered && total_w > rect.width() {
            let dt = ui.ctx().input(|i| i.stable_dt).min(0.05);
            self.ticker_offset =
                (self.ticker_offset + self.settings.ticker_speed as f32 * dt) % total_w;
        }
        // click -> jump to that coin
        if resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let rel = pos.x - rect.left() + self.ticker_offset;
                let idx = idx_at(rel);
                let coin = self.ticker[idx].market.coin.clone();
                // Straight into the K-line (candle) chart.
                self.open_coin_candle(coin);
            }
        }
        let painter = ui.painter_at(rect);
        let cy = rect.center().y;
        for copy in 0..2 {
            for (i, item) in self.ticker.iter().enumerate() {
                let lay = &layouts[i];
                let item_w = lay.width;
                let x = rect.left() - self.ticker_offset
                    + copy as f32 * total_w
                    + starts[i];
                if x + item_w < rect.left() || x > rect.right() {
                    continue;
                }
                let m = &item.market;
                let ch = m.change_24h_pct();
                let ch_col = if ch >= 0.0 { pal.up } else { pal.down };
                // source dot: accent = Crypto, orange = xyz
                let dot_col = if item.source == Scope::Xyz {
                    egui::Color32::from_rgb(240, 160, 60)
                } else {
                    pal.accent
                };
                // Each item is its own capsule cell: rounded border,
                // filled background, gap between neighbours — not a
                // continuous string of text.
                let cell = Rect::from_min_size(
                    Pos2::new(x + 4.0, rect.top() + 4.0),
                    Vec2::new(item_w - 8.0, rect.height() - 8.0),
                );
                let hovered_cell = resp
                    .hover_pos()
                    .map(|pos| cell.contains(pos))
                    .unwrap_or(false);
                // Hover lift eases (2.10.19), same curve as
                // Wall cells; geometry stays on the capsule.
                let ht = anim::hover_t(ui.ctx(),
                    egui::Id::new(("ticker-hover", &m.coin, copy)), hovered_cell);
                painter.rect(
                    cell,
                    8.0,
                    anim::blend(pal.raised_bg, pal.hover_bg, ht),
                    egui::Stroke::new(
                        1.0_f32,
                        anim::blend(pal.border, pal.accent, ht),
                    ),
                    egui::StrokeKind::Inside,
                );
                // 1m anomaly (2.10.23): glowing/flashing
                // frame, NOT flowing light -- same
                // anomaly_frame as Wall cells.
                if let Some((_, mv)) = self.ticker_signals.get(&m.coin) {
                    if mv.abs() >= 0.30 {
                        crate::anim::anomaly_frame(&painter, cell,
                            ui.ctx().input(|i| i.time),
                            if *mv >= 0.0 { pal.up } else { pal.down },
                            pal.dark);
                        ui.ctx().request_repaint();
                    }
                }
                painter.circle_filled(Pos2::new(x + 16.0, cy), 3.5, dot_col);
                // full coin id keeps the xyz: prefix as source mark
                painter.text(
                    Pos2::new(x + 26.0, cy),
                    egui::Align2::LEFT_CENTER,
                    &m.coin,
                    egui::FontId::proportional(13.0),
                    pal.text,
                );
                // Signals (2.10.12) placed sequentially after the
                // measured coin name (2.10.13) -- fixed x offsets
                // overlapped long names (xyz:XYZ100) and the price.
                let mut cursor = x + 26.0 + lay.coin_w;
                if let Some((text, w)) = &lay.drank {
                    cursor += 10.0;
                    let up = self.ticker_signals.get(&m.coin)
                        .map(|(d, _)| *d > 0).unwrap_or(true);
                    painter.text(Pos2::new(cursor, cy),
                        egui::Align2::LEFT_CENTER, text,
                        egui::FontId::proportional(10.5),
                        if up { pal.up } else { pal.down });
                    cursor += w;
                }
                if let Some((text, w)) = &lay.flame {
                    // 1m% text only, flame icon removed;
                    // anomaly glow is the cell frame beam.
                    cursor += 10.0;
                    let up = self.ticker_signals.get(&m.coin)
                        .map(|(_, mv)| *mv >= 0.0).unwrap_or(true);
                    painter.text(Pos2::new(cursor, cy),
                        egui::Align2::LEFT_CENTER, text,
                        egui::FontId::proportional(10.5),
                        if up { pal.up } else { pal.down });
                    cursor += w;
                }
                let _ = cursor; // width derivation guarantees >=14 gap
                // Price / 24h% right-anchored as a pair with a
                // fixed 10px gap between measured widths (2.10.13).
                let pct_right = x + item_w - 14.0;
                let price_right = pct_right - lay.pct_w - 10.0;
                painter.text(
                    Pos2::new(price_right, cy),
                    egui::Align2::RIGHT_CENTER,
                    &lay.price,
                    egui::FontId::proportional(12.0),
                    pal.muted,
                );
                painter.text(
                    Pos2::new(pct_right, cy),
                    egui::Align2::RIGHT_CENTER,
                    &lay.pct,
                    egui::FontId::proportional(11.5),
                    ch_col,
                );
            }
        }
        // Hover card (2.10.12): mini candle + anomaly +
        // rank, anchored under the hovered cell, clamped
        // to screen; setting toggle in Settings.
        // Suppressed while a picker/dropdown layer is
        // open (2.10.30): the card would draw over the
        // layer's title, same piercing as tooltips.
        if self.settings.ticker_hover_card && !floating_layer_open(ui.ctx()) {
            if let Some(pos) = resp.hover_pos() {
                let rel = pos.x - rect.left() + self.ticker_offset;
                let idx = idx_at(rel);
                if let Some(item) = self.ticker.get(idx).cloned() {
                    let coin = item.market.coin.clone();
                    if !self.candles.contains_key(&coin) {
                        let cs = self.db.load_candles(&coin, &self.tf.clone(), self.settings.points);
                        if !cs.is_empty() { self.candles.insert(coin.clone(), cs); }
                    }
                    if self.candles.get(&coin).map(|c| c.len()).unwrap_or(0)
                        < self.settings.points {
                        self.queue_candles(&coin, self.settings.points, false);
                    }
                    let screen = ui.ctx().screen_rect();
                    let card_w = 280.0f32;
                    let cx = (pos.x - card_w / 2.0)
                        .clamp(screen.left() + 8.0, (screen.right() - card_w - 8.0).max(screen.left() + 8.0));
                    let card = Rect::from_min_size(
                        Pos2::new(cx, rect.bottom() + 6.0), Vec2::new(card_w, 168.0));
                    let p = ui.ctx().layer_painter(egui::LayerId::new(
                        egui::Order::Foreground, egui::Id::new("ticker_hover_card")));
                    p.rect(card, 8.0, pal.raised_bg,
                        egui::Stroke::new(1.0_f32, pal.border),
                        egui::StrokeKind::Inside);
                    let zh = self.settings.lang == Lang::Zh;
                    let m = &item.market;
                    let ch = m.change_24h_pct();
                    p.text(Pos2::new(card.left() + 12.0, card.top() + 16.0),
                        egui::Align2::LEFT_CENTER,
                        format!("#{} {}", item.rank, m.coin),
                        egui::FontId::proportional(15.0), pal.text);
                    p.text(Pos2::new(card.right() - 12.0, card.top() + 16.0),
                        egui::Align2::RIGHT_CENTER,
                        format!("{} 24h {}", fmt_price(m.price), fmt_pct(ch)),
                        egui::FontId::proportional(13.0),
                        if ch >= 0.0 { pal.up } else { pal.down });
                    // anomaly + rank move line
                    let (drank, move1m) = self.ticker_signals.get(&coin)
                        .copied().unwrap_or((0, 0.0));
                    // Every figure labelled (2.10.23): rank is
                    // by 24h volume, mini candles are the last
                    // 60 at the current TF (Yip photo: SOL card
                    // figures had no timeframe labels).
                    let mut line = if zh {
                        format!("24h量排名 #{} · 60×{} 蠟燭", item.rank, self.tf)
                    } else {
                        format!("24h vol rank #{} · 60x{}", item.rank, self.tf)
                    };
                    if drank != 0 {
                        line += &format!("  {} {}{}", if zh {"1m順位"} else {"1m rank"},
                            if drank > 0 { "\u{25b2}" } else { "\u{25bc}" }, drank.abs());
                    }
                    line += &format!("  1m {:+.2}%", move1m);
                    p.text(Pos2::new(card.left() + 12.0, card.top() + 40.0),
                        egui::Align2::LEFT_CENTER, line,
                        egui::FontId::proportional(12.0), pal.muted);
                    let chart_rect = Rect::from_min_max(
                        Pos2::new(card.left() + 12.0, card.top() + 54.0),
                        Pos2::new(card.right() - 12.0, card.bottom() - 12.0));
                    if let Some(cs) = self.candles.get(&coin) {
                        let n = cs.len().min(60);
                        chart::draw_mini_candles(&p, chart_rect, &cs[cs.len() - n..], pal);
                    } else {
                        p.text(chart_rect.center(), egui::Align2::CENTER_CENTER,
                            if zh { "載入中…" } else { "Loading…" },
                            egui::FontId::proportional(12.0), pal.muted);
                    }
                }
            }
        }
        if self.ticker_hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }

}

