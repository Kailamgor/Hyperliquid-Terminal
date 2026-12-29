//! Settings page glue (controls live in settings_ui).
//! Split from main.rs in 2.10.0; behaviour unchanged.

use crate::*;

impl App {
    pub(crate) fn ui_settings(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, texts: &i18n::T) {
        let db_path = self.db.path.display().to_string();
        // DB stats at most once a second (2.10.50):
        // candle_count() is a full index scan on a
        // mature DB and used to run every settings
        // frame; file_size is a stat but rides along.
        let maint = self.db_maint.snapshot();
        let (rows, db_size) = match self.db_stats_cache {
            Some((at, rows, size)) if at.elapsed() < Duration::from_secs(1) => (rows, size),
            _ => {
                let size = self.db.file_size();
                // Row count: maintenance thread owns it
                // for large DBs (COUNT(*) cold-cache scan
                // stalls frames); small DBs count inline
                // so the number is there instantly.
                let rows = if maint.rows >= 0 {
                    maint.rows
                } else if size < 64 * 1024 * 1024 {
                    self.db.candle_count()
                } else {
                    -1 // counted in background, shows as …
                };
                self.db_stats_cache = Some((Instant::now(), rows, size));
                (rows, size)
            }
        };
        let old_db_cap_mb = self.settings.db_cap_mb;
        let old_points = self.settings.points;
        let old_scope = self.settings.default_scope;
        let old_tf = self.settings.default_tf.clone();
        // Immediate apply (2.10.23, Yip: 改動即套用): the
        // draft is only an edit buffer; every edit applies
        // to the live settings and saves to DB in the same
        // frame. No OK/Cancel/Apply, no leave popup. The
        // backup is the entry snapshot (kept for the
        // dormant restore path; no Restore button, 2.10.26).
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
            settings_ui::draw(ui, &applied, draft, texts, &db_path, rows, db_size, &maint, &monitors);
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
            if self.settings.db_cap_mb != old_db_cap_mb {
                // Immediate apply (2.10.50): publish the
                // new cap and wake maintenance now; if
                // the file is over the new cap, slimming
                // starts in the background within ~1s.
                self.db_maint.cap_bytes.store(
                    (self.settings.db_cap_mb.max(1) as u64) * 1024 * 1024,
                    std::sync::atomic::Ordering::Relaxed,
                );
                self.db_maint
                    .check_now
                    .store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
        match action {
            SettingsAction::ClearData => {
                // Background batched clear (2.10.50):
                // the old inline full-table DELETE froze
                // the UI on a large DB ("清除後會卡死").
                // Screen data stays truthful while it
                // runs; poll_messages drops the in-memory
                // caches + refetches when it finishes.
                if maint.state != DbMaintState::Clearing {
                    let _ = self.db_maint_tx.send(DbMaintCmd::ClearData);
                    self.status_msg = texts.db_clearing.to_string();
                }
            }
            SettingsAction::ExportCsv => self.export_csv(),
            SettingsAction::None => {}
        }
    }
}

