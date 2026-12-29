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
        // Prune off the startup path (2.10.49 restart
        // hardening): own connection on a thread, delayed
        // 15s so it never competes with first paint /
        // first-page writes, gated to once per ~20h via
        // the last_prune_ms setting (most restarts prune
        // nothing at all), chunked deletes with the write
        // lock released between chunks, and open retried
        // instead of silently dying under a lock. First
        // paint never waits on it; failure only means the
        // next launch tries again.
        {
            let (path, days) = (db.path.clone(), settings.retention_days);
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(15));
                let mut bg = None;
                for attempt in 0..15 {
                    match Db::open(path.clone()) {
                        Ok(opened) => {
                            bg = Some(opened);
                            break;
                        }
                        Err(e) => {
                            if attempt == 14 {
                                startup_log(&format!("prune db open FAILED after retries: {e}"));
                            }
                            std::thread::sleep(Duration::from_secs(2));
                        }
                    }
                }
                let Some(bg) = bg else { return };
                bg.set_busy_timeout_ms(10_000);
                let last_prune = bg
                    .get_setting("last_prune_ms")
                    .and_then(|v| v.parse::<i64>().ok())
                    .unwrap_or(0);
                if now_ms() - last_prune < 20 * 3_600_000 {
                    startup_log("prune skipped (ran within 20h)");
                    return;
                }
                let started = Instant::now();
                let deleted = bg.prune(days, now_ms());
                bg.set_setting("last_prune_ms", &now_ms().to_string());
                startup_log(&format!(
                    "prune done: {deleted} rows in {}ms",
                    started.elapsed().as_millis()
                ));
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
                    match write {
                        DbWrite::Candles(coin, tf, cs) => {
                            if !cs.is_empty() {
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
        // Data-page sources + opacity (2.10.28), DB-backed;
        // default HYPE only, 85%. Env OF_SOURCES=bn,okx,lit,
        // hype overrides for preview screenshots only.
        let mut of_mask = [false, false, false, true];
        if let Some(v) = db.get_setting("of_sources") {
            let parts: Vec<&str> = v.split(',').collect();
            if parts.len() == 4 {
                for (i, part) in parts.iter().enumerate() {
                    of_mask[i] = *part == "1";
                }
                if of_mask.iter().all(|on| !*on) {
                    of_mask = [false, false, false, true];
                }
            }
        }
        if let Some(v) = env_override("OF_SOURCES") {
            let mut m = [false; 4];
            for part in v.split(',') {
                match part.trim().to_ascii_lowercase().as_str() {
                    "bn" => m[0] = true,
                    "okx" => m[1] = true,
                    "lit" => m[2] = true,
                    "hype" | "hl" => m[3] = true,
                    _ => {}
                }
            }
            if m.iter().any(|on| *on) {
                of_mask = m;
            }
        }
        // Data-page card strip (2.10.32): only the cell
        // order persists (data_card_order); all six
        // cards are always in the bottom strip and the
        // trio keeps full height. The 2.10.31 keys
        // data_cards / data_card_density are not read
        // any more -- stale mask/density values can
        // neither hide a cell nor break the strip. Bad
        // order values fall back to the default order.
        // Env DATA_CARD_ORDER overrides for screenshots;
        // DATA_HOVER=liq|cvd|oi|trades|screener|funding
        // pins that card's float open for preview shots.
        let mut data_cards = hyperliquid_terminal::model::DataCardLayout::from_db(
            db.get_setting("data_card_order").as_deref(),
        );
        if let Some(v) = env_override("DATA_CARD_ORDER") {
            data_cards.order =
                hyperliquid_terminal::model::DataCardLayout::parse_order(Some(&v));
        }
        let data_hover_pin = env_override("DATA_HOVER")
            .and_then(|v| hyperliquid_terminal::model::DataCard::from_key(&v));
        let of_alpha_pct = env_override("OF_ALPHA")
            .and_then(|v| v.parse::<i64>().ok())
            .or_else(|| db.get_setting("of_alpha_pct").and_then(|v| v.parse::<i64>().ok()))
            .map(hyperliquid_terminal::model::clamp_of_alpha_pct)
            .unwrap_or(85);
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
        // Smart Money tracked addresses (2.10.42): DB-persisted,
        // empty by default -- no shipped/invented addresses.
        let smart_addresses = db
            .get_setting("smart_addresses")
            .map(|j| hyperliquid_terminal::model::smart_addresses_from_json(&j))
            .unwrap_or_default();
        let smart_selected = smart_addresses.first().map(|a| a.address.clone());
        let start_maximized = settings.start_maximized;
        let mut app = App {
            db,
            settings,
            view: match env_override("VIEW").as_deref() {
                Some("settings") => View::Settings,
                Some("focus") | Some("single") => View::Focus,
                Some("data") => View::Data,
                Some("smart") => View::Smart,
                Some("top48") | Some("list") | Some("watchlist") => View::List,
                Some(_) => View::Wall,
                None => match layout_view.as_deref() {
                    Some("list") => View::List,
                    Some("single") => View::Focus,
                    Some("data") => View::Data,
                    Some("smart") => View::Smart,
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
            of_coin: String::new(),
            of_sources: [
                OfSourceState::new(of_mask[0]),
                OfSourceState::new(of_mask[1]),
                OfSourceState::new(of_mask[2]),
                OfSourceState::new(of_mask[3]),
            ],
            of_heat: std::collections::VecDeque::new(),
            of_alpha_pct,
            of_notice: String::new(),
            of_ext_gen: [
                std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
                std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
                std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
            ],
            of_ext_sub: [None, None, None],
            data_cards,
            data_hover: hyperliquid_terminal::model::CardHover::default(),
            data_hover_pin,
            oi_coin: String::new(),
            oi_hist: std::collections::VecDeque::new(),
            oi_last_sample: None,
            liq_prints: std::collections::VecDeque::new(),
            liq_status: 3,
            liq_note: String::new(),
            liq_last_at: None,
            liq_gen: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
            liq_sub: None,
            smart_addresses,
            smart_input: String::new(),
            smart_label_input: String::new(),
            smart_selected,
            smart_accounts: HashMap::new(),
            smart_fills: HashMap::new(),
            smart_seen: HashMap::new(),
            smart_baseline: HashSet::new(),
            smart_unread: 0,
            smart_toasts: Vec::new(),
            smart_events: std::collections::VecDeque::new(),
            smart_poll_next: None,
            smart_poll_idx: 0,
            smart_in_flight: None,
            smart_last_poll: HashMap::new(),
            smart_error: String::new(),
            smart_delete_hold: None,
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
            check_orb: {
                // Preview hook (2.10.30): HLTERMINAL_CHECK_PROGRESS
                // 0..1 seeds the slow-to-fast ramp so early/late
                // checking frames can be screenshot-verified.
                let mut orb = OrbMotion::new(4.0);
                if let Some(p) = env_override("CHECK_PROGRESS")
                    .and_then(|v| v.parse::<f32>().ok())
                {
                    let target = p.clamp(0.0, 1.0) * 4.0;
                    while orb.elapsed < target {
                        orb.advance((target - orb.elapsed).min(0.1));
                    }
                }
                orb
            },
            pending_update: None,
            dock_landed: false,
            dock_pin_tries: 0,
            pending_maximize: if start_maximized { Some(Instant::now()) } else { None },
            sidebar_toggle_rect: None,
            version_rect: None,
            version_hold_at: None,
            version_hold_fired: false,
            hold_toggle_at: None,
            hold_toggle_source: 0,
            hold_toggle_fired: false,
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
                _ => None,
            },
            header_menu_anchor: None,
            header_bottom_y: 0.0,
            picker_hover_armed: false,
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

        // Smart Money preview seed (2.10.42, env-gated SYNTHETIC):
        // HLTERMINAL_SMART_DEMO=1 shows a populated page for
        // screenshots. Clearly labelled DEMO, never persisted,
        // address is the zero-ish placeholder, fills invented
        // for layout only -- never presented as live data.
        if env_override("SMART_DEMO").as_deref() == Some("1") {
            use hyperliquid_terminal::model::{SmartAccount, SmartAddress, SmartFill, SmartPosition};
            let addr = "0x0000000000000000000000000000000000000001".to_string();
            app.smart_addresses = vec![
                SmartAddress { address: addr.clone(), label: "DEMO whale".into() },
                SmartAddress {
                    address: "0x0000000000000000000000000000000000000002".into(),
                    label: "DEMO second".into(),
                },
            ];
            app.smart_selected = Some(addr.clone());
            app.smart_accounts.insert(addr.clone(), SmartAccount {
                account_value: 1_234_567.0,
                withdrawable: 456_789.0,
                positions: vec![
                    SmartPosition { coin: "BTC".into(), szi: 2.5, entry_px: 97_500.0,
                        position_value: 246_250.0, unrealized_pnl: 6_250.0,
                        liquidation_px: Some(78_000.0), leverage: 5.0 },
                    SmartPosition { coin: "ETH".into(), szi: -40.0, entry_px: 3_420.0,
                        position_value: 134_800.0, unrealized_pnl: -2_000.0,
                        liquidation_px: Some(4_100.0), leverage: 3.0 },
                ],
            });
            let now = now_ms();
            app.smart_fills.insert(addr.clone(), vec![
                SmartFill { coin: "BTC".into(), px: 98_500.0, sz: 1.2, side: "B".into(),
                    time_ms: now - 120_000, start_position: 1.3, dir: "Open Long".into(),
                    closed_pnl: 0.0, hash: "0xdemo1".into(), oid: 1, tid: 1,
                    crossed: true, fee: 42.0 },
                SmartFill { coin: "ETH".into(), px: 3_370.0, sz: 40.0, side: "A".into(),
                    time_ms: now - 900_000, start_position: 0.0, dir: "Open Short".into(),
                    closed_pnl: 0.0, hash: "0xdemo2".into(), oid: 2, tid: 2,
                    crossed: true, fee: 48.0 },
                SmartFill { coin: "SOL".into(), px: 212.5, sz: 300.0, side: "A".into(),
                    time_ms: now - 3_600_000, start_position: 300.0, dir: "Close Long".into(),
                    closed_pnl: 8_400.0, hash: "0xdemo3".into(), oid: 3, tid: 3,
                    crossed: false, fee: 22.0 },
            ]);
            app.smart_baseline.insert(addr.clone());
            // Preview only: keep synthetic data from being
            // overwritten by a live poll of the placeholder.
            app.smart_poll_next = Some(Instant::now() + Duration::from_secs(3600));
            app.smart_last_poll.insert(addr, Instant::now());
            app.smart_events.push_front((now - 120_000,
                "【大額】聰明錢 DEMO whale：Open Long BTC 1.2 @ 98500（約 $118200）".into()));
            app.smart_toasts.push((
                "【大額】聰明錢 DEMO whale：Open Long BTC 1.2 @ 98500（約 $118200）".into(),
                Instant::now(),
            ));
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
        // Orderflow preview seed (2.10.27, env-gated;
        // multi-source 2.10.28 via HLTERMINAL_OF_SOURCES):
        // HLTERMINAL_OF_SEED=1 synthesises per-source
        // book/trades/heat around the focus price so
        // offline screenshots can verify the Data panels
        // and source chips. Preview data only; the live
        // path never fabricates prints or statuses.
        if env_override("OF_SEED").as_deref() == Some("1") && !app.markets.is_empty() {
            let m = app.markets[app.focus_idx.min(app.markets.len() - 1)].clone();
            let mid = if m.price > 0.0 { m.price } else { 49_371.0 };
            app.of_coin = m.coin.clone();
            let tick = orderflow::heat_bucket(mid) / 5.0;
            let mut bids = Vec::new();
            let mut asks = Vec::new();
            let mut rng: u64 = 0x2_10_27;
            let mut rnd = move || {
                rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
                ((rng >> 33) % 1000) as f64 / 1000.0
            };
            for i in 0..20 {
                bids.push(hyperliquid_terminal::model::BookLevel {
                    px: mid - tick * (i as f64 + 1.0),
                    sz: 0.2 + rnd() * 2.4,
                    n: 1 + (rnd() * 9.0) as u32,
                });
                asks.push(hyperliquid_terminal::model::BookLevel {
                    px: mid + tick * (i as f64 + 1.0),
                    sz: 0.2 + rnd() * 2.4,
                    n: 1 + (rnd() * 9.0) as u32,
                });
            }
            let now = now_ms();
            // Per enabled source: own book (OKX 5 levels,
            // others 20, slight price offset per venue),
            // live status for the chip preview.
            let enabled: Vec<usize> = (0..4).filter(|i| app.of_sources[*i].enabled).collect();
            for (k, i) in enabled.iter().enumerate() {
                let off = (k as f64 - 1.0) * tick * 0.6;
                let take = if *i == 1 { 5 } else { 20 };
                let b: Vec<_> = bids.iter().take(take)
                    .map(|l| hyperliquid_terminal::model::BookLevel { px: l.px + off, ..*l }).collect();
                let a: Vec<_> = asks.iter().take(take)
                    .map(|l| hyperliquid_terminal::model::BookLevel { px: l.px + off, ..*l }).collect();
                app.of_sources[*i].book = Some((b, a, now));
                app.of_sources[*i].status = 1;
                app.of_sources[*i].last_at = Some(Instant::now() + Duration::from_secs(3600));
            }
            let bucket = orderflow::heat_bucket(mid);
            for k in 0..300i64 {
                let drift = ((k as f64 / 300.0) - 0.5) * bucket * 2.0;
                let b: Vec<_> = bids.iter().map(|l| hyperliquid_terminal::model::BookLevel { px: l.px + drift, ..*l }).collect();
                let a: Vec<_> = asks.iter().map(|l| hyperliquid_terminal::model::BookLevel { px: l.px + drift, ..*l }).collect();
                app.of_heat.push_back(orderflow::make_heat_col(now - (300 - k) * 100, &b, &a, bucket));
            }
            // Trades across the last 14 TF candles,
            // round-robin across enabled sources.
            let tf_ms = tf_millis(&app.tf);
            let base = now - now.rem_euclid(tf_ms);
            let mut seq = 0usize;
            for c in 0..14i64 {
                for j in 0..90 {
                    let px = mid + (rnd() - 0.5) * bucket * 36.0 + (c as f64 - 7.0) * bucket * 6.0;
                    let src = enabled[seq % enabled.len().max(1)];
                    seq += 1;
                    app.of_sources[src].trades.push_back(hyperliquid_terminal::model::TradePrint {
                        ts: base - (13 - c) * tf_ms + (j as i64 * tf_ms / 90),
                        px,
                        sz: 0.05 + rnd() * rnd() * 6.0,
                        buy: rnd() > 0.48,
                        src: src as u8,
                    });
                    app.of_sources[src].trade_count += 1;
                }
            }
            // Preview-only big cluster (2.10.29): two
            // adjacent candles with an outsized print in
            // the same bucket (~11M notional at BTC scale)
            // so the purple big-block + label can be
            // verified offline. Synthetic seed only; the
            // live path never fabricates prints.
            {
                let src = enabled[0];
                let big_sz = 11_000_000.0 / mid.max(1.0);
                for c in [10i64, 11] {
                    app.of_sources[src].trades.push_back(hyperliquid_terminal::model::TradePrint {
                        ts: base - (13 - c) * tf_ms + tf_ms / 2,
                        px: mid + bucket * 2.0,
                        sz: big_sz,
                        buy: true,
                        src: src as u8,
                    });
                    app.of_sources[src].trade_count += 1;
                }
                // One outsized recent print for the
                // heatmap purple-edge bubble.
                app.of_sources[src].trades.push_back(hyperliquid_terminal::model::TradePrint {
                    ts: now - 8_000,
                    px: mid + bucket * 0.5,
                    sz: big_sz * 0.6,
                    buy: true,
                    src: src as u8,
                });
                app.of_sources[src].trade_count += 1;
            }
            // Recent prints inside the heatmap window so
            // source-edge bubbles show in the preview.
            for j in 0..56i64 {
                let src = enabled[(j as usize) % enabled.len().max(1)];
                app.of_sources[src].trades.push_back(hyperliquid_terminal::model::TradePrint {
                    ts: now - 29_000 + j * 500,
                    px: mid + (rnd() - 0.5) * bucket * 8.0,
                    sz: 0.05 + rnd() * rnd() * 2.0,
                    buy: rnd() > 0.48,
                    src: src as u8,
                });
                app.of_sources[src].trade_count += 1;
            }
            // Seed focus candles if DB cache is empty so the
            // footprint columns exist in the preview.
            if app.focus_candles.get(&m.coin).map(|c| c.is_empty()).unwrap_or(true) {
                let mut cs = Vec::new();
                let mut px = mid - bucket * 5.0;
                for c in 0..120i64 {
                    let open = px;
                    let close = open + (rnd() - 0.46) * bucket * 3.0;
                    cs.push(Candle {
                        ts: base - (119 - c) * tf_ms,
                        open,
                        high: open.max(close) + rnd() * bucket,
                        low: open.min(close) - rnd() * bucket,
                        close,
                        volume: 40.0 + rnd() * 160.0,
                    });
                    px = close;
                }
                app.focus_candles.insert(m.coin.clone(), cs);
            }
            // Card preview seed (2.10.31): synthetic
            // liquidation prints + OI session samples so
            // the six-card screenshot shows every card
            // populated. Cards label this 合成預覽 /
            // synthetic preview while OF_SEED is on; the
            // live path only ever shows real forceOrder
            // prints and real HL meta samples.
            app.liq_status = 1;
            app.liq_last_at = Some(Instant::now());
            for j in 0..9i64 {
                app.liq_prints.push_back(hyperliquid_terminal::model::LiqPrint {
                    ts: now - 240_000 + j * 27_000,
                    px: mid + (rnd() - 0.5) * bucket * 10.0,
                    sz: 0.4 + rnd() * rnd() * 14.0,
                    long_liquidated: rnd() > 0.42,
                });
            }
            {
                let base_oi = if m.open_interest > 0.0 { m.open_interest } else { 12_000.0 };
                app.oi_coin = m.coin.clone();
                for j in 0..60i64 {
                    let drift = 1.0 + (j as f64 / 60.0) * 0.018 + (rnd() - 0.5) * 0.004;
                    let oi = base_oi * drift;
                    app.oi_hist.push_back((now - (59 - j) * 5_000, oi * mid, oi));
                }
                app.oi_last_sample = Some(Instant::now());
            }
        }
        // First page absolute priority (2.10.48): queue
        // the cached first page's candle seed/heal NOW,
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
                View::Focus => "single",
                View::List => "list",
                View::Data => "data",
                View::Smart => "smart",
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
        self.liq_gen.fetch_add(1, Relaxed);
        for g in &self.of_ext_gen {
            g.fetch_add(1, Relaxed);
        }
    }
}

