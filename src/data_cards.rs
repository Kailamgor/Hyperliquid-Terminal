//! Data-page card modules (2.10.31 six cards; 2.10.32
//! hover strip): the trio (Footprint / Heatmap / DOM)
//! always owns the full Data-page height and the six
//! cards float -- a bottom strip split into six equal
//! cells (user order, DB-persisted), hovering a cell
//! floats that card above the strip as an overlay.
//! No on/off chips, no trio preset, no density: all
//! six cards are always one hover away, and the only
//! customisation left is cell order (floating-card
//! header chevrons swap neighbours, auto-saved).
//!
//! Every card: one frame (radius 8), title + one-line
//! intro saying what it shows and what up/down means,
//! source + data age, and honest empty states -- no
//! fabricated prints, no ordinary trades dressed as
//! liquidations, no invented cross-venue funding.

use crate::*;
use hyperliquid_terminal::model::{
    big_trades, cvd_series, cvd_summary, fmt_notional, funding_rates,
    funding_suggest_window, funding_suggestions, FUNDING_SUGGEST_WINDOW_SECS,
    liq_summary, oi_change_pct, oi_notional, screener_rank, DataCard, DataCardLayout,
    TradePrint,
};

fn card_title(card: DataCard, zh: bool) -> &'static str {
    match (card, zh) {
        (DataCard::Liq, true) => "爆倉 Liquidations",
        (DataCard::Liq, false) => "Liquidations",
        (DataCard::Cvd, _) => "CVD 累積 delta",
        (DataCard::Oi, true) => "OI 未平倉",
        (DataCard::Oi, false) => "Open Interest",
        (DataCard::Trades, true) => "成交大單 Trades",
        (DataCard::Trades, false) => "Big Trades",
        (DataCard::Screener, true) => "篩選異動 Screener",
        (DataCard::Screener, false) => "Screener",
        (DataCard::Funding, true) => "資金費 Funding",
        (DataCard::Funding, false) => "Funding",
    }
}

fn card_chip(card: DataCard, zh: bool) -> &'static str {
    match (card, zh) {
        (DataCard::Liq, true) => "爆倉",
        (DataCard::Liq, false) => "Liq",
        (DataCard::Cvd, _) => "CVD",
        (DataCard::Oi, _) => "OI",
        (DataCard::Trades, true) => "大單",
        (DataCard::Trades, false) => "Trades",
        (DataCard::Screener, true) => "篩選",
        (DataCard::Screener, false) => "Screener",
        (DataCard::Funding, true) => "資金費",
        (DataCard::Funding, false) => "Funding",
    }
}

fn card_intro(card: DataCard, zh: bool) -> &'static str {
    match (card, zh) {
        (DataCard::Liq, true) => "真爆倉單：多頭爆＝被迫賣、空頭爆＝被迫買",
        (DataCard::Liq, false) => "Real forced orders: long liq = forced sell, short liq = forced buy",
        (DataCard::Cvd, true) => "主動買−賣累積：升＝買盤佔優、跌＝賣盤佔優",
        (DataCard::Cvd, false) => "Cumulative taker buy-sell: up = buyers dominate, down = sellers",
        (DataCard::Oi, true) => "未平倉名義值：升＝新倉入場、跌＝平倉離場",
        (DataCard::Oi, false) => "OI notional: up = new positions, down = closing out",
        (DataCard::Trades, true) => "窗內最大成交：綠＝主動買、紅＝主動賣",
        (DataCard::Trades, false) => "Largest prints in window: green = taker buy, red = taker sell",
        (DataCard::Screener, true) => "全市場異動排名：|24h%|·量·|資金費| 綜合，撳入跳幣",
        (DataCard::Screener, false) => "Market anomalies: |24h%| + volume + |funding|, click to jump",
        (DataCard::Funding, true) => "結算前30分鐘列收費去向：正費做空收、負費做多收",
        (DataCard::Funding, false) => "Last 30m before settlement: where to earn the fee",
    }
}

fn signed_usd(v: f64) -> String {
    if v >= 0.0 {
        format!("+{}", fmt_usd(v))
    } else {
        format!("-{}", fmt_usd(-v))
    }
}

fn age_label(secs: Option<u64>, zh: bool) -> String {
    match secs {
        Some(s) if s < 60 => format!("{s}s"),
        Some(s) => format!("{}m", s / 60),
        None => if zh { "快取".to_string() } else { "cache".to_string() },
    }
}

impl App {
    /// Persist the strip order (2.10.32: the only
    /// card customisation left). The 2.10.31 keys
    /// data_cards / data_card_density are neither read
    /// nor written any more.
    pub(crate) fn save_data_cards(&self) {
        self.db.set_setting(
            "data_card_order",
            &DataCardLayout::order_key(self.data_cards.order),
        );
    }

    /// Focus a coin from a card row, staying on Data
    /// (shared select logic, no view switch).
    fn focus_data_coin(&mut self, coin: &str) {
        self.select_focus_coin(coin);
    }

    /// Short per-cell status for the strip (2.10.32):
    /// one tiny honest value so the strip itself says
    /// whether the card has data, without crowding the
    /// cell. Full detail lives in the floating card.
    fn card_strip_status(
        &self,
        card: DataCard,
        zh: bool,
        m: &Market,
        merged_trades: &[TradePrint],
    ) -> String {
        match card {
            DataCard::Liq => {
                if !self.of_sources[0].enabled {
                    if zh { "未訂閱" } else { "off" }.to_string()
                } else {
                    let (_, _, n) =
                        liq_summary(&self.liq_prints.iter().copied().collect::<Vec<_>>(), now_ms(), 3_600_000);
                    if n > 0 {
                        if zh { format!("1h {n}筆") } else { format!("1h {n}") }
                    } else {
                        match self.liq_status {
                            1 => if zh { "已連" } else { "live" },
                            2 => if zh { "斷線" } else { "down" },
                            _ => if zh { "連緊" } else { "conn." },
                        }
                        .to_string()
                    }
                }
            }
            DataCard::Cvd => {
                let s = cvd_summary(merged_trades);
                if s.n == 0 {
                    if zh { "等數據" } else { "waiting" }.to_string()
                } else {
                    signed_usd(s.cum)
                }
            }
            DataCard::Oi => {
                let notional = oi_notional(m.open_interest, m.price);
                if notional > 0.0 {
                    fmt_usd(notional)
                } else {
                    "—".to_string()
                }
            }
            DataCard::Trades => {
                let max = merged_trades
                    .iter()
                    .map(|t| t.px * t.sz)
                    .fold(0.0f64, f64::max);
                if max > 0.0 {
                    fmt_usd(max)
                } else {
                    if zh { "等數據" } else { "waiting" }.to_string()
                }
            }
            DataCard::Screener => {
                let n = self.universe().len();
                if zh { format!("{n}幣") } else { format!("{n} coins") }
            }
            DataCard::Funding => {
                format!("1h {:+.3}%", m.funding * 100.0)
            }
        }
    }

    /// Bottom six-cell strip + floating hover card
    /// (2.10.32, Yip: "卡片類 懸浮 把空間讓出來 給
    /// 三件套" / "下面6個 分6格 鼠標懸浮show"). The
    /// strip splits into six equal cells in the user's
    /// order; hovering a cell floats that card above
    /// the strip (overlay -- the trio never moves and
    /// the strip stays hoverable). Hover feel is the
    /// model::CardHover state machine: 90ms dwell to
    /// open, instant switch between cells, pointer
    /// into the card keeps it open, 150ms grace on
    /// leave, and any other floating layer (picker /
    /// menu / context) blocks it outright.
    pub(crate) fn ui_data_card_strip(
        &mut self,
        ui: &mut egui::Ui,
        strip: Rect,
        bounds: Rect,
        pal: &theme::Palette,
        zh: bool,
        m: &Market,
        merged_trades: &[TradePrint],
        combo: &str,
    ) {
        use hyperliquid_terminal::model::{card_float_rect, card_strip_cells};
        let ctx = ui.ctx().clone();
        let cards = self.data_cards.strip_cards();
        let cell_tuples = card_strip_cells(
            (strip.left(), strip.top(), strip.width(), strip.height()),
            8.0,
        );
        let cells: [Rect; 6] = cell_tuples.map(|(x, y, w, h)| {
            Rect::from_min_size(egui::pos2(x, y), Vec2::new(w, h))
        });
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let cell_hover = pointer.and_then(|p| {
            cells
                .iter()
                .position(|c| c.contains(p))
                .map(|i| cards[i])
        });
        // Keep-open region: the open card itself plus
        // the bridge gap between card bottom and strip
        // top, so moving up from cell to card never
        // crosses a dead zone.
        let float_rect_of = |card: DataCard| -> Rect {
            let i = cards.iter().position(|c| *c == card).unwrap_or(0);
            let (x, y, w, h) = card_float_rect(
                cell_tuples[i],
                strip.top(),
                (bounds.left(), bounds.top(), bounds.width(), bounds.height()),
                8.0,
            );
            Rect::from_min_size(egui::pos2(x, y), Vec2::new(w, h))
        };
        let in_float = match (pointer, self.data_hover.open) {
            (Some(p), Some(open)) => {
                let fr = float_rect_of(open);
                let bridge = Rect::from_min_max(
                    egui::pos2(fr.left(), fr.bottom()),
                    egui::pos2(fr.right(), strip.top()),
                );
                fr.contains(p) || bridge.contains(p)
            }
            _ => false,
        };
        let blocked = other_floating_layer_open(&ctx);
        let now = ctx.input(|i| i.time);
        let mut open = self.data_hover.update(cell_hover, in_float, blocked, now);
        if let Some(pin) = self.data_hover_pin {
            if !blocked {
                self.data_hover.open = Some(pin);
                open = Some(pin);
            }
        }
        set_data_card_float_open(&ctx, open.is_some());
        // Wake exactly when a dwell/grace transition is
        // due; no spin while the pointer rests inside.
        let transition_pending = (open.is_none() && cell_hover.is_some())
            || (open.is_some() && cell_hover.is_none() && !in_float);
        if transition_pending {
            if let Some(d) = self.data_hover.pending_in(now) {
                ctx.request_repaint_after(Duration::from_secs_f64(d.max(0.001)));
            }
        }

        // ---- Strip cells: name + tiny status, one
        // frame each (radius 8), open cell accent.
        let painter = ui.painter_at(strip.expand(2.0));
        for (i, card) in cards.iter().enumerate() {
            let cell = cells[i];
            let is_open = open == Some(*card);
            let is_hover = cell_hover == Some(*card);
            let (fill, border, name_col) = if is_open {
                (pal.active_bg, pal.accent, pal.text)
            } else if is_hover {
                (pal.hover_bg, pal.border, pal.text)
            } else {
                (pal.cell_bg, pal.hairline, pal.muted)
            };
            painter.rect(
                cell,
                egui::Rounding::same(8),
                fill,
                egui::Stroke::new(1.0, border),
                egui::StrokeKind::Inside,
            );
            painter.text(
                egui::pos2(cell.left() + 12.0, cell.center().y),
                egui::Align2::LEFT_CENTER,
                card_chip(*card, zh),
                egui::FontId::proportional(13.0),
                name_col,
            );
            // Status only when the cell is wide enough
            // to hold it whole -- never truncated,
            // never crowding the name.
            if cell.width() >= 150.0 {
                let status = self.card_strip_status(*card, zh, m, merged_trades);
                let status_col = match card {
                    DataCard::Cvd => {
                        let s = cvd_summary(merged_trades);
                        if s.n > 0 && s.cum >= 0.0 { pal.up } else if s.n > 0 { pal.down } else { pal.faint }
                    }
                    DataCard::Funding => {
                        if m.funding >= 0.0 { pal.up } else { pal.down }
                    }
                    DataCard::Liq if !self.of_sources[0].enabled => pal.faint,
                    _ => pal.faint,
                };
                painter.text(
                    egui::pos2(cell.right() - 10.0, cell.center().y),
                    egui::Align2::RIGHT_CENTER,
                    status,
                    egui::FontId::proportional(10.5),
                    status_col,
                );
            }
        }

        // ---- Floating card: Foreground overlay above
        // the strip, clamped in bounds, soft shadow +
        // raised surface (the floating-layer language),
        // 180ms entrance fade like menus/popups.
        let Some(open_card) = open else { return };
        let rect = float_rect_of(open_card);
        let opened_at: f64 = ctx.data_mut(|d| {
            let id = egui::Id::new("data_card_float_since");
            let v = d.get_temp_mut_or_insert_with(id, || (open_card.index(), now));
            if v.0 != open_card.index() {
                *v = (open_card.index(), now);
            }
            v.1
        });
        let fx = anim::entrance((now - opened_at) as f32);
        if fx < 1.0 {
            ctx.request_repaint();
        }
        let seed = env_override("OF_SEED").as_deref() == Some("1");
        let meta_age = self.last_meta_ok.map(|t| t.elapsed().as_secs());
        let mut action: Option<CardAction> = None;
        egui::Area::new(egui::Id::new("data_card_float"))
            .order(egui::Order::Foreground)
            .fixed_pos(rect.min)
            .show(&ctx, |ui| {
                ui.set_opacity(0.45 + 0.55 * fx);
                let (card_rect, _) =
                    ui.allocate_exact_size(rect.size(), egui::Sense::hover());
                action = self.draw_data_card(
                    ui, card_rect, pal, zh, open_card, m, merged_trades, combo, seed,
                    meta_age, fx,
                );
            });
        match action {
            Some(CardAction::Move(card, dir)) => {
                if self.data_cards.move_card(card, dir) {
                    self.save_data_cards();
                }
            }
            Some(CardAction::PickCoin(coin)) => self.focus_data_coin(&coin),
            None => {}
        }
    }

    /// OI session sampling: while the Data page is
    /// open, sample the focus coin's OI notional every
    /// 5s (cap 720 = 1h). Coin change clears history
    /// (clear_of_all); labelled session-only on the card.
    pub(crate) fn sample_oi(&mut self, m: &Market) {
        if self.oi_coin != m.coin {
            self.oi_coin = m.coin.clone();
            self.oi_hist.clear();
            self.oi_last_sample = None;
        }
        let due = self
            .oi_last_sample
            .map(|t| t.elapsed() >= Duration::from_secs(5))
            .unwrap_or(true);
        if due && m.open_interest > 0.0 && m.price > 0.0 {
            self.oi_hist.push_back((
                now_ms(),
                oi_notional(m.open_interest, m.price),
                m.open_interest,
            ));
            while self.oi_hist.len() > 720 {
                self.oi_hist.pop_front();
            }
            self.oi_last_sample = Some(Instant::now());
        }
    }

    /// The floating hover card (2.10.32): raised
    /// surface + soft shadow + one radius-8 frame --
    /// the same floating-layer language as menus and
    /// the ticker hover card. Content is the 2.10.31
    /// card unchanged (title, intro, source + age,
    /// honest empty states); `fx` is the entrance
    /// progress driving the shadow strength.
    fn draw_data_card(
        &self,
        ui: &mut egui::Ui,
        rect: Rect,
        pal: &theme::Palette,
        zh: bool,
        card: DataCard,
        m: &Market,
        merged_trades: &[TradePrint],
        combo: &str,
        seed: bool,
        meta_age: Option<u64>,
        fx: f32,
    ) -> Option<CardAction> {
        let painter = ui.painter_at(rect.expand(16.0));
        anim::soft_shadow(&painter, rect, fx);
        painter.rect(
            rect,
            egui::Rounding::same(8),
            pal.raised_bg,
            egui::Stroke::new(1.0, pal.border),
            egui::StrokeKind::Inside,
        );
        let inner = rect.shrink2(Vec2::new(12.0, 8.0));
        // Header: title left, reorder chevrons right.
        painter.text(
            egui::pos2(inner.left(), inner.top() + 9.0),
            egui::Align2::LEFT_CENTER,
            card_title(card, zh),
            egui::FontId::proportional(13.5),
            pal.text,
        );
        let mut action = None;
        for (k, dir) in [(-1i32), 1].iter().enumerate() {
            let btn = Rect::from_min_size(
                egui::pos2(inner.right() - 48.0 + k as f32 * 26.0, inner.top()),
                Vec2::new(22.0, 20.0),
            );
            let resp = ui
                .interact(
                    btn,
                    ui.id().with(("data-card-move", card.index(), k)),
                    egui::Sense::click(),
                )
                .hover_text_top(if zh {
                    "調序：同隔籬格交換位置（自動保存）"
                } else {
                    "Reorder: swap with the neighbouring cell (auto-saved)"
                });
            let (fill, border) = if resp.hovered() {
                (pal.hover_bg, pal.border)
            } else {
                (pal.inset_bg, pal.hairline)
            };
            painter.rect(
                btn,
                egui::Rounding::same(8),
                fill,
                egui::Stroke::new(1.0, border),
                egui::StrokeKind::Inside,
            );
            // Vector chevron, no glyph dependency.
            let c = btn.center();
            let s = if *dir < 0 { 1.0 } else { -1.0 };
            let pts = [
                egui::pos2(c.x + 3.0 * s, c.y - 5.0),
                egui::pos2(c.x - 3.0 * s, c.y),
                egui::pos2(c.x + 3.0 * s, c.y + 5.0),
            ];
            painter.add(egui::Shape::line(
                pts.to_vec(),
                egui::Stroke::new(1.6, pal.muted),
            ));
            if resp.clicked() {
                action = Some(CardAction::Move(card, *dir));
            }
        }
        // Intro line: what it shows, what up/down means.
        painter.text(
            egui::pos2(inner.left(), inner.top() + 28.0),
            egui::Align2::LEFT_CENTER,
            card_intro(card, zh),
            egui::FontId::proportional(11.0),
            pal.faint,
        );
        let body = Rect::from_min_max(
            egui::pos2(inner.left(), inner.top() + 37.0),
            inner.max,
        );
        let body_action = match card {
            DataCard::Liq => self.card_liq(ui, &painter, body, pal, zh, seed),
            DataCard::Cvd => self.card_cvd(&painter, body, pal, zh, merged_trades, combo),
            DataCard::Oi => self.card_oi(&painter, body, pal, zh, m, seed, meta_age),
            DataCard::Trades => {
                self.card_trades(&painter, body, pal, zh, merged_trades, combo)
            }
            DataCard::Screener => self.card_screener(ui, &painter, body, pal, zh, meta_age),
            DataCard::Funding => {
                self.card_funding(ui, &painter, body, pal, zh, m, meta_age)
            }
        };
        action.or(body_action)
    }

    fn card_source_line(
        &self,
        painter: &egui::Painter,
        body: Rect,
        pal: &theme::Palette,
        text: &str,
    ) {
        painter.text(
            egui::pos2(body.left(), body.bottom() - 7.0),
            egui::Align2::LEFT_CENTER,
            text,
            egui::FontId::proportional(10.5),
            pal.faint,
        );
    }

    fn card_empty(
        &self,
        painter: &egui::Painter,
        body: Rect,
        pal: &theme::Palette,
        text: &str,
    ) {
        painter.text(
            egui::pos2(body.left(), body.top() + 14.0),
            egui::Align2::LEFT_CENTER,
            text,
            egui::FontId::proportional(12.0),
            pal.muted,
        );
    }

    fn card_liq(
        &self,
        _ui: &mut egui::Ui,
        painter: &egui::Painter,
        body: Rect,
        pal: &theme::Palette,
        zh: bool,
        seed: bool,
    ) -> Option<CardAction> {
        let bn_on = self.of_sources[0].enabled;
        if !bn_on && !seed {
            self.card_empty(
                painter,
                body,
                pal,
                if zh {
                    "未訂閱：開 BN 來源先接 forceOrder 真爆倉流"
                } else {
                    "Not subscribed: enable the BN source for the forceOrder feed"
                },
            );
            painter.text(
                egui::pos2(body.left(), body.top() + 34.0),
                egui::Align2::LEFT_CENTER,
                if zh {
                    "替代睇法：Footprint 紫塊＝大單聚集位置（唔係爆倉）"
                } else {
                    "Meanwhile: purple footprint blocks mark big clusters (not liquidations)"
                },
                egui::FontId::proportional(11.0),
                pal.faint,
            );
            self.card_source_line(
                painter,
                body,
                pal,
                if zh { "來源 BN forceOrder · 未連" } else { "Source BN forceOrder · off" },
            );
            return None;
        }
        let prints: Vec<_> = self.liq_prints.iter().copied().collect();
        let (long_usd, short_usd, n) = liq_summary(&prints, now_ms(), 3_600_000);
        let mut y = body.top() + 11.0;
        let stat = |painter: &egui::Painter, x: f32, y: f32, label: &str, val: String, col: egui::Color32| {
            painter.text(
                egui::pos2(x, y),
                egui::Align2::LEFT_CENTER,
                label,
                egui::FontId::proportional(11.0),
                pal.faint,
            );
            painter.text(
                egui::pos2(x, y + 19.0),
                egui::Align2::LEFT_CENTER,
                val,
                egui::FontId::proportional(16.0),
                col,
            );
        };
        let col_w = body.width() / 3.0;
        stat(
            painter,
            body.left(),
            y,
            if zh { "1h 多頭爆倉" } else { "1h long liq" },
            fmt_usd(long_usd),
            pal.down,
        );
        stat(
            painter,
            body.left() + col_w,
            y,
            if zh { "1h 空頭爆倉" } else { "1h short liq" },
            fmt_usd(short_usd),
            pal.up,
        );
        stat(
            painter,
            body.left() + col_w * 2.0,
            y,
            if zh { "1h 筆數" } else { "1h prints" },
            n.to_string(),
            pal.text,
        );
        y += 42.0;
        if prints.is_empty() {
            let msg = match self.liq_status {
                1 => {
                    if zh {
                        "已連 BN forceOrder，等爆倉事件（無事件＝暫時無大爆倉推送）"
                    } else {
                        "Connected to BN forceOrder, awaiting liquidation events"
                    }
                }
                2 => {
                    if zh {
                        "BN forceOrder 斷線重連中"
                    } else {
                        "BN forceOrder down, retrying"
                    }
                }
                _ => {
                    if zh {
                        "連緊 BN forceOrder…"
                    } else {
                        "Connecting to BN forceOrder..."
                    }
                }
            };
            painter.text(
                egui::pos2(body.left(), y + 6.0),
                egui::Align2::LEFT_CENTER,
                msg,
                egui::FontId::proportional(11.5),
                pal.muted,
            );
        } else {
            let rows = ((body.bottom() - 18.0 - y) / 17.0).floor().max(0.0) as usize;
            for p in prints.iter().rev().take(rows) {
                let (label, col) = if p.long_liquidated {
                    (if zh { "多爆" } else { "LONG" }, pal.down)
                } else {
                    (if zh { "空爆" } else { "SHORT" }, pal.up)
                };
                painter.text(
                    egui::pos2(body.left(), y + 8.0),
                    egui::Align2::LEFT_CENTER,
                    fmt_ts_tz(p.ts, self.settings.clock_tz_min, "%H:%M:%S"),
                    egui::FontId::monospace(11.0),
                    pal.faint,
                );
                painter.text(
                    egui::pos2(body.left() + 66.0, y + 8.0),
                    egui::Align2::LEFT_CENTER,
                    label,
                    egui::FontId::proportional(11.5),
                    col,
                );
                painter.text(
                    egui::pos2(body.left() + 118.0, y + 8.0),
                    egui::Align2::LEFT_CENTER,
                    fmt_price(p.px),
                    egui::FontId::monospace(11.5),
                    pal.muted,
                );
                painter.text(
                    egui::pos2(body.right(), y + 8.0),
                    egui::Align2::RIGHT_CENTER,
                    fmt_usd(p.notional()),
                    egui::FontId::monospace(12.0),
                    pal.text,
                );
                y += 17.0;
            }
        }
        let age = self.liq_last_at.map(|t| t.elapsed().as_secs());
        let status = match self.liq_status {
            1 => if zh { "已連" } else { "live" },
            2 => if zh { "斷線" } else { "down" },
            _ => if zh { "連緊" } else { "connecting" },
        };
        let note = if self.liq_note.is_empty() {
            String::new()
        } else {
            format!(" · {}", self.liq_note)
        };
        self.card_source_line(
            painter,
            body,
            pal,
            &format!(
                "{} BN forceOrder · {status} · {}{note}{}",
                if zh { "來源" } else { "Source" },
                age_label(age, zh),
                if seed {
                    if zh { " · 合成預覽" } else { " · synthetic preview" }
                } else {
                    ""
                }
            ),
        );
        None
    }

    fn card_cvd(
        &self,
        painter: &egui::Painter,
        body: Rect,
        pal: &theme::Palette,
        zh: bool,
        trades: &[TradePrint],
        combo: &str,
    ) -> Option<CardAction> {
        let s = cvd_summary(trades);
        if s.n == 0 {
            self.card_empty(
                painter,
                body,
                pal,
                if zh {
                    "等成交數據…（開來源後累積）"
                } else {
                    "Awaiting trades (accumulates once a source is on)"
                },
            );
            self.card_source_line(
                painter,
                body,
                pal,
                &format!("{} {combo}", if zh { "來源" } else { "Source" }),
            );
            return None;
        }
        let col = if s.cum >= 0.0 { pal.up } else { pal.down };
        painter.text(
            egui::pos2(body.left(), body.top() + 13.0),
            egui::Align2::LEFT_CENTER,
            signed_usd(s.cum),
            egui::FontId::proportional(19.0),
            col,
        );
        painter.text(
            egui::pos2(body.right(), body.top() + 13.0),
            egui::Align2::RIGHT_CENTER,
            format!(
                "{} {} · {} {} · {} {}",
                if zh { "買" } else { "buy" },
                fmt_usd(s.buy_notional),
                if zh { "賣" } else { "sell" },
                fmt_usd(s.sell_notional),
                s.n,
                if zh { "筆" } else { "prints" }
            ),
            egui::FontId::proportional(11.0),
            pal.muted,
        );
        // Bucket span: aim ~48 buckets over the trade
        // window; label the bucket honestly.
        let (t0, t1) = trades
            .iter()
            .map(|t| t.ts)
            .fold((i64::MAX, i64::MIN), |(a, b), ts| (a.min(ts), b.max(ts)));
        let span = (t1 - t0).max(1);
        let want_bucket = (span / 48).max(1_000);
        let bucket_ms = [1_000i64, 5_000, 15_000, 30_000, 60_000, 300_000, 900_000, 3_600_000]
            .into_iter()
            .find(|b| *b >= want_bucket)
            .unwrap_or(3_600_000);
        let series = cvd_series(trades, bucket_ms);
        let chart = Rect::from_min_max(
            egui::pos2(body.left(), body.top() + 30.0),
            egui::pos2(body.right(), body.bottom() - 20.0),
        );
        draw_sparkline(
            painter,
            chart,
            &series.iter().map(|(_, v)| *v).collect::<Vec<_>>(),
            col,
            pal,
            true,
        );
        self.card_source_line(
            painter,
            body,
            pal,
            &format!(
                "{} {combo} · {} {}s{}",
                if zh { "來源" } else { "Source" },
                if zh { "桶" } else { "bucket" },
                bucket_ms / 1000,
                if zh { " · 窗內累積" } else { " · window cumulative" }
            ),
        );
        None
    }

    fn card_oi(
        &self,
        painter: &egui::Painter,
        body: Rect,
        pal: &theme::Palette,
        zh: bool,
        m: &Market,
        seed: bool,
        meta_age: Option<u64>,
    ) -> Option<CardAction> {
        let notional = oi_notional(m.open_interest, m.price);
        if notional <= 0.0 {
            self.card_empty(
                painter,
                body,
                pal,
                if zh { "未有 OI 數據" } else { "No OI data yet" },
            );
            self.card_source_line(
                painter,
                body,
                pal,
                &format!("{} HL meta · {}", if zh { "來源" } else { "Source" }, age_label(meta_age, zh)),
            );
            return None;
        }
        painter.text(
            egui::pos2(body.left(), body.top() + 13.0),
            egui::Align2::LEFT_CENTER,
            fmt_usd(notional),
            egui::FontId::proportional(19.0),
            pal.text,
        );
        let hist: Vec<(i64, f64, f64)> = self.oi_hist.iter().copied().collect();
        let change = match (hist.first(), hist.last()) {
            (Some(f), Some(l)) if hist.len() >= 2 => oi_change_pct(f.1, l.1),
            _ => None,
        };
        let right = match change {
            Some(c) => format!(
                "session {:+.2}% · {} {}",
                c,
                hist.len(),
                if zh { "採樣" } else { "samples" }
            ),
            None => {
                if zh {
                    "session 採樣中…".to_string()
                } else {
                    "session sampling...".to_string()
                }
            }
        };
        painter.text(
            egui::pos2(body.right(), body.top() + 13.0),
            egui::Align2::RIGHT_CENTER,
            right,
            egui::FontId::proportional(11.5),
            match change {
                Some(c) if c >= 0.0 => pal.up,
                Some(_) => pal.down,
                None => pal.muted,
            },
        );
        painter.text(
            egui::pos2(body.left(), body.top() + 32.0),
            egui::Align2::LEFT_CENTER,
            format!(
                "{} {} {}",
                fmt_notional(m.open_interest),
                m.short_name(),
                if zh { "· Data 頁開住先採樣，切幣清歷史" } else { "· sampled while Data is open, resets on coin change" }
            ),
            egui::FontId::proportional(11.0),
            pal.muted,
        );
        if hist.len() >= 2 {
            let chart = Rect::from_min_max(
                egui::pos2(body.left(), body.top() + 44.0),
                egui::pos2(body.right(), body.bottom() - 20.0),
            );
            draw_sparkline(
                painter,
                chart,
                &hist.iter().map(|(_, v, _)| *v).collect::<Vec<_>>(),
                pal.accent,
                pal,
                false,
            );
        }
        self.card_source_line(
            painter,
            body,
            pal,
            &format!(
                "{} HL meta · {}{}",
                if zh { "來源" } else { "Source" },
                age_label(meta_age, zh),
                if seed {
                    if zh { " · 合成預覽" } else { " · synthetic preview" }
                } else {
                    ""
                }
            ),
        );
        None
    }

    fn card_trades(
        &self,
        painter: &egui::Painter,
        body: Rect,
        pal: &theme::Palette,
        zh: bool,
        trades: &[TradePrint],
        combo: &str,
    ) -> Option<CardAction> {
        let rows_cap = (((body.bottom() - 20.0 - body.top()) / 17.0).floor() as usize)
            .saturating_sub(1)
            .max(1);
        let (top, median, threshold) = big_trades(trades, rows_cap.min(8));
        if top.is_empty() {
            self.card_empty(
                painter,
                body,
                pal,
                if zh {
                    "等成交數據…（開來源後累積）"
                } else {
                    "Awaiting trades (accumulates once a source is on)"
                },
            );
            self.card_source_line(
                painter,
                body,
                pal,
                &format!("{} {combo}", if zh { "來源" } else { "Source" }),
            );
            return None;
        }
        let mut y = body.top() + 9.0;
        for t in &top {
            let notional = t.px * t.sz;
            let big = notional >= threshold;
            painter.text(
                egui::pos2(body.left(), y),
                egui::Align2::LEFT_CENTER,
                fmt_ts_tz(t.ts, self.settings.clock_tz_min, "%H:%M:%S"),
                egui::FontId::monospace(11.0),
                pal.faint,
            );
            painter.circle_filled(
                egui::pos2(body.left() + 72.0, y),
                3.5,
                orderflow::src_edge_color(t.src),
            );
            painter.text(
                egui::pos2(body.left() + 82.0, y),
                egui::Align2::LEFT_CENTER,
                hyperliquid_terminal::model::OfSource::from_index(t.src as usize).label(),
                egui::FontId::proportional(10.5),
                pal.muted,
            );
            painter.text(
                egui::pos2(body.left() + 122.0, y),
                egui::Align2::LEFT_CENTER,
                fmt_price(t.px),
                egui::FontId::monospace(11.5),
                pal.muted,
            );
            painter.text(
                egui::pos2(body.right() - 52.0, y),
                egui::Align2::RIGHT_CENTER,
                fmt_usd(notional),
                egui::FontId::monospace(12.0),
                if big {
                    egui::Color32::from_rgb(192, 132, 252)
                } else {
                    pal.text
                },
            );
            painter.text(
                egui::pos2(body.right(), y),
                egui::Align2::RIGHT_CENTER,
                if t.buy {
                    if zh { "買" } else { "BUY" }
                } else if zh {
                    "賣"
                } else {
                    "SELL"
                },
                egui::FontId::proportional(11.5),
                if t.buy { pal.up } else { pal.down },
            );
            y += 17.0;
        }
        self.card_source_line(
            painter,
            body,
            pal,
            &format!(
                "{} {combo} · {} {} · {} {} ({})",
                if zh { "來源" } else { "Source" },
                if zh { "中位" } else { "median" },
                fmt_usd(median),
                if zh { "紫≥8×中位" } else { "purple ≥8x median" },
                if threshold.is_finite() {
                    fmt_usd(threshold)
                } else {
                    "—".to_string()
                },
                if zh { "未校準" } else { "uncalibrated" }
            ),
        );
        None
    }

    fn universe(&self) -> Vec<Market> {
        if self.all_markets.is_empty() {
            self.markets.clone()
        } else {
            self.all_markets.iter().map(|t| t.market.clone()).collect()
        }
    }

    fn card_screener(
        &self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        body: Rect,
        pal: &theme::Palette,
        zh: bool,
        meta_age: Option<u64>,
    ) -> Option<CardAction> {
        let universe = self.universe();
        let rows_cap = (((body.bottom() - 20.0 - body.top()) / 18.0).floor() as usize).max(1);
        let rows = screener_rank(&universe, rows_cap.min(8));
        if rows.is_empty() {
            self.card_empty(
                painter,
                body,
                pal,
                if zh { "等全市場數據…" } else { "Awaiting market data..." },
            );
            return None;
        }
        let mut action = None;
        let mut y = body.top();
        for row in &rows {
            let rect = Rect::from_min_size(
                egui::pos2(body.left() - 6.0, y),
                Vec2::new(body.width() + 12.0, 18.0),
            );
            let resp = ui
                .interact(
                    rect,
                    ui.id().with(("data-card-screener", &row.coin)),
                    egui::Sense::click(),
                )
                .hover_text_top(if zh {
                    format!("跳去 {}（留喺 Data 頁）", row.coin)
                } else {
                    format!("Jump to {} (stays on Data)", row.coin)
                });
            if resp.hovered() {
                painter.rect_filled(rect, egui::Rounding::same(8), pal.hover_bg);
            }
            let cy = y + 9.0;
            painter.text(
                egui::pos2(body.left(), cy),
                egui::Align2::LEFT_CENTER,
                &row.coin,
                egui::FontId::proportional(12.0),
                pal.text,
            );
            painter.text(
                egui::pos2(body.left() + body.width() * 0.38, cy),
                egui::Align2::RIGHT_CENTER,
                format!("24h {:+.2}%", row.chg24_pct),
                egui::FontId::monospace(11.5),
                if row.chg24_pct >= 0.0 { pal.up } else { pal.down },
            );
            painter.text(
                egui::pos2(body.left() + body.width() * 0.62, cy),
                egui::Align2::RIGHT_CENTER,
                fmt_usd(row.day_volume),
                egui::FontId::monospace(11.5),
                pal.muted,
            );
            painter.text(
                egui::pos2(body.left() + body.width() * 0.84, cy),
                egui::Align2::RIGHT_CENTER,
                format!("{:+.4}%", row.funding * 100.0),
                egui::FontId::monospace(11.0),
                pal.muted,
            );
            // Score bar at the right edge.
            let bar = Rect::from_min_size(
                egui::pos2(body.right() - 34.0, cy - 3.0),
                Vec2::new(34.0, 6.0),
            );
            painter.rect_filled(bar, egui::Rounding::same(3), pal.inset_bg);
            let filled = Rect::from_min_size(
                bar.min,
                Vec2::new(bar.width() * row.score.clamp(0.0, 1.0) as f32, bar.height()),
            );
            painter.rect_filled(filled, egui::Rounding::same(3), pal.accent);
            if resp.clicked() {
                action = Some(CardAction::PickCoin(row.coin.clone()));
            }
            y += 18.0;
        }
        self.card_source_line(
            painter,
            body,
            pal,
            &format!(
                "{} HL {} {} · {} · {}",
                if zh { "來源" } else { "Source" },
                universe.len(),
                if zh { "幣" } else { "coins" },
                age_label(meta_age, zh),
                if zh {
                    "分＝|24h%|50%+量30%+|資金費|20% 百分位（未校準）"
                } else {
                    "score = |24h%| 50% + vol 30% + |funding| 20% pctile (uncalibrated)"
                }
            ),
        );
        action
    }

    fn card_funding(
        &self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        body: Rect,
        pal: &theme::Palette,
        zh: bool,
        m: &Market,
        meta_age: Option<u64>,
    ) -> Option<CardAction> {
        let (h1, h8, apr) = funding_rates(m.funding);
        let col = if m.funding >= 0.0 { pal.up } else { pal.down };
        let col_w = body.width() / 3.0;
        for (i, (label, val)) in [
            (if zh { "1h 資金費" } else { "1h funding" }, h1),
            (if zh { "8h 等值" } else { "8h equiv" }, h8),
            ("APR", apr),
        ]
        .iter()
        .enumerate()
        {
            let x = body.left() + col_w * i as f32;
            painter.text(
                egui::pos2(x, body.top() + 9.0),
                egui::Align2::LEFT_CENTER,
                *label,
                egui::FontId::proportional(11.0),
                pal.faint,
            );
            painter.text(
                egui::pos2(x, body.top() + 28.0),
                egui::Align2::LEFT_CENTER,
                format!("{:+.4}%", val * 100.0),
                egui::FontId::monospace(14.5),
                col,
            );
        }
        let secs = secs_to_next_funding(now_ms());
        let payer = if m.funding > 0.0 {
            if zh { "多頭俾空頭" } else { "longs pay shorts" }
        } else if m.funding < 0.0 {
            if zh { "空頭俾多頭" } else { "shorts pay longs" }
        } else if zh {
            "資金費零"
        } else {
            "funding flat"
        };
        painter.text(
            egui::pos2(body.left(), body.top() + 46.0),
            egui::Align2::LEFT_CENTER,
            format!(
                "{} · {} {:02}:{:02} · {}",
                payer,
                if zh { "下次結算" } else { "next settlement" },
                secs / 60,
                secs % 60,
                if zh { "跨所未接，只 HL" } else { "HL only, no cross-venue feed" }
            ),
            egui::FontId::proportional(11.0),
            pal.muted,
        );
        // Where to send money to earn the fee (2.10.43,
        // Yip: "資金費卡建議把錢送去哪裏賺費用，結算前
        // 半小時開始列出"): the ranked suggestion list
        // only appears inside the last 30 minutes before
        // the hourly settlement; before the window the
        // card counts down to it instead of listing
        // rates that still have time to flip. Each row:
        // side that receives, hourly rate, fee per $10k
        // notional over one settlement, 24h volume (thin
        // markets flagged, never hidden). Click jumps.
        // Preview hook: HLTERMINAL_FUNDING_WINDOW=1 with
        // SHOT_OFFLINE pins the window open for shots.
        let force_window = env_override("FUNDING_WINDOW").as_deref() == Some("1")
            && env_override("SHOT_OFFLINE").as_deref() == Some("1");
        let secs = if force_window { secs.min(25 * 60) } else { secs };
        let mut action = None;
        let mut y = body.top() + 54.0;
        if !funding_suggest_window(secs) {
            let wait = secs - FUNDING_SUGGEST_WINDOW_SECS;
            painter.text(
                egui::pos2(body.left(), y + 9.0),
                egui::Align2::LEFT_CENTER,
                if zh {
                    format!(
                        "收費去向：結算前30分鐘開始列出（仲有 {:02}:{:02} 入窗）",
                        wait / 60,
                        wait % 60
                    )
                } else {
                    format!(
                        "Fee destinations list from 30m before settlement (window in {:02}:{:02})",
                        wait / 60,
                        wait % 60
                    )
                },
                egui::FontId::proportional(11.5),
                pal.muted,
            );
            painter.text(
                egui::pos2(body.left(), y + 27.0),
                egui::Align2::LEFT_CENTER,
                if zh {
                    "太早列冇意思：費率結算前可以反轉"
                } else {
                    "Earlier is noise: the rate can flip before settlement"
                },
                egui::FontId::proportional(11.0),
                pal.faint,
            );
        } else {
            painter.text(
                egui::pos2(body.left(), y + 8.0),
                egui::Align2::LEFT_CENTER,
                if zh {
                    format!(
                        "去邊度收費（結算仲有 {:02}:{:02} · 按收費率排）",
                        secs / 60,
                        secs % 60
                    )
                } else {
                    format!(
                        "Where to earn the fee (settles in {:02}:{:02}, by earn rate)",
                        secs / 60,
                        secs % 60
                    )
                },
                egui::FontId::proportional(11.5),
                pal.text,
            );
            y += 20.0;
            let universe = self.universe();
            let rows_cap = (((body.bottom() - 18.0 - y) / 19.0).floor() as usize)
                .clamp(1, 8);
            let rows = funding_suggestions(&universe, rows_cap);
            if rows.is_empty() {
                painter.text(
                    egui::pos2(body.left(), y + 9.0),
                    egui::Align2::LEFT_CENTER,
                    if zh { "全市場未有非零資金費" } else { "No non-zero funding in the market" },
                    egui::FontId::proportional(11.5),
                    pal.muted,
                );
            }
            for (i, row) in rows.iter().enumerate() {
                let rect = Rect::from_min_size(
                    egui::pos2(body.left(), y),
                    Vec2::new(body.width(), 18.0),
                );
                let resp = ui
                    .interact(
                        rect,
                        ui.id().with(("data-card-funding", &row.coin)),
                        egui::Sense::click(),
                    )
                    .hover_text_top(if zh {
                        format!("跳去 {}（留喺 Data 頁）", row.coin)
                    } else {
                        format!("Jump to {} (stays on Data)", row.coin)
                    });
                if resp.hovered() {
                    painter.rect(
                        rect,
                        egui::Rounding::same(8),
                        pal.hover_bg,
                        egui::Stroke::new(1.0, pal.hairline),
                        egui::StrokeKind::Inside,
                    );
                }
                let cy = rect.center().y;
                let side = if row.long_receives {
                    if zh { "做多收" } else { "LONG earns" }
                } else if zh {
                    "做空收"
                } else {
                    "SHORT earns"
                };
                let thin = row.day_volume < 1_000_000.0;
                // Fixed columns from the row width: rank+coin
                // left, side, rate, earn/$10k, volume right.
                let w = body.width();
                painter.text(
                    egui::pos2(body.left() + 4.0, cy),
                    egui::Align2::LEFT_CENTER,
                    format!("{}. {}", i + 1, row.coin),
                    egui::FontId::monospace(11.5),
                    pal.text,
                );
                painter.text(
                    egui::pos2(body.left() + w * 0.30, cy),
                    egui::Align2::LEFT_CENTER,
                    side,
                    egui::FontId::proportional(11.5),
                    if row.long_receives { pal.up } else { pal.down },
                );
                painter.text(
                    egui::pos2(body.left() + w * 0.50, cy),
                    egui::Align2::RIGHT_CENTER,
                    format!("{:+.3}%", row.funding * 100.0),
                    egui::FontId::monospace(11.5),
                    if row.funding >= 0.0 { pal.up } else { pal.down },
                );
                painter.text(
                    egui::pos2(body.left() + w * 0.72, cy),
                    egui::Align2::RIGHT_CENTER,
                    if zh {
                        format!("收${:.2}/10k", row.earn_per_10k)
                    } else {
                        format!("${:.2}/$10k", row.earn_per_10k)
                    },
                    egui::FontId::monospace(11.5),
                    pal.text,
                );
                painter.text(
                    egui::pos2(body.right() - 4.0, cy),
                    egui::Align2::RIGHT_CENTER,
                    if thin {
                        if zh {
                            format!("量{}·薄", fmt_usd(row.day_volume))
                        } else {
                            format!("vol {} thin", fmt_usd(row.day_volume))
                        }
                    } else if zh {
                        format!("量{}", fmt_usd(row.day_volume))
                    } else {
                        format!("vol {}", fmt_usd(row.day_volume))
                    },
                    egui::FontId::monospace(10.5),
                    if thin { pal.down } else { pal.faint },
                );
                if resp.clicked() {
                    action = Some(CardAction::PickCoin(row.coin.clone()));
                }
                y += 19.0;
            }
        }
        self.card_source_line(
            painter,
            body,
            pal,
            &format!(
                "{} HL meta · {} · {}",
                if zh { "來源" } else { "Source" },
                age_label(meta_age, zh),
                if zh { "未計手續費/滑點/價差，費率可變，唔係投資建議" } else { "Before fees/slippage/basis; rate can move; not advice" }
            ),
        );
        action
    }
}

enum CardAction {
    Move(DataCard, i32),
    PickCoin(String),
}

/// Sparkline with honest scaling: CVD keeps a visible
/// zero line and symmetric range; OI uses its own
/// min/max (labelled by the change % beside it).
fn draw_sparkline(
    painter: &egui::Painter,
    rect: Rect,
    values: &[f64],
    col: egui::Color32,
    pal: &theme::Palette,
    zero_based: bool,
) {
    if values.len() < 2 || rect.width() < 20.0 || rect.height() < 12.0 {
        return;
    }
    let (lo, hi) = if zero_based {
        let m = values.iter().fold(0.0f64, |a, v| a.max(v.abs())).max(1.0);
        (-m, m)
    } else {
        let lo = values.iter().fold(f64::MAX, |a, v| a.min(*v));
        let hi = values.iter().fold(f64::MIN, |a, v| a.max(*v));
        if hi - lo < 1e-9 {
            (lo - 1.0, hi + 1.0)
        } else {
            (lo, hi)
        }
    };
    let y_of = |v: f64| {
        rect.bottom() - ((v - lo) / (hi - lo)) as f32 * rect.height()
    };
    if zero_based {
        let zy = y_of(0.0);
        painter.line_segment(
            [egui::pos2(rect.left(), zy), egui::pos2(rect.right(), zy)],
            egui::Stroke::new(1.0, pal.hairline),
        );
    }
    let pts: Vec<egui::Pos2> = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            egui::pos2(
                rect.left() + rect.width() * i as f32 / (values.len() - 1) as f32,
                y_of(*v),
            )
        })
        .collect();
    painter.add(egui::Shape::line(pts, egui::Stroke::new(1.8, col)));
}
