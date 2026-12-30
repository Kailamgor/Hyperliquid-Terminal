//! eframe update loop (2.10.42 split): `update` only orchestrates.
//! - `prelude`: theme/font scaling, polling, repaint pacing
//! - `input`: keyboard/gesture handling
//! - `shell`: layout persistence, animation/Dock shells
//! - `chrome`: title bar, ticker, sidebar, header, bottom bar,
//!   central page dispatch, overlays
//! Behaviour unchanged from the single-file frame.rs.

mod chrome;
mod input;
mod prelude;
mod shell;
mod sidebar;

use crate::*;

impl eframe::App for App {
    /// Clear colour follows the theme background. The default (black)
    /// showed through the 2px unpainted gap beside the sidebar as a
    /// black strip in light theme.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        let bg = theme::palette(theme::resolve_dark(self.settings.theme), self.settings.accent_hue).bg;
        [
            bg.r() as f32 / 255.0,
            bg.g() as f32 / 255.0,
            bg.b() as f32 / 255.0,
            1.0,
        ]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Heartbeat for the watchdog + renderer marker
        // (2.10.49): first frame proves the renderer and
        // App::new both completed.
        note_frame(self.frames + 1);
        let (pal, texts, live, frame_start) = self.frame_prelude(ctx);
        self.frame_keyboard(ctx);
        self.frame_persist_layout(ctx);
        if self.frame_anim_or_mini(ctx, &pal, &texts, live, frame_start) {
            return;
        }
        self.poll_ripple_alarms();
        self.frame_title_ticker(ctx, &pal, &texts);
        self.frame_sidebar(ctx, &pal, &texts, live);
        self.frame_header(ctx, &pal, &texts, live);
        self.frame_statusbar(ctx, &pal, &texts, live);
        self.frame_central(ctx, &pal, &texts, live);
        self.frame_overlays(ctx, &pal, &texts, live, frame_start);
    }
}
