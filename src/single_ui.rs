//! Single (focus) chart UI.
//! Split from main.rs in 2.10.0; behaviour unchanged.

use crate::*;

impl App {
    pub(crate) fn ui_focus(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, texts: &i18n::T, _live: bool) {
        if self.markets.is_empty() {
            ui.label(texts.loading);
            return;
        }
        self.focus_idx = self.focus_idx.min(self.markets.len() - 1);
        let m = self.markets[self.focus_idx].clone();
        // Pure candle: always fetch the 300-candle long window on
        // demand (shown count is 60..180 of it) + 1d high/low.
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
        // Shown count is always clamped 60..=180.
        self.chart_view.visible = clamp_points(self.chart_view.visible);
        // Wheel over the chart area: ±1 shown candle per notch.
        let avail_rect = ui.available_rect_before_wrap();
        let pointer_over = ui
            .ctx()
            .input(|i| i.pointer.hover_pos())
            .map(|p| avail_rect.contains(p))
            .unwrap_or(false);
        if pointer_over {
            // Smooth wheel (2.10.23): smooth delta spread
            // over frames, candles step +-1 gradually.
            let raw_y = ui.ctx().input(|i| i.smooth_scroll_delta.y);
            if raw_y != 0.0 {
                ui.ctx().request_repaint();
                // Chart convention (2.9): wheel UP zooms in
                // (fewer shown candles), DOWN zooms out (more).
                // Wall points keep their own direction (up = +1
                // point, user-specified) — the two are defined
                // separately on purpose, see shortcuts panel.
                self.focus_wheel_accum_px += raw_y;
                let (shown, remainder) =
                    wheel_points(self.chart_view.visible, -self.focus_wheel_accum_px);
                self.focus_wheel_accum_px = -remainder;
                if shown != self.chart_view.visible {
                    self.chart_view.visible = shown;
                    self.chart_view.offset = 0;
                }
            }
        }
        let (vis_start, vis_end) = chart::visible_range(cs.len(), &self.chart_view);
        let vis_count = vis_end - vis_start;
        // Crosshair OHLCV readout (one line, reserved height).
        if let Some(idx) = self.hovered {
            if let Some(c) = cs.get(idx) {
                let when = chrono::DateTime::from_timestamp_millis(c.ts)
                    .map(|d| d.with_timezone(&chrono::Local).format("%m-%d %H:%M").to_string())
                    .unwrap_or_default();
                ui.label(
                    RichText::new(format!(
                        "{}  O {}  H {}  L {}  C {}  Vol {:.2}   ·   {} {} {}×{}",
                        when,
                        fmt_price(c.open),
                        fmt_price(c.high),
                        fmt_price(c.low),
                        fmt_price(c.close),
                        c.volume,
                        texts.showing,
                        vis_count,
                        vis_count,
                        self.tf
                    ))
                    .color(pal.muted)
                    .size(12.0),
                );
            } else {
                ui.label(RichText::new(" ").size(12.0));
            }
        } else {
            ui.label(
                RichText::new(format!(
                    "{} {} {}×{} · {}",
                    texts.showing, vis_count, vis_count, self.tf, texts.single_chart
                ))
                .color(pal.muted)
                .size(12.0),
            );
        }

        let avail = ui.available_size();
        // Bottom stats row removed (2.9.38): Price / 24h Change
        // / Volume / High-Low / Funding / OI already live in
        // the header; the chart now fills the full height.
        let chart_rect = Rect::from_min_size(
            ui.min_rect().min + Vec2::new(0.0, ui.cursor().top() - ui.min_rect().top()),
            Vec2::new(avail.x, avail.y.max(120.0)),
        );
        let mut view = self.chart_view;
        let (hovered, pill_hover) = chart::draw_focus(
            ui,
            chart_rect,
            cs,
            self.settings.show_volume,
            pal,
            self.settings.volume_color,
            &mut view,
            self.pill_sync_ts,
            &self.tf.clone(),
            self.settings.clock_tz_min,
        );
        self.hovered = hovered;
        // Pill sync (2.10.8): direct hover sets the sync
        // time for every other chart; a sync time carried
        // in from Wall/Dock/List stays while the pointer is
        // on this page, clears when it leaves the page.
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
        // draw_focus may reset on double-click (back to 100 shown).
        view.visible = clamp_points(view.visible);
        self.chart_view = view;

    }

}

