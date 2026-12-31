//! App construction and settings restore.
//! Split from main.rs in 2.10.0; behaviour unchanged.

use crate::*;

impl App {
    pub(crate) fn new(
        cc: &eframe::CreationContext<'_>,
        bundle: Option<StartupBundle>,
    ) -> App {
        startup_log("App::new begin");
        load_cjk_font(&cc.egui_ctx);
        startup_log("font loaded");
        let (bundle_db, prefetch) = match bundle {
            Some(b) => (b.db, b.prefetch),
            None => (None, None),
        };
        let db_path = env_override("DB")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(default_db_path);
        // Reuse main's connection when present (2.10.49):
        // no second open, no WAL checkpoint stall.
        let mut db = match bundle_db {
            Some(db) => {
                startup_log(&format!("db reused from main: {}", db.path.display()));
                db
            }
            None => match Db::open(db_path.clone()) {
                Ok(db) => { startup_log(&format!("db open ok: {}", db_path.display())); db }
                Err(e) => {
                    // Never die silently on a locked/corrupt DB: log it
                    // and fall back to a fresh DB in the temp dir.
                    startup_log(&format!("db open FAILED ({e}) at {}; falling back to temp db", db_path.display()));
                    let fallback = std::env::temp_dir().join("hyperliquid-terminal-fallback.db");
                    Db::open(fallback).expect("open fallback sqlite db")
                }
            },
        };
        // UI connection busy budget (2.10.49): reads in
        // WAL never block; the few remaining inline
        // writes (settings save on user action) may wait
        // at most 250ms on a background writer -- a frame
        // can never stall into "not responding" on DB.
        db.set_busy_timeout_ms(250);
        let mut settings = Settings::load(&db);
        startup_log("settings loaded");
        // Dev/preview overrides (not persisted): HLTERMINAL_THEME=
        // light|dark, HLTERMINAL_CHART=candle|line (HLWALL_* legacy ok).
        match env_override("THEME").as_deref() {
            Some("light") => settings.theme = ThemeMode::Light,
            Some("dark") => settings.theme = ThemeMode::Dark,
            _ => {}
        }
        if let Some(v) = env_override("ACCENT") {
            settings.accent = AccentColor::from_key(&v);
            settings.accent_hue = settings.accent.hue();
        }
        // HLTERMINAL_FONT=auto|small|medium|large, HLTERMINAL_POINTS=60..180
        if let Some(v) = env_override("FONT") {
            settings.font_size = FontSize::from_key(&v);
            settings.font_auto = settings.font_size == FontSize::Auto;
            settings.font_custom_pct =
                (settings.font_size.fixed_scale() * 100.0).round() as i64;
            settings.sync_font_tier();
        }
        if let Some(v) = env_override("POINTS") {
            if let Ok(n) = v.parse::<usize>() {
                settings.points = clamp_points(n);
            }
        }
        // HLTERMINAL_GRID=24|1|2x2|2x4 preview override (not persisted)
        if let Some(v) = env_override("GRID") {
            settings.grid_mode = GridMode::from_key(&v);
        }
        // HLTERMINAL_DB_SLOW=1|0 preview override (not
        // persisted): screenshot the slow toggle +
        // sidebar marker in either state.
        match env_override("DB_SLOW").as_deref() {
            Some("1") => settings.db_slow_mode = true,
            Some("0") => settings.db_slow_mode = false,
            _ => {}
        }
        // Background DB maintenance (2.10.50; prune
        // rules from 2.10.49 unchanged): ONE thread owns
        // retention prune (delayed 15s, once per ~20h
        // via last_prune_ms, chunked deletes), size-cap
        // slimming (stat check every 60s + on cap change;
        // freelist reclaim first, then oldest-candle
        // batches, newest 300/series protected) and
        // clear-data (batched, progress in shared
        // status). Startup itself only stats the file:
        // an over-cap DB (the reported 1.70 GB) is
        // flagged in the shared status immediately and
        // slimmed in the background after the same 15s
        // first-page grace -- first paint never waits,
        // first-page load never competes. Open retried
        // instead of silently dying under a lock.
        let db_maint = std::sync::Arc::new(DbMaintShared::new(settings.db_cap_mb));
        let (db_maint_tx, db_maint_rx) = channel::<DbMaintCmd>();
        {
            let size = db.file_size();
            let cap = db_maint.cap_bytes.load(std::sync::atomic::Ordering::Relaxed);
            if let Ok(mut st) = db_maint.status.lock() {
                st.size_bytes = size;
                st.over_cap = size > cap;
            }
            startup_log(&format!(
                "db size {size} bytes, cap {cap} bytes{}",
                if size > cap { " (over cap, background slim queued)" } else { "" }
            ));
        }
        {
            let (path, days) = (db.path.clone(), settings.retention_days);
            let shared = db_maint.clone();
            std::thread::spawn(move || {
                use std::sync::atomic::Ordering;
                let mut bg = None;
                for attempt in 0..15 {
                    match Db::open(path.clone()) {
                        Ok(opened) => {
                            bg = Some(opened);
                            break;
                        }
                        Err(e) => {
                            if attempt == 14 {
                                startup_log(&format!("db maintenance open FAILED after retries: {e}"));
                            }
                            std::thread::sleep(Duration::from_secs(2));
                        }
                    }
                }
                let Some(bg) = bg else { return };
                bg.set_busy_timeout_ms(10_000);
                // Row count for the settings page, counted
                // here so the UI never scans a large index.
                if let Ok(mut st) = shared.status.lock() {
                    st.rows = bg.candle_count();
                    st.size_bytes = bg.file_size();
                }
                startup_log("db maintenance ready");
                // First-page grace before prune/slim work.
                std::thread::sleep(Duration::from_secs(15));
                let mut prune_checked = false;
                let mut last_cap_check = Instant::now() - Duration::from_secs(61);
                loop {
                    // Clear requests first: user-initiated,
                    // progress visible in settings.
                    while let Ok(cmd) = db_maint_rx.try_recv() {
                        match cmd {
                            DbMaintCmd::ClearData => {
                                shared.clearing.store(true, Ordering::Relaxed);
                                if let Ok(mut st) = shared.status.lock() {
                                    st.state = DbMaintState::Clearing;
                                    st.done_rows = 0;
                                    st.total_rows = 0;
                                }
                                let started = Instant::now();
                                let shared_cb = shared.clone();
                                let report = bg.clear_market_data_batched(&mut |p| {
                                    if let Ok(mut st) = shared_cb.status.lock() {
                                        st.done_rows = p.done_rows;
                                        st.total_rows = p.total_rows;
                                    }
                                });
                                shared.clearing.store(false, Ordering::Relaxed);
                                let cap = shared.cap_bytes.load(Ordering::Relaxed);
                                if let Ok(mut st) = shared.status.lock() {
                                    st.state = DbMaintState::Idle;
                                    st.size_bytes = report.after_bytes;
                                    st.rows = bg.candle_count();
                                    st.over_cap = report.after_bytes > cap;
                                    st.floor_reached = false;
                                    st.clear_done_seq += 1;
                                }
                                startup_log(&format!(
                                    "clear done: {} rows, {} -> {} bytes in {}ms{}",
                                    report.deleted_rows,
                                    report.before_bytes,
                                    report.after_bytes,
                                    started.elapsed().as_millis(),
                                    report.error.as_deref().map(|e| format!(" ({e})")).unwrap_or_default()
                                ));
                            }
                        }
                    }
                    if !prune_checked {
                        prune_checked = true;
                        let last_prune = bg
                            .get_setting("last_prune_ms")
                            .and_then(|v| v.parse::<i64>().ok())
                            .unwrap_or(0);
                        if now_ms() - last_prune < 20 * 3_600_000 {
                            startup_log("prune skipped (ran within 20h)");
                        } else {
                            let started = Instant::now();
                            let deleted = bg.prune(days, now_ms());
                            bg.set_setting("last_prune_ms", &now_ms().to_string());
                            startup_log(&format!(
                                "prune done: {deleted} rows in {}ms",
                                started.elapsed().as_millis()
                            ));
                        }
                    }
                    let check_now = shared.check_now.swap(false, Ordering::Relaxed);
                    if check_now || last_cap_check.elapsed() >= Duration::from_secs(60) {
                        last_cap_check = Instant::now();
                        let cap = shared.cap_bytes.load(Ordering::Relaxed);
                        let size = bg.file_size();
                        if let Ok(mut st) = shared.status.lock() {
                            st.size_bytes = size;
                            st.rows = bg.candle_count();
                            st.over_cap = size > cap;
                            if size <= cap {
                                st.floor_reached = false;
                            }
                        }
                        if size > cap {
                            if let Ok(mut st) = shared.status.lock() {
                                st.state = DbMaintState::Slimming;
                                st.done_rows = 0;
                                st.total_rows = 0;
                            }
                            let started = Instant::now();
                            let shared_cb = shared.clone();
                            let report = bg.slim_to_cap(cap, &mut |p| {
                                if let Ok(mut st) = shared_cb.status.lock() {
                                    st.done_rows = p.done_rows;
                                }
                            });
                            if let Ok(mut st) = shared.status.lock() {
                                st.state = DbMaintState::Idle;
                                st.size_bytes = report.after_bytes;
                                st.rows = bg.candle_count();
                                st.over_cap = report.after_bytes > cap;
                                st.floor_reached = report.floor_reached;
                                st.slim_done_seq += 1;
                            }
                            startup_log(&format!(
                                "slim done: {} -> {} bytes (cap {}), deleted {} rows{} in {}ms{}",
                                report.before_bytes,
                                report.after_bytes,
                                cap,
                                report.deleted_rows,
                                if report.converted { ", legacy db converted" } else { "" },
                                started.elapsed().as_millis(),
                                report.error.as_deref().map(|e| format!(" ({e})")).unwrap_or_default()
                            ));
                        }
                    }
                    std::thread::sleep(Duration::from_secs(1));
                }
            });
        }
        // Layout memory (2.8): last scope/TF/view/tab restore;
        // env preview overrides still win. Window rect restores
        // in main() via the viewport builder.
        let scope = db
            .get_setting("layout_scope")
            .map(|v| Scope::from_key(&v))
            .unwrap_or(settings.default_scope);
        let tf = db
            .get_setting("layout_tf")
            .filter(|v| TIMEFRAMES.contains(&v.as_str()))
            .unwrap_or_else(|| settings.default_tf.clone());
        let layout_view = db.get_setting("layout_view");
        let layout_watch_tab = db.get_setting("layout_watch_tab").as_deref() == Some("1");
        let dock_scope = db
            .get_setting("dock_scope")
            .map(|v| Scope::from_key(&v))
            .unwrap_or(Scope::Hl);
        let dock_grid = match env_override("DOCK_GRID").as_deref() {
            Some("4") => 4,
            Some("8") => 8,
            Some(_) => 1,
            None => match db.get_setting("dock_grid").as_deref() {
                Some("4") => 4,
                Some("8") => 8,
                _ => 1,
            },
        };
        let dock_carousel_on = db.get_setting("dock_carousel").as_deref() != Some("0");
        // Instant display from DB, then background refresh.
        let markets = db.load_last_markets(scope);
        let coins: Vec<String> = markets.iter().take(WALL_COUNT).map(|m| m.coin.clone()).collect();
        let candles = db.load_candles_batch(&coins, &tf, settings.points);
        startup_log(&format!(
            "cache loaded: {} markets, {} candle series",
            markets.len(),
            candles.len()
        ));
        // Cold-start prefetch adoption (2.10.49): main
        // already spawned the first meta fetch + WS
        // trunk before run_native; adopt their channel.
        // meta_in_flight only when the guessed scope
        // matches -- a mismatch reply is discarded by
        // the gen/scope gate and frame_prelude requests
        // fresh immediately.
        let (tx, rx, prefetch_meta_in_flight, prefetch_trunk) = match prefetch {
            Some(p) => {
                let in_flight = p.scope == scope;
                startup_log(&format!(
                    "prefetch adopted: meta_in_flight={in_flight} trunk=on"
                ));
                (p.tx, p.rx, in_flight, Some((p.ws_trunk_ctl, p.ws_trunk_gen)))
            }
            None => {
                let (tx, rx) = channel();
                (tx, rx, false, None)
            }
        };
        // Self-update (2.9.19): one quiet check so the
        // version button can badge a new release,
        // Tailscale-style. Delayed 15s (2.10.49 cold
        // start): GitHub DNS/TLS/JSON must not compete
        // with the first meta/candle burst; the badge
        // simply appears a few seconds later. Any
        // HLTERMINAL_UPDATE preview state suppresses the
        // startup check so screenshots keep the faked state.
        if env_override("UPDATE").is_none() {
            let txu = tx.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(15));
                let _ = txu.send(Msg::UpdateCheck(update::check_latest()));
            });
        }
        // Rank history off the startup path (2.10.49):
        // background load, merged in poll_messages.
        {
            let path = db.path.clone();
            let txr = tx.clone();
            std::thread::spawn(move || {
                if let Ok(rdb) = Db::open(path) {
                    let hist = rdb.load_rank_history(
                        now_ms()
                            - hyperliquid_terminal::model::RANK_HISTORY_KEEP_MS,
                    );
                    let _ = txr.send(Msg::RankHistory(hist));
                }
            });
        }
        let (db_writer, db_writer_rx) = channel::<DbWrite>();
        {
            let path = db.path.clone();
            let maint_shared = db_maint.clone();
            std::thread::spawn(move || {
                // Writer open retried (2.10.49): before
                // this, one busy-lock failure at startup
                // killed the writer for the whole session
                // and every candle/settings write queued
                // into a dead channel. Writes arriving
                // during the retry wait in the channel.
                let mut wdb = None;
                for attempt in 0..30 {
                    match Db::open(path.clone()) {
                        Ok(opened) => {
                            wdb = Some(opened);
                            break;
                        }
                        Err(e) => {
                            if attempt == 29 {
                                startup_log(&format!(
                                    "db writer open FAILED after retries: {e}; writes will queue undelivered"
                                ));
                            }
                            std::thread::sleep(Duration::from_secs(1));
                        }
                    }
                }
                let Some(mut wdb) = wdb else {
                    // Drain forever so senders never block
                    // or grow memory without bound... the
                    // channel is unbounded, so just drop
                    // messages as they arrive.
                    while db_writer_rx.recv().is_ok() {}
                    return;
                };
                wdb.set_busy_timeout_ms(10_000);
                startup_log("db writer ready");
                while let Ok(write) = db_writer_rx.recv() {
                    // Clear in progress (2.10.50): drop
                    // candle writes so fresh rows
                    // cannot resurrect behind the delete
                    // cursor; they refetch after the
                    // clear. Settings/markets always land.
                    let clearing = maint_shared
                        .clearing
                        .load(std::sync::atomic::Ordering::Relaxed);
                    match write {
                        DbWrite::Candles(coin, tf, cs) => {
                            if !clearing && !cs.is_empty() {
                                wdb.upsert_candles(&coin, &tf, &cs);
                            }
                        }
                        DbWrite::Settings(pairs) => {
                            for (k, v) in pairs {
                                wdb.set_setting(&k, &v);
                            }
                        }
                        DbWrite::Markets(scope, markets) => {
                            wdb.save_last_markets(scope, &markets);
                        }
                        DbWrite::RankSnapshot { ts, ranks, keep_ms } => {
                            // Rank history survives clear
                            // (2.10.50), so snapshots keep
                            // landing during one.
                            wdb.save_rank_snapshot(ts, &ranks, keep_ms);
                        }
                    }
                }
            });
        }
        theme::apply(&cc.egui_ctx, theme::resolve_dark(settings.theme), settings.accent_hue);
        cc.egui_ctx.set_pixels_per_point(if settings.font_auto {
            1.0
        } else {
            settings.font_custom_pct as f32 / 100.0
        });
        // start_maximized: pending_maximize moves to the
        // Dock monitor first (2.9.44).
        let single_visible = db.get_setting("single_visible")
            .and_then(|v| v.parse::<usize>().ok())
            .map(clamp_points)
            .unwrap_or(chart::FOCUS_DEFAULT_VISIBLE);
        // Wall rank-bubble triggers (2.10.40): restore the
        // unexpired 15-minute windows; stale/corrupt values
        // parse to empty (old DB residual never crashes).
        let rank_triggers = db
            .get_setting("wall_rank_trigger_15m")
            .map(|text| hyperliquid_terminal::model::rank_trigger_parse(&text, now_ms()))
            .unwrap_or_default();
        // Wall bubble rank history (2.10.43): persisted
        // snapshots restore the ~24h baseline across
        // restarts. Loaded on a background thread since
        // 2.10.49 (spawned above, merged in
        // poll_messages) so first paint never waits on
        // ~123k rows; starts empty here.
        let rank_history: std::collections::VecDeque<(i64, HashMap<String, usize>)> =
            std::collections::VecDeque::new();
        let start_maximized = settings.start_maximized;
        let mut app = App {
            db,
            settings,
            view: match env_override("VIEW").as_deref() {
                Some("settings") => View::Settings,
                Some("ripple") => View::Ripple,
                Some("focus") | Some("single") => View::Focus,
                Some("top48") | Some("list") | Some("watchlist") => View::List,
                Some(_) => View::Wall,
                None => match layout_view.as_deref() {
                    Some("list") => View::List,
                    Some("ripple") => View::Ripple,
                    Some("single") => View::Focus,
                    // legacy "data"/"smart" layout falls back to Wall (2.10.50)
                    Some("settings") => View::Settings,
                    _ => View::Wall,
                },
            },
            scope,
            tf,
            markets,
            candles,
            focus_candles: HashMap::new(),
            ws_gen: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
            ws_sub: None,
            ws_trunk_gen: prefetch_trunk
                .as_ref()
                .map(|(_, g)| g.clone())
                .unwrap_or_else(|| {
                    std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0))
                }),
            ws_trunk_ctl: prefetch_trunk.map(|(ctl, _)| ctl),
            ws_trunk_coins: Vec::new(),
            ws_trunk_tf: String::new(),
            ws_candle_at: HashMap::new(),
            ws_trunk_live: false,
            ws_trunk_last_at: None,
            ws_price_hist: HashMap::new(),
            ws_dirty_candles: HashMap::new(),
            ws_db_flush_at: None,
            ws_rerank_at: None,
            ws_markets_save_at: None,
            funding_card_open: env_override("FUNDING_CARD").as_deref() == Some("1"),
            funding_card_anchor: None,
            oi_samples: HashMap::new(),
            focus_fetched_at: HashMap::new(),
            focus_attempt_at: HashMap::new(),
            daily_hl: HashMap::new(),
            focus_idx: 0,
            chart_view: chart::ViewState {
                visible: single_visible,
                offset: 0,
            },
            hovered: None,
            tx,
            rx,
            gen: 1,
            meta_in_flight: prefetch_meta_in_flight,
            candle_in_flight: 0,
            visible_in_flight: 0,
            history_in_flight: 0,
            last_visible_start: None,
            last_history_start: None,
            rate_cooldown_until: None,
            rate_fail_streak: 0,
            rate_tokens: CANDLE_BUDGET_INITIAL,
            rate_tokens_at: Instant::now(),
            candle_queue: Vec::new(),
            candle_queued: HashSet::new(),
            candle_fetched_at: HashMap::new(),
            last_meta_at: if prefetch_meta_in_flight {
                Some(Instant::now())
            } else {
                None
            },
            last_meta_ok: None,
            last_switch: Instant::now(),
            status_msg: String::new(),
            applied_on_top: false,
            frames: 0,
            frame_ms_ema: 0.0,
            frame_ms_peak: 0.0,
            last_single_visible: 0,
            poll_backlog: false,
            wall_complete_logged: false,
            saved_at: None,
            settings_draft: None,
            settings_backup: None,
            settings_return_view: View::Wall,
            settings_exit_armed: false,
            settings_return_popup: env_override("POPUP").as_deref() == Some("1"),
            settings_return_sel_right: false,
            settings_return_target: View::Wall,
            settings_popup_restore: false,
            fx_nav_y: None,
            fx_price_coin: String::new(),
            fx_price_val: 0.0,
            fx_price_flash_at: None,
            fx_price_flash_up: true,
            pill_sync_ts: None,
            settings_scroll_until: None,
            smooth_render_at: None,
            applied_visuals: None,
            applied_font_scale: 1.0,
            candle_in_flight_set: HashSet::new(),
            screenshot_path: env_override("SCREENSHOT"),
            screenshot_sent: false,
            ticker: Vec::new(),
            ticker_offset: 0.0,
            ticker_hovered: false,
            ticker_hist: std::collections::VecDeque::new(),
            ticker_signals: HashMap::new(),
            rank_history,
            rank_deltas: HashMap::new(),
            rank_baseline_label: "24h".to_string(),
            rank_prev: HashMap::new(),
            rank_triggers,
            rank_trigger_saved_at: None,
            db_writer,
            db_maint,
            db_maint_tx,
            db_clear_seen_seq: 0,
            db_stats_cache: None,
            pending_focus_coin: None,
            grid_capacity_mode: GridMode::Wall24,
            wall_watch: false,
            grid_page: env_override("PAGE")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(0),
            page_started: Instant::now(),
            wall_paused: false,
            history_queue: Vec::new(),
            history_queued: HashSet::new(),
            backfill_started: false,
            backfill_due: None,
            top48_query: env_override("QUERY").unwrap_or_default(),
            top48_wanted: true,
            top48_lists: [Vec::new(), Vec::new(), Vec::new()],
            all_markets: Vec::new(),
            top48_scope: scope,
            list_watch_tab: env_override("VIEW").as_deref() == Some("watchlist") || layout_watch_tab,
            picker_open: match env_override("PICKER").as_deref() {
                Some("hl") => Some(Scope::Hl),
                Some("crypto") => Some(Scope::Crypto),
                Some("xyz") => Some(Scope::Xyz),
                _ => None,
            },
            picker_watch: false,
            picker_query: env_override("PICKER_QUERY").unwrap_or_default(),
            picker_sel: 0,
            picker_scroll_to_sel: false,
            focus_wheel_accum_px: 0.0,
            toolbar_wheel: (0, 0.0),
            pinned_focus_coin: None,
            wheel_accum_px: 0.0,
            points_fetch_due: None,
            mini: env_override("MINI").as_deref() == Some("1"),
            meta_fail_count: 0,
            next_retry_at: None,
            layout_saved_at: Instant::now(),
            last_layout: String::new(),
            focus_zone: match env_override("FOCUS").as_deref() {
                Some("sidebar") => Some(FocusZone::Sidebar),
                Some("market") => Some(FocusZone::Market),
                Some("tf") => Some(FocusZone::Timeframe),
                Some("points") => Some(FocusZone::PointsGrid),
                Some("main") => Some(FocusZone::Main),
                _ => None,
            },
            sidebar_sel: 0,
            wall_cursor: env_override("CURSOR")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(0),
            wall_mouse_input_at: None,
            wall_key_input_at: None,
            wall_cols: 6,
            list_sel: 0,
            list_visible_coins: Vec::new(),
            zone_rects: [None; 5],
            sidebar_item_rects: Vec::new(),
            panel_opened_at: Instant::now(),
            picker_rect: None,
            tab_down_at: None,
            tab_shift: false,
            cheatsheet: env_override("CHEATSHEET").as_deref() == Some("1"),
            sidebar_drag: None,
            last_esc_at: None,
            esc_down_at: None,
            esc_long_fired: false,
            text_input_focused: false,
            pending_letter: None,
            list_scroll_to_sel: false,
            prefetch_total: 0,
            prefetch_done: 0,
            daily_pending: HashSet::new(),
            last_prefetch_at: None,
            last_1m_collect_at: None,
            mini_snapshot: None,
            mini_cycle_at: Instant::now(),
            mini_wheel_accum: 0.0,
            dock_scope,
            dock_grid,
            dock_carousel_on,
            win_anim: None,
            firework: None,
            check_started: None,
            check_min_secs: 2.5,
            check_motion: {
                // Preview hook (2.10.30): HLTERMINAL_CHECK_PROGRESS
                // 0..1 seeds the slow-to-fast ramp so early/late
                // checking frames can be screenshot-verified.
                let mut motion = CheckingMotion::new(4.0);
                if let Some(p) = env_override("CHECK_PROGRESS")
                    .and_then(|v| v.parse::<f32>().ok())
                {
                    let target = p.clamp(0.0, 1.0) * 4.0;
                    while motion.elapsed < target {
                        motion.advance((target - motion.elapsed).min(0.1));
                    }
                }
                motion
            },
            pending_update: None,
            dock_landed: false,
            dock_pin_tries: 0,
            pending_maximize: if start_maximized { Some(Instant::now()) } else { None },
            sidebar_toggle_rect: None,
            version_rect: None,
            version_hold_at: None,
            version_hold_fired: false,
            version_hold_release: None,
            hold_toggle_at: None,
            hold_toggle_source: 0,
            hold_toggle_fired: false,
            hold_toggle_release: None,
            update_state: match env_override("UPDATE").as_deref() {
                // Preview overrides: fake update states for
                // screenshots (2.9.38: every version-button
                // state, so label fit can be eyeballed).
                Some("available") => UpdateState::Available(Release {
                    version: "2.9.41".into(), tag: "v2.9.41".into(),
                    html_url: String::new(), exe: None, zip: None,
                }),
                Some("checking") => UpdateState::Checking,
                Some("uptodate") => UpdateState::UpToDate,
                Some("downloading") => UpdateState::Downloading(Release {
                    version: "2.9.41".into(), tag: "v2.9.41".into(),
                    html_url: String::new(), exe: None, zip: None,
                }, 100, 100),
                Some("restart") => UpdateState::ReadyToRestart(
                    "2.9.41".into(), std::path::PathBuf::new()),
                Some("zip") => UpdateState::ZipDownloaded(
                    std::path::PathBuf::new()),
                Some("failed") => UpdateState::Failed(
                    "preview failure".into()),
                _ => UpdateState::Idle,
            },
            header_menu: match env_override("MENU").as_deref() {
                Some("market") => Some(1),
                Some("tf") => Some(2),
                Some("points") => Some(3),
                Some("grid") => Some(4),
                Some("sort") => Some(25),
                Some("ripple-sort") => Some(26),
                _ => None,
            },
            header_menu_anchor: None,
            header_bottom_y: 0.0,
            picker_hover_armed: false,
            ripple_rows: Vec::new(),
            // Default sort = volatility: the page exists to
            // find volatile opportunities (2.10.51).
            ripple_sort: RippleSort::Volatility,
            ripple_page: 0,
            ripple_cursor: 0,
            ripple_cols: 6,
            ripple_raffle: None,
            ripple_loading: false,
            ripple_loaded_key: String::new(),
            ripple_refresh_at: None,
            ripple_rx: None,
            ripple_alarm_gate: RippleAlarmGate::new(),
            ripple_alarms: Vec::new(),
            ripple_last_alarm: None,
            ripple_alarm_check_at: None,
            ripple_alarm_unseen: 0,
            ripple_detail_coin: None,
            ripple_expanded_card: None,
            ripple_block_candidate: None,
            ripple_card_open: None,
            ripple_orb_phase: 0.0,
            ripple_orb_last: None,
            wall_light_gate: WallLightGate::new(),
            wall_light_ripples: Vec::new(),
        };
        // Offline preview seed (2.9.45, env-gated): with no
        // network the ticker/list/dock pools never arrive, so
        // previews would show empty strips. Seed them from
        // the cached DB markets (real data, stale-labelled)
        // only when HLTERMINAL_SHOT_OFFLINE=1.
        // Preview hook: pin the List sort for shots (e.g.
        // HLTERMINAL_SORT=change proves the printed 24h rank
        // does not follow display order, 2.10.39). Direct
        // assignment only -- never saved to the DB.
        match env_override("SORT").as_deref() {
            Some("change") => app.settings.sort_mode = SortMode::ChangeDesc,
            Some("name") => app.settings.sort_mode = SortMode::Name,
            Some("volume-asc") => app.settings.sort_mode = SortMode::VolumeAsc,
            Some("price") => app.settings.sort_mode = SortMode::Price,
            _ => {}
        }

        // Grid Ripple preview seed (2.10.51, env-gated
        // SYNTHETIC universe for offline shots):
        // HLTERMINAL_RIPPLE_SEED=1 with an empty cache
        // builds 130 clearly-labelled synthetic markets
        // (90 Crypto + 40 xyz) so the top-100 pool, scope
        // filter and paging can be photographed. Never
        // persisted, never live data.
        if env_override("RIPPLE_SEED").as_deref() == Some("1")
            && app.markets.is_empty()
        {
            let mut synth: Vec<Market> = Vec::new();
            for i in 0..130usize {
                let xyz = i >= 90;
                let price = 0.5 + ((i * 37) % 400) as f64 * 0.731;
                let ch24 = (((i as f64 * 0.618_034).fract()) - 0.46) * 14.0;
                synth.push(Market {
                    coin: if xyz {
                        format!("xyz:SYN{}", i - 89)
                    } else {
                        format!("SYN{}", i + 1)
                    },
                    price,
                    prev_day_px: price / (1.0 + ch24 / 100.0),
                    day_volume: 2.4e9 * 0.965f64.powi(i as i32),
                    funding: 0.0001,
                    open_interest: 1.0e6,
                    day_high: price * 1.05,
                    day_low: price * 0.95,
                });
            }
            // Synthetic candles so header window % paints.
            let now = now_ms();
            for m in &synth {
                let cs: Vec<Candle> = (0..90i64)
                    .map(|j| {
                        let p = m.price * (1.0 + ((j as f64) * 0.11).sin() * 0.01);
                        Candle {
                            ts: now - (90 - j) * 900_000,
                            open: p,
                            high: p * 1.002,
                            low: p * 0.998,
                            close: p,
                            volume: 1000.0,
                        }
                    })
                    .collect();
                app.candles.insert(m.coin.clone(), cs);
            }
            app.markets = synth;
        }

        if env_override("SHOT_OFFLINE").as_deref() == Some("1")
            && !app.markets.is_empty()
        {
            let items: Vec<TickerItem> = app.markets.iter().enumerate()
                .map(|(i, m)| TickerItem {
                    market: m.clone(),
                    source: if m.is_xyz() { Scope::Xyz } else { Scope::Crypto },
                    rank: i + 1,
                }).collect();
            app.ticker = items.clone();
            app.all_markets = items.clone();
            // Funding/OI card preview seed (2.10.50,
            // env-gated SYNTHETIC OI history for shots):
            // HLTERMINAL_FUNDING_CARD=1 opens the card and
            // seeds a 42m session OI baseline so the
            // change + true-window label are visible
            // offline. Never persisted, never live data.
            if env_override("FUNDING_CARD").as_deref() == Some("1") {
                let now = now_ms();
                for item in &items {
                    let notional = oi_notional(
                        item.market.open_interest, item.market.price);
                    if notional > 0.0 {
                        let ring = app.oi_samples
                            .entry(item.market.coin.clone()).or_default();
                        push_oi_sample(ring, now - 42 * 60_000, notional * 0.968);
                        push_oi_sample(ring, now, notional);
                    }
                }
            }
            for list in app.top48_lists.iter_mut() {
                *list = items.clone();
            }
            // Rank-move / Wall-bubble preview seed (2.10.38,
            // extended 2.10.40, env-gated, SYNTHETIC --
            // labelled as such in the skill / report, never
            // live data): HLTERMINAL_RANK_MOVE=1 or
            // HLTERMINAL_WALL_BADGES=1 pins ticker_signals
            // deltas covering emphasised up/down, muted
            // small moves, flat "--" and no-baseline "—",
            // and extends the universe with synthetic
            // SYN25..SYN60 rows (descending volume so rank
            // order holds) so the Top-48 boundary and Wall
            // page 2 (#25-48) are visible: #49/#50 carry
            // deltas that stay blank in the List 1m column
            // but show in the full-market Wall bubble
            // (2.10.43). WALL_BADGES also extends the Wall
            // pool itself and pins 15-minute triggers on
            // the first two cells.
            let wall_badges_seed =
                env_override("WALL_BADGES").as_deref() == Some("1");
            if env_override("RANK_MOVE").as_deref() == Some("1") || wall_badges_seed {
                let items: Vec<TickerItem> = items.into_iter().take(24).collect();
                let pattern: [Option<i32>; 8] = [
                    Some(5), Some(2), Some(0), Some(-1),
                    Some(-7), None, Some(3), Some(-3),
                ];
                let mut all = items.clone();
                let base_vol = items.last().map(|t| t.market.day_volume).unwrap_or(1.0);
                for rank in (items.len() + 1)..=60 {
                    let mut m = items[(rank - 1) % items.len()].market.clone();
                    m.coin = format!("SYN{}", rank);
                    m.day_volume = base_vol * 0.98f64.powi((rank - items.len()) as i32);
                    all.push(TickerItem {
                        market: m,
                        source: Scope::Crypto,
                        rank,
                    });
                }
                for (i, item) in all.iter().enumerate() {
                    let delta = if item.rank == 49 {
                        Some(-5) // dropped out: must stay blank
                    } else if item.rank == 50 {
                        Some(4) // outside Top 48: must stay blank
                    } else {
                        pattern[i % pattern.len()]
                    };
                    if let Some(d) = delta {
                        app.ticker_signals
                            .insert(item.market.coin.clone(), (d, 0.0));
                        // Wall bubble deltas (2.10.43): full
                        // market, so #49/#50 show theirs on
                        // the Wall even though the List 1m
                        // column stays blank below Top 48.
                        app.rank_deltas
                            .insert(item.market.coin.clone(), d);
                    }
                }
                if wall_badges_seed {
                    // Wall pool = the synthetic 60 so paging
                    // to #25-48 / #49-60 works offline;
                    // candles copied across so SYN cells
                    // draw charts; triggers pinned on the
                    // first two coins (bubble up, no hover).
                    for item in &all {
                        if !app.candles.contains_key(&item.market.coin) {
                            let src = &items[(item.rank - 1) % items.len()].market.coin;
                            if let Some(cs) = app.candles.get(src).cloned() {
                                app.candles.insert(item.market.coin.clone(), cs);
                            }
                        }
                    }
                    app.markets = all.iter().map(|t| t.market.clone()).collect();
                    for item in all.iter().take(2) {
                        app.rank_triggers
                            .insert(item.market.coin.clone(), now_ms());
                    }
                }
                app.all_markets = all;
            }
        }
        // in parallel with the first meta fetch, instead
        // of waiting for meta to land before queueing
        // (the old order serialised meta RTT + candle
        // queue behind each other). DB cache already
        // paints; warm current-bar series skip REST via
        // the WS/heal rule, stale ones fetch at once.
        // Ranking churn may waste a fetch or two on a
        // coin about to drop off the page -- bounded,
        // and the heal rule keeps warm coins at zero.
        if !app.markets.is_empty() {
            app.queue_wall_candles();
        }
        startup_log(&format!(
            "App::new done: view={:?} queued={} history_queued={}",
            match app.view {
                View::Wall => "wall",
                View::Ripple => "ripple",
                View::Focus => "single",
                View::List => "list",
                View::Settings => "settings",
            },
            app.candle_queue.len(),
            app.history_queue.len()
        ));
        app
    }

}

/// Stop WS threads when the App goes away (2.10.49):
/// on the wgpu->glow retry path the first App is
/// dropped while its prefetch trunk thread would
/// otherwise keep a connection (and reconnect loop)
/// alive for the whole process, competing with the
/// retry's trunk. Generation bumps end every WS loop
/// at its next tick. Normal exit is unaffected
/// (process ends right after).
impl Drop for App {
    fn drop(&mut self) {
        use std::sync::atomic::Ordering::Relaxed;
        self.ws_trunk_gen.fetch_add(1, Relaxed);
        self.ws_gen.fetch_add(1, Relaxed);
    }
}

