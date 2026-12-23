//! List UI.
//! Split from main.rs in 2.10.0; behaviour unchanged.

use crate::*;

impl App {
    pub(crate) fn ui_list(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, texts: &i18n::T) {
        ui.horizontal(|ui| {
            ui.heading(texts.list_mode);
            ui.add(
                egui::Label::new(
                    RichText::new(texts.top48_hint).color(pal.muted).size(12.0),
                )
                .truncate(),
            );
        });
        ui.add_space(6.0);
        let searching = !self.top48_query.trim().is_empty();
        // Filter leftmost, one button (2.9.8): face = current
        // sort, click / hover wheel rotates. Market is the
        // universal header button; no duplicate tab row here.
        ui.horizontal_wrapped(|ui| {
            let zh = self.settings.lang == Lang::Zh;
            // Sort button face mirrors the header state incl.
            // direction arrow (2.9.10), so header clicks and the
            // button never disagree.
            let sort_arrow = if self.settings.sort_mode.is_ascending() {
                " \u{25b2}"
            } else {
                " \u{25bc}"
            };
            let sort_label = match self.settings.sort_mode {
                SortMode::Volume | SortMode::VolumeAsc => {
                    format!("{}{}", texts.volume24, sort_arrow)
                }
                SortMode::ChangeDesc | SortMode::ChangeAsc => {
                    format!("24h%{}", sort_arrow)
                }
                SortMode::Price | SortMode::PriceAsc => {
                    format!("{}{}", texts.price, sort_arrow)
                }
                SortMode::Name | SortMode::NameDesc => {
                    format!("{}{}", texts.coin, sort_arrow)
                }
                SortMode::Funding | SortMode::FundingAsc => {
                    format!("{}{}", texts.funding, sort_arrow)
                }
                SortMode::Custom => texts.sort_custom.to_string(),
            };
            // Sort + search share one height (2.9.38): the
            // Sort button was 28px beside a ~36px search box,
            // tops/bottoms visibly out of line.
            const SORT_SEARCH_H: f32 = 36.0;
            let resp = ui
                .add_sized(
                    Vec2::new(150.0, SORT_SEARCH_H),
                    egui::Button::new(
                        RichText::new(format!(
                            "{} {}",
                            if zh { "排序" } else { "Sort" },
                            sort_label
                        ))
                        .strong()
                        .size(13.5),
                    ),
                )
                .on_hover_text(if zh {
                    "撳開列表揀排序／滾輪轉排序"
                } else {
                    "Click: pick sort / wheel: sort"
                });
            if self.header_menu == Some(25) { self.header_menu_anchor = Some(resp.rect); }
            let steps = self.zone_side_wheel(ui, resp.rect, 25, pal);
            if steps == 0 && resp.clicked() {
                self.toggle_header_menu(25, resp.rect);
            }
            let rotate = steps;
            if rotate != 0 {
                let modes: Vec<SortMode> = SortMode::ALL
                    .iter()
                    .copied()
                    .filter(|m| *m != SortMode::Custom || self.list_watch_tab)
                    .collect();
                let cur = modes
                    .iter()
                    .position(|m| *m == self.settings.sort_mode)
                    .unwrap_or(0) as i32;
                let next = modes[(cur + rotate).clamp(0, modes.len() as i32 - 1) as usize]; // 2.9.17 ends stop
                self.set_sort_mode(next);
            }
            ui.separator();
            let list_edit = ui.add_sized(
                Vec2::new(280.0, SORT_SEARCH_H),
                egui::TextEdit::singleline(&mut self.top48_query)
                    .hint_text(texts.search_all)
                    .font(egui::FontId::proportional(15.0))
                    .margin(egui::Margin::symmetric(10, 9)),
            );
            if list_edit.has_focus() {
                self.text_input_focused = true;
            }
            if !self.top48_query.is_empty()
                && ui.add_sized(Vec2::new(36.0, SORT_SEARCH_H), egui::Button::new("×")).clicked()
            {
                self.top48_query.clear();
            }
        });
        ui.add_space(8.0);
        let scope = if self.list_watch_tab {
            None
        } else {
            Some(self.top48_scope)
        };
        let (items, total) = self.list_rows(scope, &self.top48_query.clone());
        if searching {
            ui.label(
                RichText::new(format!("{} / {}", items.len(), total))
                    .color(pal.muted)
                    .size(12.0),
            );
        }
        if self.list_watch_tab && !searching && self.settings.watchlist.is_empty() {
            ui.add_space(24.0);
            ui.label(RichText::new(texts.watchlist_empty).color(pal.muted).size(14.0));
            return;
        }
        if items.is_empty() && self.all_markets.is_empty() {
            ui.label(texts.loading);
            return;
        }
        // Sparkline candles for visible rows: DB cache first, then
        // queue the short ones (deduped, 8-concurrent pump).
        // Sparkline candles on demand (2.9.3): only the first
        // screen + around the selection, queue capped so the
        // full-market list never floods the HL rate limit;
        // background pump + 429 backoff in api.rs do the rest.
        let sel = self.list_sel;
        for (idx, item) in items.iter().enumerate() {
            if idx >= 24 && idx.abs_diff(sel) > 24 {
                continue;
            }
            if self.candle_queue.len() > 32 {
                break;
            }
            let coin = &item.market.coin;
            if !self.candles.contains_key(coin) {
                let cs = self.db.load_candles(coin, &self.tf.clone(), self.settings.points);
                if !cs.is_empty() {
                    self.candles.insert(coin.clone(), cs);
                }
            }
            let have = self.candles.get(coin).map(|c| c.len()).unwrap_or(0);
            if have < self.settings.points {
                self.queue_candles(coin, self.settings.points, false);
            }
        }
        let current_coin = self
            .pinned_focus_coin
            .clone()
            .or_else(|| self.markets.get(self.focus_idx).map(|m| m.coin.clone()));
        let reorder = self.list_watch_tab
            && !searching
            && self.settings.sort_mode == SortMode::Custom;
        let (action, pill_hover) = picker_rows(
            ui,
            pal,
            texts,
            &items,
            current_coin.as_deref(),
            Some(self.list_sel),
            self.list_scroll_to_sel,
            &self.settings.watchlist.clone(),
            self.settings.sort_mode,
            &self.candles,
            self.settings.points,
            &self.tf.clone(),
            reorder,
            self.settings.volume_color,
            self.pill_sync_ts,
            self.settings.clock_tz_min,
        );
        // Pill sync (2.10.8); picker overlay owns it while
        // open, same as the Wall guard.
        let next_sync = if pill_hover.is_some() {
            pill_hover
        } else if self.picker_open.is_none() {
            None
        } else {
            self.pill_sync_ts
        };
        if next_sync != self.pill_sync_ts {
            self.pill_sync_ts = next_sync;
            ui.ctx().request_repaint();
        }
        self.list_scroll_to_sel = false;
        let pick_scope = if self.list_watch_tab {
            Scope::Hl // watchlist/search picks: HL contains both dexes
        } else {
            self.top48_scope
        };
        self.handle_row_action(action, pick_scope);
    }

    // K-Line page (sidebar #3, mini exchange): pure candles +
    // red/green volume. Wheel over the chart changes the shown
    // candle count 60..=180 (±1 per notch; Wall wheel differs since 2.9.7
    // points); header −/+/reset and Up/Down tiers do the same.
    // No line mode, no prev/next buttons (2.6); pause/resume for
    // the Dock Loop lives in the header.
}

