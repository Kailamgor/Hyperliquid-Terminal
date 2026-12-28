//! Frame chrome: title bar, ticker, sidebar, header, bottom bar, central page dispatch, overlays (split from frame.rs in 2.10.42; behaviour unchanged).

use crate::*;

impl App {
    pub(crate) fn frame_title_ticker(&mut self, ctx: &egui::Context, pal: &theme::Palette, texts: &i18n::T) {
        // App-style title bar (2.9.29), above the ticker.
        self.ui_title_bar(ctx, pal, false);

        // ---- Ticker tape: full width, above sidebar + toolbar ----
        if self.settings.ticker_enabled {
            egui::TopBottomPanel::top("ticker")
                .exact_height(32.0)
                .show_separator_line(false)
                .frame(
                    egui::Frame::new()
                        .fill(pal.sidebar_bg)
                        .inner_margin(egui::Margin::same(0)),
                )
                .show(ctx, |ui| {
                    self.ui_ticker(ui, pal, texts);
                });
        }
    }

    pub(crate) fn frame_header(&mut self, ctx: &egui::Context, pal: &theme::Palette, texts: &i18n::T, live: bool) {
        // ---- Exchange-style header (2.6): all market info back on
        // top — coin selector, price, 24h stats, TF, points/grid.
        // Hidden on Settings (ticker tape stays above it). ----
        if self.view != View::Settings && self.view != View::Smart {
            egui::TopBottomPanel::top("header")
                .show_separator_line(false)
                .frame(
                    egui::Frame::new()
                        .fill(pal.sidebar_bg)
                        .inner_margin(egui::Margin { left: 10, right: 10, top: 6, bottom: 10 }),
                )
                .show(ctx, |ui| {
                    self.ui_header(ui, pal, texts, live);
                });
        }
    }

    pub(crate) fn frame_statusbar(&mut self, ctx: &egui::Context, pal: &theme::Palette, texts: &i18n::T, live: bool) {
        // ---- Bottom bar (2.10.13): ONE row at the very bottom --
        // shortcut keycaps left, status + clock right, same row,
        // vertically centred. Replaces the old two stacked rows
        // (hints above status/clock). Wall/List/Single/Settings
        // share this bar; Dock keeps its own bottom row.
        // Narrow windows shed secondary items in order: shortcut
        // labels first, then frame-ms, then trailing hint
        // segments; status message truncates in the middle.
        // Clock and LIVE/STALE are never dropped.
        egui::TopBottomPanel::bottom("statusbar")
            .exact_height(40.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(pal.sidebar_bg)
                    .inner_margin(egui::Margin { left: 12, right: 12, top: 7, bottom: 9 }),
            )
            .show(ctx, |ui| {
                let zh = self.settings.lang == Lang::Zh;
                let measure = |ui: &egui::Ui, text: &str, size: f32| {
                    ui.painter()
                        .layout_no_wrap(
                            text.to_string(),
                            egui::FontId::proportional(size),
                            egui::Color32::WHITE,
                        )
                        .size()
                        .x
                };
                let mut segs: Vec<(&str, &str)> = if !self.settings.show_shortcut_hints {
                    Vec::new()
                } else if self.focus_zone == Some(FocusZone::Sidebar) {
                    vec![("↑↓", if zh {"側欄"} else {"Sidebar"}), ("Enter", ""), ("Tab", ""), ("Esc", if zh {"返"} else {"back"})]
                } else if self.picker_open.is_some() {
                    vec![("↑↓", if zh {"揀幣"} else {"coin"}), ("Enter", ""), ("Esc", if zh {"閂"} else {"close"})]
                } else {
                    match self.view {
                        View::Wall => vec![("↑↓←→", if zh {"揀格"} else {"cell"}), ("PgUp/PgDn", if zh {"翻頁24格"} else {"page 24"}), ("Enter", ""), ("T", "TF"), ("+/−", if zh {"折點"} else {"points"}), ("Tab", if zh {"切頁"} else {"page"}), ("Ctrl+Esc", if zh {"設定"} else {"Settings"})],
                        View::Focus => vec![("←→", if zh {"換幣"} else {"coin"}), (if zh {"滾輪"} else {"Wheel"}, if zh {"縮放"} else {"zoom"}), ("T", "TF"), ("Tab", if zh {"切頁"} else {"page"}), ("Ctrl+Esc", if zh {"設定"} else {"Settings"})],
                        View::List => vec![("↑↓", if zh {"揀行"} else {"row"}), ("Enter", ""), ("+/−", if zh {"折點"} else {"points"}), ("Tab", if zh {"切頁"} else {"page"}), ("L", if zh {"多圖牆"} else {"Wall"}), ("Ctrl+Esc", if zh {"設定"} else {"Settings"})],
                        View::Data => vec![("←→", if zh {"換幣"} else {"coin"}), ("T", "TF"), ("F5", if zh {"數據"} else {"Data"}), ("Tab", if zh {"切頁"} else {"page"}), ("Ctrl+Esc", if zh {"設定"} else {"Settings"})],
                        View::Smart => vec![("F6", if zh {"聰明錢"} else {"Smart Money"}), ("Tab", if zh {"切頁"} else {"page"}), ("Ctrl+Esc", if zh {"設定"} else {"Settings"})],
                        View::Settings => vec![("Tab", if zh {"切頁"} else {"page"}), ("F1–F6", if zh {"切頁"} else {"page"}), ("", if zh {"改動即時套用"} else {"Changes apply instantly"})],
                    }
                };
                let seg_w = |ui: &egui::Ui, segs: &[(&str, &str)], labels: bool| -> f32 {
                    let mut w = 0.0f32;
                    let mut first = true;
                    for (key, label) in segs {
                        if !key.is_empty() {
                            if !first { w += 6.0; }
                            w += theme::keycap_width(ui.painter(), key);
                            first = false;
                        }
                        if labels && !label.is_empty() {
                            if !first { w += 6.0; }
                            w += measure(ui, label, 11.0);
                            first = false;
                        }
                    }
                    w
                };
                let frame_text = format!(
                    "{} {:.1}/{:.0} ms \u{00b7} {}",
                    texts.frame,
                    self.frame_ms_ema,
                    self.frame_ms_peak,
                    if RENDERER_GLOW.load(std::sync::atomic::Ordering::Relaxed) {
                        "glow"
                    } else {
                        "wgpu"
                    }
                );
                let live_text = if live {
                    // WS suffix only while trunk data is
                    // actually fresh (2.10.35 honesty).
                    if self.ws_trunk_fresh() {
                        if zh { "● 即時 WS".to_string() } else { "● LIVE WS".to_string() }
                    } else if zh { "● 即時".to_string() } else { "● LIVE".to_string() }
                } else {
                    let age = self.last_meta_ok.map(|t| t.elapsed().as_secs()).unwrap_or(0);
                    let retry = self.next_retry_at
                        .map(|t| t.saturating_duration_since(Instant::now()).as_secs())
                        .unwrap_or(0);
                    format!("● {} {}s · ×{} · {}s", texts.stale, age, self.meta_fail_count, retry)
                };
                let clock_str = if self.settings.show_clock {
                    clock_text(self.settings.clock_tz_min)
                } else {
                    String::new()
                };
                let saved = self.saved_at
                    .map(|t| t.elapsed() < Duration::from_secs(3))
                    .unwrap_or(false);
                let frame_w = measure(ui, &frame_text, 11.0);
                let live_w = measure(ui, &live_text, 11.0);
                let clock_w = if clock_str.is_empty() {
                    0.0
                } else {
                    measure(ui, &clock_str, CLOCK_FONT_PT)
                };
                let saved_w = if saved { measure(ui, texts.saved, 11.0) + 10.0 } else { 0.0 };
                let avail = ui.available_width();
                let mut show_labels = true;
                let mut show_frame = true;
                let right_w = |show_frame: bool| {
                    clock_w + live_w + saved_w
                        + if show_frame { frame_w } else { 0.0 }
                        + 10.0 * (1.0 + if show_frame { 1.0 } else { 0.0 }
                            + if clock_w > 0.0 { 1.0 } else { 0.0 })
                };
                if seg_w(ui, &segs, true) + right_w(true) + 16.0 > avail {
                    show_labels = false;
                }
                if seg_w(ui, &segs, show_labels) + right_w(true) + 16.0 > avail {
                    show_frame = false;
                }
                while segs.len() > 2
                    && seg_w(ui, &segs, show_labels) + right_w(show_frame) + 16.0 > avail
                {
                    segs.pop();
                }
                let left_w = seg_w(ui, &segs, show_labels);
                let status_cap = avail - left_w - right_w(show_frame) - 28.0;

                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for (key, label) in &segs {
                        if !key.is_empty() { theme::keycap(ui, pal, key); }
                        if show_labels && !label.is_empty() {
                            ui.label(RichText::new(*label).color(pal.muted).size(11.0));
                        }
                    }
                    if let Some((c, _, _)) = self.pending_letter {
                        theme::keycap(ui, pal, &c.to_ascii_uppercase().to_string());
                        if show_labels {
                            ui.label(RichText::new(if zh {"再打一字搜尋"} else {"one more letter searches"}).color(pal.muted).size(11.0));
                        }
                    }
                    if !self.status_msg.is_empty() && status_cap >= 60.0 {
                        ui.add_space(12.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(status_cap, 18.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&self.status_msg)
                                            .color(pal.muted)
                                            .size(11.0),
                                    )
                                    .truncate(),
                                )
                                .hover_text(&self.status_msg);
                            },
                        );
                    }
                    // Right cluster, right-aligned on the same row:
                    // [saved] [frame ms] [LIVE/STALE] [clock]
                    ui.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            if !clock_str.is_empty() {
                                ui.label(
                                    RichText::new(&clock_str)
                                        .color(pal.text)
                                        .size(CLOCK_FONT_PT)
                                        .strong(),
                                );
                            }
                            ui.label(
                                RichText::new(&live_text)
                                    .color(if live { pal.up } else { pal.down })
                                    .size(11.0)
                                    .strong(),
                            );
                            if show_frame {
                                ui.label(
                                    RichText::new(&frame_text)
                                        .color(pal.muted)
                                        .size(11.0),
                                );
                            }
                            if saved {
                                ui.label(
                                    RichText::new(texts.saved.to_string())
                                        .color(pal.up)
                                        .size(11.0),
                                );
                            }
                        },
                    );
                });
            });
    }

    pub(crate) fn frame_central(&mut self, ctx: &egui::Context, pal: &theme::Palette, texts: &i18n::T, live: bool) {
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(pal.bg)
                    .inner_margin(egui::Margin::same(10)),
            )
            .show(ctx, |ui| {
                self.zone_rects[4] = Some(ui.max_rect());
                // Page transition (2.10.19 audit: view switches
                // were the last instant cut in the app): the
                // incoming page fades in over the 180ms
                // baseline. Opacity only -- layout, hit rects
                // and data are live from the first frame, so
                // fast Tab cycling never waits on animation.
                {
                    let now = ctx.input(|i| i.time);
                    let key = match self.view {
                        View::Wall => 0u8, View::Focus => 1,
                        View::List => 2, View::Settings => 3, View::Data => 4, View::Smart => 5,
                    };
                    let started: f64 = ctx.data_mut(|d| {
                        let v = d.get_temp_mut_or_insert_with(
                            egui::Id::new("fx_page"), || (key, now));
                        if v.0 != key { *v = (key, now); }
                        v.1
                    });
                    let fx = anim::entrance((now - started) as f32);
                    if fx < 1.0 {
                        ui.set_opacity(0.45 + 0.55 * fx);
                        ctx.request_repaint();
                    }
                }
                match self.view {
                    View::Wall => self.ui_wall(ui, pal, texts),
                    View::Focus => self.ui_focus(ui, pal, texts, live),
                    View::List => self.ui_list(ui, pal, texts),
                    View::Data => self.ui_data(ui, pal, texts),
                    View::Smart => self.ui_smart(ui, pal, texts),
                    View::Settings => self.ui_settings(ui, ctx, texts),
                }
            });
    }

    pub(crate) fn frame_overlays(&mut self, ctx: &egui::Context, pal: &theme::Palette, texts: &i18n::T, live: bool, frame_start: Instant) {
        self.draw_focus_frame(ctx, pal, texts);
        self.ui_header_menu(ctx, pal, texts);
        // Coin picker dropdown (1/2/3 or header market buttons)
        if self.picker_open.is_some() {
            self.ui_picker(ctx, pal, texts);
        }
        self.ui_cheatsheet(ctx, pal, texts);
        self.ui_settings_return_popup(ctx, pal);
        self.ui_smart_toasts(ctx, pal);
        self.ui_resize_handles(ctx);
        self.record_frame(frame_start);

        self.screenshot_hook(ctx, live);
    }

}
