//! Settings page glue (controls live in settings_ui).
//! Split from main.rs in 2.10.0; behaviour unchanged.

use crate::*;

impl App {
    pub(crate) fn ui_settings(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, texts: &i18n::T) {
        let db_path = self.db.path.display().to_string();
        let rows = self.db.candle_count();
        let db_size = self.db.file_size();
        let old_points = self.settings.points;
        let old_scope = self.settings.default_scope;
        let old_tf = self.settings.default_tf.clone();
        // Draft + live preview (2.9.27): edits preview on the
        // page immediately (visual fields), Hold to confirm
        // saves everything, leaving unconfirmed reverts.
        if self.settings_draft.is_none() {
            self.settings_draft = Some(self.settings.clone());
            self.settings_backup = Some(self.settings.clone());
        }
        let applied = self.settings_backup.clone().unwrap_or_else(|| self.settings.clone());
        // Live monitor list for the Dock monitor dropdown
        // (2.9.44): key = work rect, label = number + size.
        let zh = self.settings.lang == hyperliquid_terminal::settings::Lang::Zh;
        let monitors: Vec<(String, String)> = Self::monitors(ctx)
            .iter()
            .enumerate()
            .map(|(i, (work, mon, _ppp, primary))| {
                let key = format!("{:.0},{:.0},{:.0},{:.0}", work.0, work.1, work.2, work.3);
                let label = format!(
                    "{} {} · {:.0}×{:.0}{}",
                    if zh { "螢幕" } else { "Monitor" },
                    i + 1,
                    mon.2 - mon.0,
                    mon.3 - mon.1,
                    if *primary {
                        if zh { "（主）" } else { " (primary)" }
                    } else {
                        ""
                    },
                );
                (key, label)
            })
            .collect();
        let draft = self.settings_draft.as_mut().unwrap();
        let (edited, confirmed, action) =
            settings_ui::draw(ui, &applied, draft, texts, &db_path, rows, db_size, &monitors);
        if edited {
            let draft_now = self.settings_draft.clone().unwrap();
            self.settings.apply_preview_fields(&draft_now);
        }
        if confirmed && applied.page_draft_dirty(self.settings_draft.as_ref().unwrap()) {
            // Border firework from the confirm button (2.9.48).
            if let Some(r) = ui.ctx().data(|d| {
                d.get_temp::<Rect>(egui::Id::new("settings-hold-confirm-rect"))
            }) {
                self.firework = Some((Instant::now(), r));
            }
            let draft = self.settings_draft.clone().unwrap();
            let draft = &draft;
            self.settings.apply_page_draft(draft);
            self.settings.save(&self.db);
            self.saved_at = Some(Instant::now());
            theme::apply(ctx, theme::resolve_dark(self.settings.theme), self.settings.accent_hue);
            // font size eases toward its target in update()
            // points change applies immediately: slice from DB / refetch
            if self.settings.points != old_points {
                let pts = self.settings.points;
                self.settings.points = old_points;
                self.set_points(pts);
            }
            // default scope/tf also switch the current view right away
            if self.settings.default_scope != old_scope {
                self.scope = self.settings.default_scope;
                self.on_scope_or_tf_changed();
            }
            if self.settings.default_tf != old_tf {
                self.tf = self.settings.default_tf.clone();
                self.on_scope_or_tf_changed();
            }
            self.settings_backup = Some(self.settings.clone());
        }
        match action {
            SettingsAction::ClearData => {
                self.db.clear_market_data();
                self.candles.clear();
                self.focus_candles.clear();
                self.focus_fetched_at.clear();
                self.focus_attempt_at.clear();
                self.candle_fetched_at.clear();
                self.status_msg = texts.cleared.to_string();
                self.last_meta_at = None;
            }
            SettingsAction::ExportCsv => self.export_csv(),
            SettingsAction::Back => {
                // Back click (2.10.3): popup first, confirm
                // leaves to the entry page.
                let target = self.settings_return_view;
                self.open_settings_return_popup(target);
            }
            SettingsAction::Restore => {
                // Restore click (2.10.3): same popup, restore
                // flavour; confirm discards the draft.
                self.settings_popup_restore = true;
                self.settings_return_sel_right = false;
                self.settings_return_popup = true;
            }
            SettingsAction::None => {}
        }
    }
}

