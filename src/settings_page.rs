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
        // Immediate apply (2.10.23, Yip: 改動即套用): the
        // draft is only an edit buffer; every edit applies
        // to the live settings and saves to DB in the same
        // frame. No OK/Cancel/Apply, no leave popup. The
        // backup is the entry snapshot Restore returns to.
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
        let (edited, _confirmed, action) =
            settings_ui::draw(ui, &applied, draft, texts, &db_path, rows, db_size, &monitors);
        if edited {
            // Apply + save now (2.10.23). Side effects that
            // used to wait for Hold-to-confirm run here too:
            // points refetch, default scope/TF switch live.
            let draft_now = self.settings_draft.clone().unwrap();
            self.settings.apply_page_draft(&draft_now);
            self.settings.save(&self.db);
            self.saved_at = Some(Instant::now());
            theme::apply(ctx, theme::resolve_dark(self.settings.theme), self.settings.accent_hue);
            if self.settings.points != old_points {
                let pts = self.settings.points;
                self.settings.points = old_points;
                self.set_points(pts);
                if let Some(d) = self.settings_draft.as_mut() {
                    d.points = self.settings.points;
                }
            }
            if self.settings.default_scope != old_scope {
                self.scope = self.settings.default_scope;
                self.on_scope_or_tf_changed();
            }
            if self.settings.default_tf != old_tf {
                self.tf = self.settings.default_tf.clone();
                self.on_scope_or_tf_changed();
            }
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
                // Back (2.10.23): straight to the entry page,
                // edits already applied -- no popup.
                let target = self.settings_return_view;
                self.switch_view(target);
            }
            SettingsAction::Restore => {
                // Restore (2.10.23): re-apply the entry
                // snapshot immediately, stay on the page.
                if let Some(backup) = self.settings_backup.clone() {
                    self.settings_draft = Some(backup.clone());
                    self.settings.apply_page_draft(&backup);
                    self.settings.save(&self.db);
                    self.saved_at = Some(Instant::now());
                    theme::apply(ctx, theme::resolve_dark(self.settings.theme), self.settings.accent_hue);
                }
            }
            SettingsAction::None => {}
        }
    }
}

