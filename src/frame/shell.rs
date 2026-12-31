//! Layout persistence + animation/Dock shells (split from frame.rs in 2.10.42).

use crate::*;

impl App {
    pub(crate) fn frame_persist_layout(&mut self, ctx: &egui::Context) {
        // Layout memory (2.8): persist window rect + view/scope/TF/
        // tab every 2s when changed (not in mini mode).
        if !self.mini && self.win_anim.is_none()
            && self.layout_saved_at.elapsed() >= Duration::from_secs(2) {
            self.layout_saved_at = Instant::now();
            if let Some(rect) = ctx.input(|i| i.viewport().outer_rect) {
                let view_key = match self.view {
                    View::Wall => "wall",
                    View::Ripple => "ripple",
                    View::List => "list",
                    View::Focus => "single",
                    View::Settings => "settings",
                };
                let layout = format!(
                    "{:.0},{:.0},{:.0},{:.0},{},{},{},{}",
                    rect.min.x,
                    rect.min.y,
                    rect.width(),
                    rect.height(),
                    view_key,
                    self.scope.key(),
                    self.tf,
                    if self.list_watch_tab { 1 } else { 0 }
                );
                if layout != self.last_layout {
                    self.last_layout = layout;
                    // Writer thread (2.10.49): 8 inline
                    // set_setting writes on the UI thread
                    // could each wait on a background
                    // writer's lock; now they queue.
                    let _ = self.db_writer.send(DbWrite::Settings(vec![
                        ("layout_x".to_string(), format!("{:.0}", rect.min.x)),
                        ("layout_y".to_string(), format!("{:.0}", rect.min.y)),
                        ("layout_w".to_string(), format!("{:.0}", rect.width())),
                        ("layout_h".to_string(), format!("{:.0}", rect.height())),
                        ("layout_view".to_string(), view_key.to_string()),
                        ("layout_scope".to_string(), self.scope.key().to_string()),
                        ("layout_tf".to_string(), self.tf.clone()),
                        (
                            "layout_watch_tab".to_string(),
                            if self.list_watch_tab { "1" } else { "0" }.to_string(),
                        ),
                    ]));
                }
            }
        }

        // Persist Single candle count when the user changes it.
        // No per-frame DB read (2.9.40).
        let vis = clamp_points(self.chart_view.visible);
        if self.last_single_visible != vis {
            if self.last_single_visible != 0 {
                let _ = self.db_writer.send(DbWrite::Settings(vec![(
                    "single_visible".to_string(),
                    vis.to_string(),
                )]));
            }
            self.last_single_visible = vis;
        }
        // 2.9.41: Dock position is recorded in the DB
        // (dock_x/dock_y, see pin_dock).
        // Recomputed by the search edits during UI build below.
        self.text_input_focused = false;
    }

    pub(crate) fn frame_anim_or_mini(&mut self, ctx: &egui::Context, pal: &theme::Palette, texts: &i18n::T, live: bool, frame_start: Instant) -> bool {
        // ---- Window animation frame (2.9.30 lag fix): while
        // the rect lerps, draw only a lightweight shell (title
        // bar + mode toggle row + clock) instead of the full
        // Wall/Dock. Redrawing 24 charts into a wgpu surface
        // that is being recreated every resize frame was the
        // visible stutter; the shell keeps the toggle coherent.
        if self.win_anim.is_some() {
            self.ui_title_bar(ctx, pal, self.mini);
            let zh = self.settings.lang == Lang::Zh;
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(pal.bg).inner_margin(egui::Margin::same(10)))
                .show(ctx, |ui| {
                    let avail = ui.available_size();
                    let (rect, _) = ui.allocate_exact_size(avail, egui::Sense::hover());
                    let painter = ui.painter_at(rect);
                    // Bottom toggle row, same look as Dock/sidebar.
                    let row_h = 36.0;
                    // Mini row = Dock mode cell (2.10.2):
                    // same width as a ticker cell and same
                    // 16px side margin as the Dock content,
                    // so the toggle does not jump on landing.
                    let row = egui::Rect::from_min_size(
                        egui::Pos2::new(
                            rect.left() + if self.mini { 6.0 } else { 0.0 },
                            rect.bottom() - row_h,
                        ),
                        Vec2::new(
                            if self.mini {
                                (DOCK_W - 32.0 - 24.0) / 5.0
                            } else {
                                rect.width().min(196.0)
                            },
                            row_h,
                        ),
                    );
                    draw_mode_toggle(
                        &painter,
                        row,
                        if self.mini { "Hold to Dashboard" } else { "Hold to Dock" },
                        self.mini,
                        self.hold_toggle_visual().0,
                        self.hold_toggle_visual().1,
                        ctx.pixels_per_point(),
                        pal,
                    );
                    if self.settings.show_clock {
                        painter.text(
                            egui::Pos2::new(rect.right(), rect.bottom() - 46.0),
                            egui::Align2::RIGHT_BOTTOM,
                            clock_text(self.settings.clock_tz_min),
                            egui::FontId::proportional(CLOCK_FONT_PT), pal.text);
                    }
                    let _ = zh;
                });
            ctx.request_repaint();
            self.record_frame(frame_start);
            return true;
        }

        // ---- Mini mode (2.8): always-on-top small window, one
        // coin's price / 24h% / sparkline; M or button restores. ----
        if self.mini {
            self.ui_title_bar(ctx, pal, true);
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(pal.bg)
                        // Side margins 16 (2.9.44): info text
                        // and chart edge sat flush/clipped at
                        // 8 on the real machine; 16 gives the
                        // Dock breathing room both sides.
                        .inner_margin(egui::Margin { left: 16, right: 16, top: 8, bottom: 8 }),
                )
                .show(ctx, |ui| self.ui_mini(ui, pal, texts));
            self.ui_cheatsheet(ctx, pal, texts);
            self.record_frame(frame_start);
            self.ui_settings_return_popup(ctx, pal);
        self.screenshot_hook(ctx, live);
            return true;
        }
        false
    }
}
