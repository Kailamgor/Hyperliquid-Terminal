//! Smart Money page (2.10.42): watch public Hyperliquid
//! addresses, notify on new fills.
//!
//! Honesty rules: addresses are user-supplied, identity is not
//! verified, labels are the user's own notes, polling lags the
//! chain by up to one cycle (~20s/address, staggered), and
//! nothing here is investment advice. No private key is ever
//! asked for, accepted or stored -- only the public keyless
//! `userFills` / `clearinghouseState` endpoints are read.
//! Default tracked list is empty and nothing is auto-added;
//! the 2.10.43 recommendation panel ships a dated, screened
//! snapshot (official leaderboard, 2026-12-28) the user can
//! add from one tap at a time, with its limits stated.

use crate::*;
use hyperliquid_terminal::model::{
    fill_notification, fmt_price, fmt_usd, new_fills, short_address, smart_addresses_to_json, smart_poll_gap_secs,
    validate_address, SmartAccount, SmartAddress, SmartFill, SmartRecGroup, SMART_MAX_ADDRESSES,
    SMART_RECOMMENDATIONS, SMART_RECOMMENDATION_SNAPSHOT,
};

impl App {
    pub(crate) fn smart_save(&self) {
        self.db
            .set_setting("smart_addresses", &smart_addresses_to_json(&self.smart_addresses));
    }

    pub(crate) fn smart_add(&mut self) {
        let zh = self.settings.lang == Lang::Zh;
        let Some(address) = validate_address(&self.smart_input) else {
            self.smart_error = if zh {
                "地址格式唔啱：要 0x 開頭加 40 位 hex".into()
            } else {
                "Bad address: needs 0x + 40 hex digits".into()
            };
            return;
        };
        if self.smart_addresses.iter().any(|a| a.address == address) {
            self.smart_error = if zh { "呢個地址已經追蹤緊".into() } else { "Already tracked".into() };
            return;
        }
        if self.smart_addresses.len() >= SMART_MAX_ADDRESSES {
            self.smart_error = if zh {
                format!("最多追蹤 {SMART_MAX_ADDRESSES} 個地址（輪詢預算）")
            } else {
                format!("At most {SMART_MAX_ADDRESSES} addresses (poll budget)")
            };
            return;
        }
        let label = self.smart_label_input.trim().to_string();
        self.smart_input.clear();
        self.smart_label_input.clear();
        self.smart_add_address(address, label);
    }

    /// Shared add path (manual entry + recommendation
    /// one-tap): duplicate / cap checks already done by
    /// the caller for manual entry; re-checked here so
    /// the recommendation button can never double-add.
    pub(crate) fn smart_add_address(&mut self, address: String, label: String) {
        let zh = self.settings.lang == Lang::Zh;
        if self.smart_addresses.iter().any(|a| a.address == address) {
            self.smart_error = if zh { "呢個地址已經追蹤緊".into() } else { "Already tracked".into() };
            return;
        }
        if self.smart_addresses.len() >= SMART_MAX_ADDRESSES {
            self.smart_error = if zh {
                format!("最多追蹤 {SMART_MAX_ADDRESSES} 個地址（輪詢預算）")
            } else {
                format!("At most {SMART_MAX_ADDRESSES} addresses (poll budget)")
            };
            return;
        }
        self.smart_addresses.push(SmartAddress {
            address: address.clone(),
            label,
        });
        self.smart_selected = Some(address);
        self.smart_error.clear();
        self.smart_poll_next = None; // poll the new address promptly
        self.smart_save();
    }

    /// Recommendation panel (2.10.43): dated screened
    /// snapshot from the official leaderboard -- core and
    /// xyz groups separate, metrics + caveat per row,
    /// one-tap Track, already-tracked shown as such.
    /// Nothing auto-adds; this is watch/paper-follow
    /// material, not auto-copy and not advice.
    fn ui_smart_recommendations(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, zh: bool) {
        ui.label(
            RichText::new(if zh {
                format!("智能推薦（官方榜篩選 · {SMART_RECOMMENDATION_SNAPSHOT} 快照）")
            } else {
                format!("Smart recommendations (official leaderboard screen · {SMART_RECOMMENDATION_SNAPSHOT} snapshot)")
            })
            .color(pal.text)
            .size(15.0)
            .strong(),
        );
        ui.label(
            RichText::new(if zh {
                "篩法：帳戶$100k–$10M、月PnL/ROI封頂、週轉剔做市商，再深查勝率＋PF＋回撤＋持倉時間。過去表現唔保證將來，有倖存者偏差；先紙上跟2–4星期，唔自動跟單、唔追現有持倉。"
            } else {
                "Screen: $100k-$10M accounts, capped month PnL/ROI, turnover filter, then win rate + PF + drawdown + hold time. Past performance is not future results; survivorship bias applies. Paper-follow 2-4 weeks first; no auto-copy, do not chase open positions."
            })
            .color(pal.muted)
            .size(11.5),
        );
        ui.add_space(6.0);
        for (group, title_zh, title_en) in [
            (SmartRecGroup::Core, "核心可複製（core perp）", "Core replicable (core perp)"),
            (SmartRecGroup::Xyz, "xyz 專門（分開睇，唔好同 core 混跟）", "xyz specialists (separate from core)"),
        ] {
            ui.label(
                RichText::new(if zh { title_zh } else { title_en })
                    .color(pal.accent)
                    .size(12.5)
                    .strong(),
            );
            for rec in SMART_RECOMMENDATIONS.iter().filter(|r| r.group == group) {
                let tracked = self
                    .smart_addresses
                    .iter()
                    .any(|a| a.address == rec.address);
                let frame = egui::Frame::new()
                    .fill(pal.cell_bg)
                    .stroke(egui::Stroke::new(1.0_f32, pal.hairline))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::same(8));
                frame.show(ui, |ui| {
                    ui.set_min_width((ui.available_width() - 16.0).clamp(320.0, 980.0));
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(if zh { rec.label_zh } else { rec.label_en })
                                .color(pal.text)
                                .size(13.0)
                                .strong(),
                        );
                        ui.label(
                            RichText::new(short_address(rec.address))
                                .color(pal.faint)
                                .size(11.5),
                        );
                        ui.label(
                            RichText::new(if zh {
                                format!(
                                    "勝率{:.1}% · PF{:.2} · 月ROI{:+.1}% · 回撤{:.0}% · 持倉{:.1}h · maker{:.0}%",
                                    rec.win_rate_pct, rec.profit_factor, rec.month_roi_pct,
                                    rec.drawdown_pct, rec.median_hold_h, rec.maker_pct
                                )
                            } else {
                                format!(
                                    "win {:.1}% · PF {:.2} · month ROI {:+.1}% · DD {:.0}% · hold {:.1}h · maker {:.0}%",
                                    rec.win_rate_pct, rec.profit_factor, rec.month_roi_pct,
                                    rec.drawdown_pct, rec.median_hold_h, rec.maker_pct
                                )
                            })
                            .color(pal.muted)
                            .size(11.5),
                        );
                        if tracked {
                            ui.label(
                                RichText::new(if zh { "已追蹤" } else { "Tracked" })
                                    .color(pal.up)
                                    .size(12.0),
                            );
                        } else if ui
                            .add_sized(
                                Vec2::new(84.0, 28.0),
                                egui::Button::new(if zh { "＋ 追蹤" } else { "+ Track" }),
                            )
                            .clicked()
                        {
                            let label = if zh { rec.label_zh } else { rec.label_en };
                            self.smart_add_address(
                                rec.address.to_string(),
                                label.to_string(),
                            );
                        }
                    });
                    ui.label(
                        RichText::new(if zh { rec.note_zh } else { rec.note_en })
                            .color(pal.faint)
                            .size(11.5),
                    );
                });
                ui.add_space(4.0);
            }
            ui.add_space(6.0);
        }
    }

    pub(crate) fn smart_remove(&mut self, address: &str) {
        self.smart_addresses.retain(|a| a.address != address);
        self.smart_accounts.remove(address);
        self.smart_fills.remove(address);
        self.smart_seen.remove(address);
        self.smart_baseline.remove(address);
        self.smart_last_poll.remove(address);
        if self.smart_selected.as_deref() == Some(address) {
            self.smart_selected = self.smart_addresses.first().map(|a| a.address.clone());
        }
        self.smart_save();
    }

    /// Poll scheduler, called every frame from the prelude.
    /// Polls only while at least one address is tracked (the
    /// page need not be open -- notifications are the point),
    /// one address at a time, staggered by
    /// `smart_poll_gap_secs`, and never during the global 429
    /// cooldown. Shared-IP guarantee (2.10.45): polls queue
    /// under the same 16 weight/sec budget as candles --
    /// surplus above the reserve only, charged
    /// SMART_POLL_WEIGHT -- so tracking 20 addresses can
    /// no longer spend ~7 weight/sec unbudgeted and push
    /// HL web/app on the same PC into 429. Notifications
    /// lag a little while a Wall burst drains; the
    /// guarantee wins.
    pub(crate) fn smart_poll_tick(&mut self) {
        if self.smart_addresses.is_empty() || self.smart_in_flight.is_some() {
            return;
        }
        if !smart_poll_affordable(self.rate_tokens) || !self.candle_queue.is_empty() {
            // Screen first (2.10.48): no poll dispatch
            // while visible candle work is queued.
            return;
        }
        if self
            .rate_cooldown_until
            .map(|u| Instant::now() < u)
            .unwrap_or(false)
        {
            return;
        }
        if self
            .smart_poll_next
            .map(|t| Instant::now() < t)
            .unwrap_or(false)
        {
            return;
        }
        let n = self.smart_addresses.len();
        let idx = self.smart_poll_idx % n;
        self.smart_poll_idx = idx + 1;
        let address = self.smart_addresses[idx].address.clone();
        self.rate_tokens = (self.rate_tokens - SMART_POLL_WEIGHT)
            .max(CANDLE_BUDGET_DEFICIT_FLOOR);
        self.smart_in_flight = Some(address.clone());
        self.smart_poll_next =
            Some(Instant::now() + Duration::from_secs(smart_poll_gap_secs(n)));
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = api::fetch_smart_money(&address);
            let _ = tx.send(Msg::Smart { address, result });
        });
    }

    pub(crate) fn apply_smart_result(
        &mut self,
        address: String,
        result: Result<(Vec<SmartFill>, SmartAccount), String>,
    ) {
        if self.smart_in_flight.as_deref() == Some(address.as_str()) {
            self.smart_in_flight = None;
        }
        // Address removed while the request was in flight.
        if !self.smart_addresses.iter().any(|a| a.address == address) {
            return;
        }
        match result {
            Err(e) => {
                if e.contains("429") {
                    let secs = rate_cooldown_secs(self.rate_fail_streak);
                    self.rate_fail_streak += 1;
                    self.rate_cooldown_until =
                        Some(Instant::now() + Duration::from_secs(secs));
                }
                self.smart_error = e;
            }
            Ok((fills, account)) => {
                self.smart_error.clear();
                self.smart_last_poll.insert(address.clone(), Instant::now());
                self.smart_accounts.insert(address.clone(), account);
                let seen = self.smart_seen.entry(address.clone()).or_default();
                if !self.smart_baseline.contains(&address) {
                    // First poll is a baseline: record history
                    // silently, never notify old fills.
                    for f in &fills {
                        seen.insert(f.key());
                    }
                    self.smart_baseline.insert(address.clone());
                } else {
                    let fresh = new_fills(seen, &fills);
                    for f in &fresh {
                        seen.insert(f.key());
                    }
                    if !fresh.is_empty() {
                        self.smart_notify(&address, &fresh);
                    }
                }
                // Keep the newest 100 fills per address for display.
                let mut sorted = fills;
                sorted.sort_by_key(|f| std::cmp::Reverse(f.time_ms));
                sorted.truncate(100);
                self.smart_fills.insert(address, sorted);
            }
        }
    }

    fn smart_notify(&mut self, address: &str, fresh: &[SmartFill]) {
        let zh = self.settings.lang == Lang::Zh;
        let who = self
            .smart_addresses
            .iter()
            .find(|a| a.address == address)
            .map(|a| a.display_name())
            .unwrap_or_else(|| short_address(address));
        for f in fresh {
            let text = fill_notification(zh, &who, f);
            self.smart_events.push_front((f.time_ms, text.clone()));
            self.smart_toasts.push((text, Instant::now()));
        }
        while self.smart_events.len() > 100 {
            self.smart_events.pop_back();
        }
        while self.smart_toasts.len() > 4 {
            self.smart_toasts.remove(0);
        }
        if self.view != View::Smart {
            self.smart_unread += fresh.len();
        }
        if let Some(last) = fresh.last() {
            self.status_msg = fill_notification(zh, &who, last);
        }
        // Windows toast (best effort, no dependency): only for
        // open/close/large actions, summarised when bursty.
        let notable: Vec<&SmartFill> = fresh
            .iter()
            .filter(|f| f.is_large() || f.is_open() || f.is_close())
            .collect();
        if notable.len() == 1 {
            windows_toast(
                if zh { "聰明錢有動作" } else { "Smart money activity" },
                &fill_notification(zh, &who, notable[0]),
            );
        } else if notable.len() > 1 {
            windows_toast(
                if zh { "聰明錢有動作" } else { "Smart money activity" },
                &if zh {
                    format!("{who} 有 {} 筆新成交（開/平/大額）", notable.len())
                } else {
                    format!("{who}: {} new open/close/large fills", notable.len())
                },
            );
        }
    }

    /// Toast stack, top-right, over every page (not Dock).
    pub(crate) fn ui_smart_toasts(&mut self, ctx: &egui::Context, pal: &theme::Palette) {
        self.smart_toasts
            .retain(|(_, at)| at.elapsed() < Duration::from_secs(8));
        if self.smart_toasts.is_empty() {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(250));
        let screen = ctx.screen_rect();
        // Bottom-right above the status bar: never covers
        // the ticker/header data rows.
        let mut y = screen.bottom() - 52.0 - 44.0 * self.smart_toasts.len() as f32 - 8.0 * (self.smart_toasts.len().saturating_sub(1)) as f32;
        let mut dismiss: Option<usize> = None;
        for (i, (text, _)) in self.smart_toasts.iter().enumerate() {
            let rect = Rect::from_min_size(
                Pos2::new(screen.right() - 372.0, y),
                Vec2::new(360.0, 44.0),
            );
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("smart_toast"),
            ));
            painter.rect(
                rect,
                8.0,
                pal.raised_bg,
                egui::Stroke::new(1.0_f32, pal.accent),
                egui::StrokeKind::Inside,
            );
            // Truncate with ellipsis to the toast width --
            // painter text never wraps, so a long label would
            // otherwise spill past the frame edge.
            let font = egui::FontId::proportional(12.5);
            let mut shown = text.clone();
            while painter
                .layout_no_wrap(shown.clone(), font.clone(), pal.text)
                .size()
                .x
                > rect.width() - 24.0
                && shown.chars().count() > 4
            {
                shown = shown.chars().take(shown.chars().count() - 2).collect();
                shown.push('…');
            }
            painter.text(
                Pos2::new(rect.left() + 12.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                shown,
                font,
                pal.text,
            );
            if ctx.input(|inp| {
                inp.pointer.button_clicked(egui::PointerButton::Primary)
                    && inp
                        .pointer
                        .interact_pos()
                        .map(|p| rect.contains(p))
                        .unwrap_or(false)
            }) {
                dismiss = Some(i);
            }
            y += 52.0;
        }
        if let Some(i) = dismiss {
            self.smart_toasts.remove(i);
            self.switch_view(View::Smart);
        }
    }

    pub(crate) fn ui_smart(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, texts: &i18n::T) {
        let zh = self.settings.lang == Lang::Zh;
        self.smart_unread = 0;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(texts.smart_money)
                            .color(pal.text)
                            .size(20.0)
                            .strong(),
                    );
                    ui.label(
                        RichText::new(if zh {
                            "F6 · 有新成交即通知"
                        } else {
                            "F6 · notified on new fills"
                        })
                        .color(pal.muted)
                        .size(12.0),
                    );
                });
                ui.label(
                    RichText::new(if zh {
                        "地址由你自己填，身份未驗證，標籤只係你嘅備註；公開 API 輪詢約每 20 秒/地址（多地址錯開），通知會遲過鏈上動作；唔係投資建議。唔使、亦唔好俾私鑰。"
                    } else {
                        "Addresses are yours to add; identity is unverified and labels are your own notes. Public-API polling ~20s/address (staggered), so alerts lag the chain. Not investment advice. No private key needed -- never enter one."
                    })
                    .color(pal.muted)
                    .size(12.0),
                );
                ui.add_space(8.0);
                // Add row: label + address inputs (content entry,
                // not a settings control) + Add button.
                ui.horizontal(|ui| {
                    let label_edit = ui.add_sized(
                        Vec2::new(150.0, 34.0),
                        egui::TextEdit::singleline(&mut self.smart_label_input)
                            .hint_text(if zh { "標籤（可選）" } else { "Label (optional)" })
                            .margin(egui::Margin::symmetric(10, 8)),
                    );
                    let addr_edit = ui.add_sized(
                        Vec2::new(400.0, 34.0),
                        egui::TextEdit::singleline(&mut self.smart_input)
                            .hint_text("0x…")
                            .margin(egui::Margin::symmetric(10, 8)),
                    );
                    if label_edit.has_focus() || addr_edit.has_focus() {
                        self.text_input_focused = true;
                    }
                    let add = ui.add_sized(
                        Vec2::new(92.0, 34.0),
                        egui::Button::new(if zh { "＋ 追蹤" } else { "+ Track" }),
                    );
                    if add.clicked()
                        || (addr_edit.has_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    {
                        self.smart_add();
                    }
                    if !self.smart_error.is_empty() {
                        ui.label(RichText::new(&self.smart_error).color(pal.down).size(12.0));
                    }
                });
                ui.add_space(10.0);
                self.ui_smart_recommendations(ui, pal, zh);
                if self.smart_addresses.is_empty() {
                    ui.label(
                        RichText::new(if zh {
                            "未追蹤任何地址。貼上一個公開 Hyperliquid 地址（0x…）開始；有新成交、開/平倉或大額（≥$50k）就會出通知。"
                        } else {
                            "No addresses tracked yet. Paste a public Hyperliquid address (0x…) to start; new fills, opens/closes and large fills (>= $50k) will notify you."
                        })
                        .color(pal.muted)
                        .size(13.5),
                    );
                } else {
                ui.horizontal_top(|ui| {
                    // Left: tracked addresses.
                    ui.vertical(|ui| {
                        ui.set_width(300.0);
                        let addresses = self.smart_addresses.clone();
                        for a in &addresses {
                            let selected =
                                self.smart_selected.as_deref() == Some(a.address.as_str());
                            let acct = self.smart_accounts.get(&a.address).cloned();
                            let frame = egui::Frame::new()
                                .fill(if selected { pal.active_bg } else { pal.cell_bg })
                                .stroke(egui::Stroke::new(
                                    1.0_f32,
                                    if selected { pal.accent } else { pal.hairline },
                                ))
                                .corner_radius(8.0)
                                .inner_margin(egui::Margin::same(10));
                            frame.show(ui, |ui| {
                                ui.set_width(278.0);
                                if ui
                                    .add(
                                        egui::Label::new(
                                            RichText::new(a.display_name())
                                                .color(pal.text)
                                                .size(14.5)
                                                .strong(),
                                        )
                                        .sense(egui::Sense::click()),
                                    )
                                    .clicked()
                                {
                                    self.smart_selected = Some(a.address.clone());
                                }
                                ui.label(
                                    RichText::new(short_address(&a.address))
                                        .color(pal.faint)
                                        .size(11.5),
                                );
                                match acct {
                                    Some(acct) => {
                                        ui.label(
                                            RichText::new(format!(
                                                "{} {} · {} {}",
                                                if zh { "戶口" } else { "Account" },
                                                fmt_usd(acct.account_value),
                                                acct.positions.len(),
                                                if zh { "持倉" } else { "positions" }
                                            ))
                                            .color(pal.muted)
                                            .size(12.0),
                                        );
                                    }
                                    None => {
                                        ui.label(
                                            RichText::new(if zh {
                                                "載入中…"
                                            } else {
                                                "Loading…"
                                            })
                                            .color(pal.muted)
                                            .size(12.0),
                                        );
                                    }
                                }
                                if let Some(at) = self.smart_last_poll.get(&a.address) {
                                    ui.label(
                                        RichText::new(format!(
                                            "{} {}s {}",
                                            if zh { "上次更新" } else { "Updated" },
                                            at.elapsed().as_secs(),
                                            if zh { "前" } else { "ago" }
                                        ))
                                        .color(pal.faint)
                                        .size(11.0),
                                    );
                                }
                                // Hold-to-delete (0.8s), same hold
                                // language as Settings confirm.
                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(120.0, 26.0),
                                    egui::Sense::click_and_drag(),
                                );
                                let holding = resp.is_pointer_button_down_on();
                                let frac = if holding {
                                    match self.smart_delete_hold {
                                        Some((ref addr, since)) if addr == &a.address => {
                                            (since.elapsed().as_secs_f32() / 0.8).min(1.0)
                                        }
                                        _ => {
                                            self.smart_delete_hold =
                                                Some((a.address.clone(), Instant::now()));
                                            0.0
                                        }
                                    }
                                } else {
                                    if matches!(&self.smart_delete_hold, Some((addr, _)) if addr == &a.address)
                                    {
                                        self.smart_delete_hold = None;
                                    }
                                    0.0
                                };
                                anim::hold_surface(ui.painter(), rect, frac, false, pal);
                                ui.painter().text(
                                    rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    if zh { "長按刪除" } else { "Hold to delete" },
                                    egui::FontId::proportional(11.5),
                                    pal.text,
                                );
                                if frac >= 1.0 {
                                    self.smart_delete_hold = None;
                                    self.smart_remove(&a.address);
                                }
                                if holding {
                                    ui.ctx().request_repaint();
                                }
                            });
                            ui.add_space(6.0);
                        }
                    });
                    ui.add_space(12.0);
                    // Right: selected detail.
                    ui.vertical(|ui| {
                        let Some(selected) = self.smart_selected.clone().or_else(|| {
                            self.smart_addresses.first().map(|a| a.address.clone())
                        }) else {
                            return;
                        };
                        if let Some(acct) = self.smart_accounts.get(&selected).cloned() {
                            ui.label(
                                RichText::new(format!(
                                    "{} {} · {} {}",
                                    if zh { "戶口價值" } else { "Account value" },
                                    fmt_usd(acct.account_value),
                                    if zh { "可提取" } else { "Withdrawable" },
                                    fmt_usd(acct.withdrawable)
                                ))
                                .color(pal.text)
                                .size(14.0)
                                .strong(),
                            );
                            ui.add_space(4.0);
                            if acct.positions.is_empty() {
                                ui.label(
                                    RichText::new(if zh { "無持倉" } else { "No open positions" })
                                        .color(pal.muted)
                                        .size(12.5),
                                );
                            }
                            for p in &acct.positions {
                                let long = p.szi > 0.0;
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "{} {} {}",
                                            p.coin,
                                            if long {
                                                if zh { "多" } else { "Long" }
                                            } else if zh {
                                                "空"
                                            } else {
                                                "Short"
                                            },
                                            trim_smart_num(p.szi.abs())
                                        ))
                                        .color(if long { pal.up } else { pal.down })
                                        .size(13.0)
                                        .strong(),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "@ {} · {} · PnL {:+.0} · {}x{}",
                                            fmt_price(p.entry_px),
                                            fmt_usd(p.position_value),
                                            p.unrealized_pnl,
                                            p.leverage,
                                            p.liquidation_px
                                                .map(|x| format!(
                                                    " · {} {}",
                                                    if zh { "強平" } else { "Liq" },
                                                    fmt_price(x)
                                                ))
                                                .unwrap_or_default()
                                        ))
                                        .color(pal.muted)
                                        .size(12.5),
                                    );
                                });
                            }
                            ui.add_space(10.0);
                        }
                        ui.label(
                            RichText::new(if zh { "最近成交" } else { "Recent fills" })
                                .color(pal.text)
                                .size(14.0)
                                .strong(),
                        );
                        match self.smart_fills.get(&selected) {
                            Some(fills) if !fills.is_empty() => {
                                for f in fills.iter().take(30) {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(fmt_ts_tz(
                                                f.time_ms,
                                                self.settings.clock_tz_min,
                                                "%m-%d %H:%M:%S",
                                            ))
                                            .color(pal.faint)
                                            .size(11.5),
                                        );
                                        ui.label(
                                            RichText::new(format!(
                                                "{} {} {} @ {}",
                                                if f.dir.is_empty() {
                                                    if f.side == "B" { "Buy" } else { "Sell" }
                                                } else {
                                                    &f.dir
                                                },
                                                f.coin,
                                                trim_smart_num(f.sz),
                                                fmt_price(f.px)
                                            ))
                                            .color(if f.side == "B" { pal.up } else { pal.down })
                                            .size(12.5),
                                        );
                                        ui.label(
                                            RichText::new(format!(
                                                "{}{}",
                                                fmt_usd(f.notional()),
                                                if f.is_large() {
                                                    if zh { " 大額" } else { " large" }
                                                } else {
                                                    ""
                                                }
                                            ))
                                            .color(pal.muted)
                                            .size(12.0),
                                        );
                                        if f.closed_pnl != 0.0 {
                                            ui.label(
                                                RichText::new(format!(
                                                    "PnL {:+.0}",
                                                    f.closed_pnl
                                                ))
                                                .color(if f.closed_pnl > 0.0 {
                                                    pal.up
                                                } else {
                                                    pal.down
                                                })
                                                .size(12.0),
                                            );
                                        }
                                    });
                                }
                            }
                            _ => {
                                ui.label(
                                    RichText::new(if zh {
                                        "未有成交數據（等第一次輪詢）"
                                    } else {
                                        "No fills yet (waiting for first poll)"
                                    })
                                    .color(pal.muted)
                                    .size(12.5),
                                );
                            }
                        }
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(if zh { "通知紀錄" } else { "Notifications" })
                                .color(pal.text)
                                .size(14.0)
                                .strong(),
                        );
                        if self.smart_events.is_empty() {
                            ui.label(
                                RichText::new(if zh {
                                    "未有新動作通知（首次載入歷史成交唔會通知）"
                                } else {
                                    "No activity alerts yet (first-load history never notifies)"
                                })
                                .color(pal.muted)
                                .size(12.5),
                            );
                        }
                        for (ts, text) in self.smart_events.iter().take(20) {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(fmt_ts_tz(
                                        *ts,
                                        self.settings.clock_tz_min,
                                        "%H:%M:%S",
                                    ))
                                    .color(pal.faint)
                                    .size(11.5),
                                );
                                ui.label(RichText::new(text).color(pal.text).size(12.5));
                            });
                        }
                    });
                });
                }
            });
    }
}

fn trim_smart_num(v: f64) -> String {
    if v == v.trunc() && v.abs() < 1e15 {
        format!("{v:.0}")
    } else if v.abs() >= 100.0 {
        format!("{v:.2}")
    } else if v.abs() >= 1.0 {
        format!("{v:.4}")
    } else {
        format!("{v:.6}")
    }
}

/// Best-effort Windows toast via the built-in WinRT toast API
/// through PowerShell -- no new dependency. Text is XML- and
/// quote-escaped; failure is silent (the in-app toast + badge
/// are the guaranteed channel). Unverified on Win11 from here.
fn windows_toast(title: &str, body: &str) {
    #[cfg(windows)]
    {
        fn esc(s: &str) -> String {
            s.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('"', "&quot;")
                .replace('\'', "''")
        }
        let script = format!(
            "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null; \
             $xml = [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime]::new(); \
             $xml.LoadXml('<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>'); \
             $toast = [Windows.UI.Notifications.ToastNotification]::new($xml); \
             [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('Hyperliquid Terminal').Show($toast)",
            esc(title),
            esc(body)
        );
        let _ = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script])
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = (title, body);
    }
}
