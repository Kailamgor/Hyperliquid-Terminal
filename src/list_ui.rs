//! List UI.
//! Split from main.rs in 2.10.0; behaviour unchanged.

use crate::*;

impl App {
    /// Market selector on the list header (2.10.44, Yip:
    /// "can select market on the current list header"):
    /// one segmented row -- 1 HL / 2 Crypto / 3 xyz /
    /// 4 watchlist, each with its coin count from the one
    /// all_markets trunk -- shared by the List page header
    /// and the coin picker header, so both lists switch
    /// market the same way (click, hover wheel with end
    /// stops, or the 1/2/3/4 keys). Selected = active tint
    /// + accent border + accent text; radius 8; 36px tall
    /// like the sort/search row under it. Also the Grid
    /// Ripple header top row (2.10.57) -- one drawing
    /// point for all three, hover alone never switches.
    pub(crate) fn ui_market_selector(
        &mut self,
        ui: &mut egui::Ui,
        pal: &theme::Palette,
        texts: &i18n::T,
    ) {
        let zh = self.settings.lang == Lang::Zh;
        let current = self.market_state();
        let counts = self.market_counts();
        let loaded = counts[..3].iter().any(|n| *n > 0);
        let labels = [
            "1 HL".to_string(),
            "2 Crypto".to_string(),
            "3 xyz".to_string(),
            format!("4 {}", texts.watchlist),
        ];
        let gap = 6.0;
        let avail = ui.available_width();
        // Pixel-reverse: four equal cells + three gaps fill
        // the header width exactly (floor, never overflow).
        let cell_w = ((avail - gap * 3.0) / 4.0).floor().max(64.0);
        // Auto-fit (2.10.57, Ripple top row incl. narrow
        // windows): measure the longest label+count and
        // shrink the font just enough that it fits the
        // cell -- counts complete, never truncated.
        let texts_full: Vec<String> = labels
            .iter()
            .enumerate()
            .map(|(i, label)| {
                if loaded {
                    format!("{} \u{b7} {}", label, counts[i])
                } else {
                    label.clone()
                }
            })
            .collect();
        let max_w = texts_full
            .iter()
            .map(|t| {
                ui.ctx().fonts(|f| {
                    f.layout_no_wrap(
                        t.clone(),
                        egui::FontId::proportional(13.5),
                        pal.text,
                    )
                    .size()
                    .x
                })
            })
            .fold(0.0f32, f32::max);
        let font_size = if max_w > cell_w - 16.0 && max_w > 0.0 {
            (13.5 * (cell_w - 16.0) / max_w).max(8.0)
        } else {
            13.5
        };
        let mut picked: Option<usize> = None;
        let mut cell_rects: Vec<Rect> = Vec::new();
        let _row = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (i, label) in labels.iter().enumerate() {
                let selected = i == current;
                let text = texts_full[i].clone();
                let _ = label;
                let (fill, stroke, color) = if selected {
                    (pal.active_bg, egui::Stroke::new(1.5_f32, pal.accent), pal.accent)
                } else {
                    (pal.inset_bg, egui::Stroke::new(1.0_f32, pal.hairline), pal.text)
                };
                let resp = ui
                    .add_sized(
                        Vec2::new(cell_w, 36.0),
                        egui::Button::new(
                            RichText::new(text).size(font_size).strong().color(color),
                        )
                        .fill(fill)
                        .stroke(stroke),
                    )
                    .hover_text(if zh {
                        "揀市場（1/2/3/4 鍵同效）／滾輪轉市場"
                    } else {
                        "Pick market (keys 1/2/3/4) / wheel: switch"
                    });
                cell_rects.push(resp.rect);
                if resp.clicked() && !selected {
                    picked = Some(i);
                }
            }
        });
        // Hover wheel over the selector switches market,
        // clamped at both ends (zone 1 = market, same as
        // the universal header button). The hover frame
        // sits on the hovered cell only (2.10.59, Yip:
        // header hover like the Wall buttons -- frame on
        // the button rect, never a frame around the
        // whole row); hover alone never switches, click
        // picks, wheel steps with end stops.
        let hovered_cell = ui
            .ctx()
            .input(|i| i.pointer.hover_pos())
            .and_then(|pos| cell_rects.iter().copied().find(|r| r.contains(pos)));
        let steps = match hovered_cell {
            Some(rect) => self.zone_side_wheel(ui, rect, 1, pal),
            None => 0,
        };
        if let Some(i) = picked {
            self.set_market_state(i);
        } else if steps != 0 {
            self.cycle_market_state(steps);
        }
    }
}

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
        // Market selector on the List header (2.10.44):
        // same row as the picker header, above sort/search.
        self.ui_market_selector(ui, pal, texts);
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
                .hover_text(if zh {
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
        let current_coin = self
            .pinned_focus_coin
            .clone()
            .or_else(|| self.markets.get(self.focus_idx).map(|m| m.coin.clone()));
        let reorder = self.list_watch_tab
            && !searching
            && self.settings.sort_mode == SortMode::Custom;
        let (action, pill_hover, vis_range) = picker_rows(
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
            false,
            // Rank-move column (2.10.38): the ticker_signals
            // trunk, only once all_markets is in -- the row
            // rank and the delta are then the same combined
            // ranking. Before that the per-market fallback
            // lists carry per-scope ranks, so no column
            // rather than a mismatched delta.
            if self.all_markets.is_empty() {
                None
            } else {
                Some(&self.ticker_signals)
            },
        );
        self.queue_list_visible(&items, vis_range);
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

