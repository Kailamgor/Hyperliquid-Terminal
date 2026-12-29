//! User actions: picker/list state, scope, update check, keys, export.
//! Split from main.rs in 2.10.0; behaviour unchanged.

use crate::*;

impl App {
    pub(crate) fn picker_visible_items(&self) -> (Vec<TickerItem>, usize) {
        let Some(scope) = self.picker_open else {
            return (Vec::new(), 0);
        };
        if self.picker_watch {
            self.list_rows(None, &self.picker_query)
        } else {
            self.list_rows(Some(scope), &self.picker_query)
        }
    }

    /// Shared row builder for picker + List mode. `scope` None =
    /// watchlist tab (manual order unless a sort is chosen).
    pub(crate) fn list_rows(&self, scope: Option<Scope>, query: &str) -> (Vec<TickerItem>, usize) {
        if !query.trim().is_empty() {
            let (mut hits, total) = search_markets(&self.all_markets, query, usize::MAX);
            if self.settings.sort_mode != SortMode::Volume
                && self.settings.sort_mode != SortMode::Custom
            {
                sort_items(&mut hits, self.settings.sort_mode);
            }
            return (hits, total);
        }
        match scope {
            Some(scope) => {
                // Full market (2.9.3): HL = Crypto+xyz combined
                // (~393), Crypto/xyz = whole dex, not Top 48.
                // all_markets already carries combined rank.
                let mut items: Vec<TickerItem> = match scope {
                    Scope::Hl => self.all_markets.clone(),
                    Scope::Crypto | Scope::Xyz => self.all_markets.iter()
                        .filter(|i| i.source == scope).cloned().collect(),
                };
                if items.is_empty() {
                    items = self.top48_lists[scope.index()].clone();
                }
                let mode = if self.settings.sort_mode == SortMode::Custom {
                    SortMode::Volume
                } else {
                    self.settings.sort_mode
                };
                sort_items(&mut items, mode);
                let n = items.len();
                (items, n)
            }
            None => {
                // Watchlist: stored manual order, live data joined
                // from the full universe; coins not loaded yet show
                // as placeholders so the list never loses entries.
                let mut items: Vec<TickerItem> = self
                    .settings
                    .watchlist
                    .iter()
                    .map(|coin| {
                        self.all_markets
                            .iter()
                            .find(|t| &t.market.coin == coin)
                            .cloned()
                            .unwrap_or_else(|| TickerItem {
                                market: Market {
                                    coin: coin.clone(),
                                    price: 0.0,
                                    prev_day_px: 0.0,
                                    day_volume: 0.0,
                                    funding: 0.0,
                                    open_interest: 0.0,
                                    day_high: 0.0,
                                    day_low: 0.0,
                                },
                                source: if coin.starts_with("xyz:") {
                                    Scope::Xyz
                                } else {
                                    Scope::Crypto
                                },
                                rank: 0,
                            })
                    })
                    .collect();
                if self.settings.sort_mode != SortMode::Custom {
                    sort_items(&mut items, self.settings.sort_mode);
                }
                let n = items.len();
                (items, n)
            }
        }
    }

    pub(crate) fn picker_filtered_coins(&self) -> Vec<String> {
        self.picker_visible_items()
            .0
            .iter()
            .map(|t| t.market.coin.clone())
            .collect()
    }

    /// Star toggle (picker / List rows / wall right-click / Single
    /// header): persists to DB immediately.
    pub(crate) fn toggle_watch(&mut self, coin: &str) {
        toggle_watchlist(&mut self.settings.watchlist, coin);
        self.settings.save(&self.db);
    }

    pub(crate) fn set_sort_mode(&mut self, mode: SortMode) {
        if self.settings.sort_mode != mode {
            self.settings.sort_mode = mode;
            self.settings.save(&self.db);
            self.picker_sel = 0;
        }
    }

    /// Shared handling for list/picker row actions. `pick_scope`
    /// is the wall scope a Pick should follow.
    pub(crate) fn handle_row_action(&mut self, action: Option<RowAction>, pick_scope: Scope) {
        match action {
            Some(RowAction::Pick(coin, _)) => self.pick_coin(pick_scope, coin),
            Some(RowAction::ToggleWatch(coin)) => self.toggle_watch(&coin),
            Some(RowAction::MoveWatch(coin, dir)) => {
                move_watchlist(&mut self.settings.watchlist, &coin, dir);
                self.settings.save(&self.db);
            }
            Some(RowAction::Sort(mode)) => self.set_sort_mode(mode),
            Some(RowAction::OpenHl(coin)) => open_hl_page(&coin),
            Some(RowAction::Select(coin, _, idx)) => {
                // Single click (2.10.31): select only.
                // List selection follows the row; in the
                // picker the highlight follows and the
                // picker stays open for Enter / double
                // click. Header refreshes to the coin.
                if self.picker_open.is_some() {
                    self.picker_sel = idx;
                } else {
                    self.list_sel = idx;
                }
                self.select_focus_coin(&coin);
            }
            Some(RowAction::OpenData(coin, _)) => {
                self.open_coin_data(pick_scope, coin);
            }
            None => {}
        }
    }

    /// Open/switch/close the coin picker for a market, resetting
    /// search + highlight. Same market again toggles it closed.
    pub(crate) fn toggle_picker(&mut self, scope: Scope) {
        let was_watch = self.picker_watch;
        self.picker_watch = false;
        self.picker_open = if self.picker_open == Some(scope) && !was_watch {
            None
        } else {
            Some(scope)
        };
        if self.picker_open.is_some() {
            self.panel_opened_at = Instant::now();
            // Panels are mutually exclusive (2.10.30):
            // opening the picker closes the header menu,
            // and hover-release starts unarmed.
            self.header_menu = None;
            self.picker_hover_armed = false;
        }
        self.picker_query.clear();
        self.picker_sel = 0;
        self.picker_scroll_to_sel = true;
        self.top48_wanted = true;
        if self.picker_open.is_some() && self.top48_lists[scope.index()].is_empty() {
            self.last_meta_at = None;
            self.request_meta();
        }
    }

    /// Key 4 / header button: watchlist picker, same list UI
    /// as 1/2/3 (arrows + Enter + Esc + search).
    pub(crate) fn toggle_watch_picker(&mut self) {
        if self.picker_open.is_some() && self.picker_watch {
            self.picker_open = None;
            self.picker_watch = false;
        } else {
            self.picker_open = Some(Scope::Hl);
            self.picker_watch = true;
            self.header_menu = None;
            self.picker_hover_armed = false;
            self.panel_opened_at = Instant::now();
            self.top48_wanted = true;
        }
        self.picker_query.clear();
        self.picker_sel = 0;
        self.picker_scroll_to_sel = true;
    }

    /// Pick a coin from a market's Top-48 list (picker dropdown,
    /// Top-48 page): the wall scope follows the picked market, then
    pub(crate) fn pick_coin(&mut self, scope: Scope, coin: String) {
        self.picker_open = None;
        self.picker_query.clear();
        // Cross-market search pick: if the coin lives on the other
        // dex and the picker market doesn't contain it, the wall
        // scope follows the coin's own market; HL contains both.
        let scope = if scope == Scope::Hl {
            scope
        } else if let Some(item) = self.all_markets.iter().find(|t| t.market.coin == coin) {
            if item.source == scope { scope } else { item.source }
        } else {
            scope
        };
        self.top48_scope = scope;
        self.list_watch_tab = false;
        if self.scope != scope {
            self.scope = scope;
            self.pinned_focus_coin = Some(coin.clone());
            self.on_scope_or_tf_changed();
        }
        self.open_coin_candle(coin);
    }

    /// Combined (Crypto+xyz) 24h-volume rank of a coin,
    /// the one trunk Wall cells / List rows / header all
    /// print (2.10.40). None until the universe loads.
    pub(crate) fn combined_rank(&self, coin: &str) -> Option<usize> {
        self.all_markets
            .iter()
            .find(|t| t.market.coin == coin)
            .map(|t| t.rank)
            .filter(|r| *r > 0)
    }

    /// Combined-universe 24h volume total: the share
    /// denominator for the Wall vol row (2.10.40). 0
    /// while the universe is unloaded (share dashes).
    pub(crate) fn vol_total(&self) -> f64 {
        self.all_markets.iter().map(|t| t.market.day_volume).sum()
    }

    /// Pool indices on the visible Wall page (24 cells,
    /// clamped -- a scope shrink never lands on air).
    pub(crate) fn wall_visible_range(&self) -> std::ops::Range<usize> {
        wall_page_range(self.grid_page, self.markets.len())
    }

    /// Go to a Wall page (2.10.40 paging): clamp, queue
    /// that page's candles; the WS trunk subscription
    /// follows the visible page on the next frame
    /// (ensure_ws_trunk). Browsing only -- focus, cursor
    /// and header coin do not move with the page.
    pub(crate) fn wall_set_page(&mut self, page: usize) {
        let page = wall_page_clamp(page, self.markets.len());
        if page != self.grid_page {
            self.grid_page = page;
            self.page_started = Instant::now();
            self.queue_wall_candles();
        }
    }

    /// Select a coin as focus without switching page
    /// (2.10.31 single click; also card row jumps). The
    /// Wall pool is the whole scope ranking since
    /// 2.10.40, so most coins are found in place and the
    /// page follows; a coin outside the pool (watchlist
    /// scope mismatch) is pinned after it so meta
    /// refreshes keep the focus.
    pub(crate) fn select_focus_coin(&mut self, coin: &str) {
        if let Some(i) = self.markets.iter().position(|m| m.coin == coin) {
            self.pinned_focus_coin = None;
            self.focus_idx = i;
            self.wall_cursor = i;
            self.grid_page = i / WALL_COUNT;
        } else {
            self.pinned_focus_coin = Some(coin.to_string());
            self.apply_pinned_focus();
            if !self.candles.contains_key(coin) {
                let pts = self.settings.points;
                self.queue_candles(coin, pts, false);
            }
        }
        self.chart_view.offset = 0;
        self.last_switch = Instant::now();
    }

    /// Context menu item 3 (2.10.31): open the Data
    /// page focused on this coin. Scope follows the
    /// picked market like pick_coin; coin/TF state is
    /// the shared Single trunk either way.
    pub(crate) fn open_coin_data(&mut self, scope: Scope, coin: String) {
        self.picker_open = None;
        self.picker_query.clear();
        let scope = if scope == Scope::Hl {
            scope
        } else if let Some(item) = self.all_markets.iter().find(|t| t.market.coin == coin) {
            if item.source == scope { scope } else { item.source }
        } else {
            scope
        };
        self.top48_scope = scope;
        self.list_watch_tab = false;
        if self.scope != scope {
            self.scope = scope;
            self.pinned_focus_coin = Some(coin.clone());
            self.on_scope_or_tf_changed();
        }
        self.select_focus_coin(&coin);
        self.switch_view(View::Data);
    }

    /// Full volume ranking for the current 1/2/3 filter (2.9.22):
    /// 1 HL = Crypto+xyz combined, 2 Crypto, 3 xyz — the digits
    /// are only Wall/List filters. The Wall pages through this
    /// same list 24 cells at a time (2.10.40).
    pub(crate) fn full_ranked_coins(&self) -> Vec<String> {
        if self.wall_watch {
            return self.settings.watchlist.clone();
        }
        let mut coins: Vec<String> = self.all_markets.iter()
            .filter(|t| self.scope == Scope::Hl || t.source == self.scope)
            .map(|t| t.market.coin.clone())
            .collect();
        if coins.is_empty() {
            coins = self.markets.iter().map(|m| m.coin.clone()).collect();
        }
        coins
    }

    /// Rank label for the header coin button: the combined
    /// 24h-volume rank (same trunk as Wall cells and List
    /// rows, 2.10.40), falling back to the filtered-pool
    /// position until the universe loads.
    pub(crate) fn focus_rank_label(&self) -> usize {
        if let Some(m) = self.markets.get(self.focus_idx) {
            if let Some(rank) = self.combined_rank(&m.coin) {
                return rank;
            }
            let coins = self.full_ranked_coins();
            if let Some(i) = coins.iter().position(|c| c == &m.coin) {
                return i + 1;
            }
        }
        self.focus_idx + 1
    }

    /// Step the focus coin through the FULL ranking (2.9.22),
    /// wrapping at both ends. The wall cursor and page follow
    /// the coin through the whole pool (2.10.40); a coin
    /// outside the pool is pinned after it.
    pub(crate) fn step_focus_full_rank(&mut self, steps: i32) {
        let coins = self.full_ranked_coins();
        if coins.is_empty() || steps == 0 { return; }
        let cur_coin = self.markets.get(self.focus_idx)
            .map(|m| m.coin.clone());
        let cur = cur_coin.as_ref()
            .and_then(|c| coins.iter().position(|x| x == c))
            .unwrap_or(0);
        let next = hyperliquid_terminal::model::full_rank_loop_idx(
            cur, steps, coins.len());
        let coin = coins[next].clone();
        if let Some(i) = self.markets.iter().position(|m| m.coin == coin) {
            self.pinned_focus_coin = None;
            self.focus_idx = i;
            self.wall_cursor = i;
            if self.view == View::Wall {
                self.grid_page = i / WALL_COUNT;
                self.page_started = Instant::now();
            }
        } else {
            self.pinned_focus_coin = Some(coin.clone());
            self.apply_pinned_focus();
            // Header window % needs this coin's candles too.
            if !self.candles.contains_key(&coin) {
                let pts = self.settings.points;
                self.queue_candles(&coin, pts, false);
            }
        }
        self.chart_view.offset = 0;
        self.last_switch = Instant::now();
    }

    /// Point focus_idx at the pinned coin, appending its market
    /// after the pool when it is not in the current scope pool.
    pub(crate) fn apply_pinned_focus(&mut self) {
        let Some(coin) = self.pinned_focus_coin.clone() else { return };
        if let Some(i) = self.markets.iter().position(|m| m.coin == coin) {
            self.focus_idx = i;
        } else if let Some(item) = self
            .top48_lists
            .iter()
            .flatten()
            .find(|t| t.market.coin == coin)
            .or_else(|| self.ticker.iter().find(|t| t.market.coin == coin))
            .or_else(|| self.all_markets.iter().find(|t| t.market.coin == coin))
        {
            self.markets.push(item.market.clone());
            self.focus_idx = self.markets.len() - 1;
        }
    }

    pub(crate) fn effective_grid(&self) -> GridMode {
        // Wall fixed at 24 cells per page (2.10.7 grid,
        // 2.10.40 paging): no grid choice, no capacity
        // downgrade; pages browse the whole pool.
        GridMode::Wall24
    }

    /// G / grid button: cycle 24 -> 1 -> 2x2 -> 2x4 -> 24
    /// from the EFFECTIVE mode (manual choice then sticks while
    /// it fits; shrinking below it auto-downgrades).
    pub(crate) fn cycle_grid_mode(&mut self) {
        // Wall fixed at 24 (2.10.7): G no longer cycles.
        self.grid_page = 0;
    }

    /// Wall 1/2/3 (2.9.7): switch the Wall market directly,
    /// no picker menu. Single keeps the picker; List switches
    /// its own tabs.
    pub(crate) fn switch_wall_scope(&mut self, scope: Scope) {
        let was_watch = self.wall_watch;
        self.wall_watch = false;
        if self.scope != scope || was_watch {
            self.scope = scope;
            self.top48_scope = scope;
            self.pinned_focus_coin = None;
            self.on_scope_or_tf_changed();
        }
    }

    /// Wall 4 (2.9.7): Wall pool becomes the watchlist directly.
    pub(crate) fn switch_wall_watch(&mut self) {
        if self.settings.watchlist.is_empty() {
            self.status_msg = if self.settings.lang == Lang::Zh {
                "自選清單係空嘅".to_string()
            } else {
                "Watchlist is empty".to_string()
            };
            return;
        }
        self.wall_watch = true;
        self.rebuild_wall_watch();
        self.on_scope_or_tf_changed();
    }

    /// Current market state for the one-button header (2.9.8):
    /// 0 HL, 1 Crypto, 2 xyz, 3 watchlist.
    pub(crate) fn market_state(&self) -> usize {
        // An open picker owns the market state (2.10.44):
        // its header is the list header on screen, whatever
        // page sits behind it (List included -- before this
        // the picker title said Crypto while the state, and
        // every switch, acted on the List tab behind).
        if let Some(scope) = self.picker_open {
            return market_selector_index(Some((scope, self.picker_watch)), 0);
        }
        match self.view {
            View::Wall if self.wall_watch => 3,
            View::List if self.list_watch_tab => 3,
            View::List => self.top48_scope.index(),
            _ => self.scope.index(),
        }
    }

    /// Counts printed on the list-header market selector
    /// (2.10.44): [HL, Crypto, xyz, watchlist] from the one
    /// all_markets trunk; before it loads, the per-scope
    /// Top-48 fallback lists stand in (same fallback the
    /// rows themselves use).
    pub(crate) fn market_counts(&self) -> [usize; 4] {
        if self.all_markets.is_empty() {
            [
                self.top48_lists[Scope::Hl.index()].len(),
                self.top48_lists[Scope::Crypto.index()].len(),
                self.top48_lists[Scope::Xyz.index()].len(),
                self.settings.watchlist.len(),
            ]
        } else {
            market_selector_counts(&self.all_markets, self.settings.watchlist.len())
        }
    }

    /// Rotate the market button (click / hover wheel, 2.9.8).
    /// Per-page behaviour is unchanged: Wall switches its pool
    /// directly, List switches its tab, Single follows with the
    /// picker. 1/2/3/4 keys keep working as before.
    pub(crate) fn cycle_market_state(&mut self, steps: i32) {
        if steps == 0 {
            return;
        }
        let next = (self.market_state() as i32 + steps).clamp(0, 3) as usize; // 2.9.17 ends stop
        self.set_market_state(next);
    }

    /// Pick a market state directly (dropdown list, 2.9.24).
    pub(crate) fn set_market_state(&mut self, next: usize) {
        // Picker open (2.10.44): switch the picker itself --
        // the list header on screen -- and keep the List
        // tab behind it in sync, one system. The search
        // query stays (search is all-market anyway); the
        // highlight resets to the top of the new market.
        if self.picker_open.is_some() {
            if next == 3 {
                self.picker_open = Some(Scope::Hl);
                self.picker_watch = true;
            } else {
                let scope = Scope::ALL[next];
                self.picker_open = Some(scope);
                self.picker_watch = false;
                self.top48_scope = scope;
                if self.top48_lists[scope.index()].is_empty() {
                    self.last_meta_at = None;
                    self.request_meta();
                }
            }
            if self.view == View::List {
                self.list_watch_tab = next == 3;
                self.list_sel = 0;
            }
            self.picker_sel = 0;
            self.picker_scroll_to_sel = true;
            self.top48_wanted = true;
            return;
        }
        match self.view {
            View::Wall => {
                if next == 3 {
                    self.switch_wall_watch();
                } else {
                    self.switch_wall_scope(Scope::ALL[next]);
                }
            }
            View::List => {
                if next == 3 {
                    self.list_watch_tab = true;
                } else {
                    self.top48_scope = Scope::ALL[next];
                    self.list_watch_tab = false;
                }
                self.list_sel = 0;
                self.top48_wanted = true;
            }
            _ => {
                if next == 3 {
                    if !(self.picker_watch && self.picker_open.is_some()) {
                        self.toggle_watch_picker();
                    }
                } else {
                    let scope = Scope::ALL[next];
                    if self.picker_open.is_some() {
                        if self.picker_watch || self.picker_open != Some(scope) {
                            self.toggle_picker(scope);
                        }
                    } else if self.scope != scope {
                        self.scope = scope;
                        self.top48_scope = scope;
                        self.pinned_focus_coin = None;
                        self.on_scope_or_tf_changed();
                    }
                }
            }
        }
    }

    pub(crate) fn rebuild_wall_watch(&mut self) {
        let watch = self.settings.watchlist.clone();
        let mut pool: Vec<Market> = Vec::new();
        for coin in &watch {
            if let Some(item) = self.all_markets.iter().find(|t| &t.market.coin == coin) {
                pool.push(item.market.clone());
            } else if let Some(m) = self.markets.iter().find(|m| &m.coin == coin) {
                pool.push(m.clone());
            }
        }
        if !pool.is_empty() {
            self.markets = pool;
        }
    }

    pub(crate) fn on_scope_or_tf_changed(&mut self) {
        self.grid_page = 0;
        self.page_started = Instant::now();
        self.gen += 1;
        self.candle_queue.clear();
        self.candle_queued.clear();
        self.candle_in_flight_set.clear();
        self.candle_fetched_at.clear();
        self.chart_view.offset = 0; // keep user candle count (2.9.3)
        // Show whatever DB has for the new scope/tf instantly.
        // Watchlist wall keeps its own pool (2.9.7).
        if self.wall_watch {
            self.rebuild_wall_watch();
        } else {
            let snap = self.db.load_last_markets(self.scope);
            if !snap.is_empty() {
                self.markets = snap;
            }
        }
        self.candles.clear();
        self.focus_candles.clear();
        self.focus_fetched_at.clear();
        self.focus_attempt_at.clear();
        self.apply_pinned_focus();
        let range = self.wall_visible_range();
        let coins: Vec<String> = self.markets[range].iter().map(|m| m.coin.clone()).collect();
        self.candles = self
            .db
            .load_candles_batch(&coins, &self.tf.clone(), self.settings.points);
        self.queue_wall_candles();
        self.last_meta_at = None;
        self.request_meta();
    }

    /// Daily update check (2.10.12): once per UTC day --
    /// at/after 00:00 UTC, or on first launch that day if
    /// the app was closed at midnight. Old version tells
    /// the user via version button + status line; never
    /// auto-downloads.
    pub(crate) fn maybe_daily_update_check(&mut self) {
        if matches!(self.update_state,
            UpdateState::Checking | UpdateState::Downloading(..)
            | UpdateState::Available(_) | UpdateState::ReadyToRestart(..)) {
            return;
        }
        let utc_day = now_ms() / 86_400_000;
        let last: i64 = self.db.get_setting("update_check_utc_day")
            .and_then(|v| v.parse().ok()).unwrap_or(-1);
        if utc_day != last {
            self.db.set_setting("update_check_utc_day", &utc_day.to_string());
            self.start_update_check();
        }
    }

    pub(crate) fn start_update_check(&mut self) {
        // Checking runs a slow random 3.0-5.0s process
        // (2.10.23, Yip: orb too fast, checking 3-5s, let
        // the orb move slowly); a faster result is held
        // until it finishes, then result + party popper.
        self.update_state = UpdateState::Checking;
        self.check_started = Some(Instant::now());
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        self.check_min_secs = 3.0 + (nanos % 2000) as f32 / 1000.0;
        // Slow-to-fast ramp over this check's duration
        // (2.10.30): calm at the start, full pace by the
        // time the result lands. No random agitation.
        self.check_orb = OrbMotion::new(self.check_min_secs);
        self.pending_update = None;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::UpdateCheck(update::check_latest()));
        });
    }

    pub(crate) fn start_update_download(&mut self, rel: Release) {
        // Digest gate (2.10.42): self-replace ONLY an exe asset
        // carrying a well-formed sha256 digest (verified during
        // download). No digest -> no self-replace: download the
        // zip (preferred) or the bare exe beside the running exe
        // and open that folder for manual install.
        let self_replace = rel.exe.clone().filter(|e| update::self_replaceable(e));
        let (asset, is_exe, dest) = if let Some(exe) = self_replace {
            match update::staged_exe_path() {
                Ok(p) => (exe, true, p),
                Err(e) => { self.update_state = UpdateState::Failed(e); return; }
            }
        } else if let Some(manual) = rel.zip.clone().or_else(|| rel.exe.clone()) {
            let dir = update::current_exe().ok()
                .and_then(|p| p.parent().map(|d| d.to_path_buf()))
                .unwrap_or_else(std::env::temp_dir);
            // Asset name is remote input: keep only the file name.
            let file_name = std::path::Path::new(&manual.name)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| "HyperliquidTerminal-update.zip".to_string());
            let dest = dir.join(file_name);
            (manual, false, dest)
        } else {
            self.update_state = UpdateState::Failed(
                "release has no exe/zip asset".into());
            return;
        };
        let version = rel.version.clone();
        self.update_state = UpdateState::Downloading(rel, 0, asset.size);
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let txp = tx.clone();
            let result = update::download(&asset, &dest, move |done, total| {
                let _ = txp.send(Msg::UpdateProgress(done, total));
            }).map(|_| dest);
            let _ = tx.send(Msg::UpdateDownloaded(is_exe, version, result));
        });
    }

    pub(crate) fn apply_update_check(&mut self, result: Result<Release, String>) {
        let next = match result {
            Ok(rel) if update::is_newer(&rel.version, env!("CARGO_PKG_VERSION")) => {
                UpdateState::Available(rel)
            }
            Ok(_) => UpdateState::UpToDate,
            Err(e) => UpdateState::Failed(e),
        };
        if let UpdateState::Available(rel) = &next {
            self.status_msg = if self.settings.lang == Lang::Zh {
                format!("有新版 v{} · 撳版本掣更新", rel.version)
            } else {
                format!("Update v{} available · click version button", rel.version)
            };
        }
        let was_checking = matches!(self.update_state, UpdateState::Checking);
        self.update_state = next;
        self.check_started = None;
        if was_checking {
            // 2.10.28 residual-glow fix: orb/hold state
            // back to zero on completion; the firework
            // overlay + its clearing repaint (frame.rs)
            // guarantee a clean presented frame after.
            self.check_orb = OrbMotion::new(4.0);
            self.version_hold_at = None;
            self.version_hold_fired = false;
        }
        if was_checking {
            // Checking done: firework bursts from the
            // version button frame (2.9.48).
            self.firework = Some((
                Instant::now(),
                self.version_rect.unwrap_or(Rect::from_min_size(
                    egui::Pos2::new(12.0, 686.0),
                    Vec2::new(172.0, 30.0),
                )),
            ));
        }
    }

    /// WS push (2.10.12 candle; 2.10.28 Data sources):
    /// HL candle on Single/Data, HL book/trades only on
    /// Data with HYPE enabled; BN/OKX/LIT threads only
    /// while on Data with that source enabled -- leaving
    /// Data disconnects them. Coin/source changes bump
    /// the generation, clear old data, resubscribe.
    /// WS trunk (2.10.35; candle lane 2.10.48): spawn
    /// once, keep the ctx + candle subscription set
    /// synced to the VISIBLE Wall page's 24 coins at
    /// the current TF (2.10.40 paging: flipping the
    /// page or switching TF swaps the subscription
    /// set, never subscribes the whole market; allMids
    /// still covers every coin's price). The candle
    /// lane lets the Wall skip periodic REST refreshes
    /// -- push delivers the forming bar and bar rolls
    /// at zero REST weight. Skipped only for offline
    /// screenshot previews (HLTERMINAL_SHOT_OFFLINE=1)
    /// so shots stay frozen.
    pub(crate) fn ensure_ws_trunk(&mut self) {
        if env_override("SHOT_OFFLINE").as_deref() == Some("1") {
            return;
        }
        if self.ws_trunk_ctl.is_none() {
            let (ctl_tx, ctl_rx) =
                std::sync::mpsc::channel::<(Vec<String>, String)>();
            let g = self.ws_trunk_gen.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            ws::spawn_trunk(self.tx.clone(), self.ws_trunk_gen.clone(), g, ctl_rx);
            self.ws_trunk_ctl = Some(ctl_tx);
        }
        let range = self.wall_visible_range();
        let want: Vec<String> = self.markets[range]
            .iter()
            .map(|m| m.coin.clone())
            .collect();
        if want != self.ws_trunk_coins || self.tf != self.ws_trunk_tf {
            if self.tf != self.ws_trunk_tf {
                // Push cover is per-TF: old-TF arrivals
                // must not vouch for the new TF's bars.
                self.ws_candle_at.clear();
            }
            self.ws_trunk_coins = want.clone();
            self.ws_trunk_tf = self.tf.clone();
            if let Some(ctl) = &self.ws_trunk_ctl {
                let _ = ctl.send((want, self.tf.clone()));
            }
        }
    }

    /// Whether WS candle push currently covers `coin`
    /// at the current TF (2.10.48): trunk live, coin in
    /// the visible subscription set, and a push seen
    /// within the last 3 minutes (quiet coins push
    /// rarely; the heal fetch bounds the risk either
    /// way -- see wall_candle_rest_needed).
    pub(crate) fn ws_candle_live(&self, coin: &str) -> bool {
        self.ws_trunk_live
            && self.ws_trunk_tf == self.tf
            && self.ws_trunk_coins.iter().any(|c| c == coin)
            && self
                .ws_candle_at
                .get(coin)
                .map(|t| t.elapsed() < Duration::from_secs(180))
                .unwrap_or(false)
    }

    /// Render-first DB batch (2.10.35): WS-updated last
    /// candles flush to the writer thread at most every
    /// 5s; the markets snapshot at most every 60s. The
    /// render path never waits on SQLite.
    pub(crate) fn flush_ws_db(&mut self) {
        let now = now_ms();
        let last = self
            .ws_db_flush_at
            .map(|t| now - t.elapsed().as_millis() as i64)
            .unwrap_or(0);
        if ws_db_flush_due(last, now, !self.ws_dirty_candles.is_empty(), 5_000) {
            self.ws_db_flush_at = Some(Instant::now());
            for (coin, (tf, candle)) in self.ws_dirty_candles.drain() {
                // 1m persists (2.10.46); 3m never reaches
                // DB. TF travels with the bar (2.10.48).
                if db_stores_candle_tf(&tf) {
                    let _ = self.db_writer.send(DbWrite::Candles(coin, tf, vec![candle]));
                }
            }
        }
        let save_due = self
            .ws_markets_save_at
            .map(|t| t.elapsed() >= Duration::from_secs(60))
            .unwrap_or(true);
        if save_due && self.ws_trunk_live && !self.markets.is_empty() {
            self.ws_markets_save_at = Some(Instant::now());
            let _ = self.db_writer.send(DbWrite::Markets(self.scope, self.markets.clone()));
        }
    }

    /// Update the live last candle's close/high/low from
    /// a WS price (window % moves in real time), only
    /// when the last bar IS the current TF bar -- never
    /// rewrite a closed bar. Marks the candle dirty for
    /// the batched DB flush.
    pub(crate) fn ws_touch_last_candle(&mut self, coin: &str, price: f64) {
        if price <= 0.0 {
            return;
        }
        let tf_ms = tf_millis(&self.tf);
        let now = now_ms();
        let bar_start = now - now.rem_euclid(tf_ms);
        for map in [&mut self.candles, &mut self.focus_candles] {
            if let Some(last) = map.get_mut(coin).and_then(|cs| cs.last_mut()) {
                if last.ts == bar_start {
                    last.close = price;
                    last.high = last.high.max(price);
                    last.low = if last.low > 0.0 { last.low.min(price) } else { price };
                    let candle = last.clone();
                    self.ws_dirty_candles
                        .insert(coin.to_string(), (self.tf.clone(), candle));
                }
            }
        }
    }

    pub(crate) fn ensure_data_ws(&mut self, ctx: &egui::Context) {
        self.ensure_ws_trunk();
        self.flush_ws_db();
        // Preview seed (HLTERMINAL_OF_SEED=1): keep the
        // synthetic chips/panels frozen for screenshots;
        // live threads would overwrite seed status with
        // real connect/down state. Env-gated preview
        // only -- the live path never takes this branch.
        if env_override("OF_SEED").as_deref() == Some("1") {
            if self.view == View::Data && !self.mini {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            return;
        }
        let coin = self
            .pinned_focus_coin
            .clone()
            .or_else(|| self.markets.get(self.focus_idx).map(|m| m.coin.clone()));
        if self.view == View::Data && !self.mini {
            if let Some(c) = &coin {
                if *c != self.of_coin {
                    self.of_coin = c.clone();
                    self.clear_of_all();
                }
            }
        }
        let want_hl = if matches!(self.view, View::Focus | View::Data) && !self.mini {
            coin.clone().map(|c| {
                (c, self.tf.clone(), self.view == View::Data && self.of_sources[3].enabled)
            })
        } else {
            None
        };
        if want_hl != self.ws_sub {
            let g = self.ws_gen.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            if let Some((c, tf, want_of)) = &want_hl {
                ws::spawn_candle(
                    c.clone(),
                    tf.clone(),
                    *want_of,
                    self.tx.clone(),
                    self.ws_gen.clone(),
                    g,
                );
                // HYPE seed (2.10.27 recentTrades) once per
                // Data entry / coin / re-enable, so the
                // footprint starts with prints. Charged to
                // the 16 weight/sec guarantee bucket
                // (2.10.45) like every other REST lane.
                if *want_of && self.of_sources[3].trades.is_empty() {
                    self.rate_tokens = (self.rate_tokens
                        - RECENT_TRADES_WEIGHT)
                        .max(CANDLE_BUDGET_DEFICIT_FLOOR);
                    let tx = self.tx.clone();
                    let coin2 = c.clone();
                    std::thread::spawn(move || {
                        if let Ok(trades) = api::fetch_recent_trades(&coin2) {
                            let _ = tx.send(Msg::WsTrades { src: 3, coin: coin2, trades });
                        }
                    });
                }
            }
            self.ws_sub = want_hl;
        }
        for i in 0..3 {
            let want = if self.view == View::Data && !self.mini && self.of_sources[i].enabled {
                coin.clone()
            } else {
                None
            };
            if want != self.of_ext_sub[i] {
                let g = self.of_ext_gen[i].fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                self.of_sources[i].clear_data();
                self.of_sources[i].note.clear();
                self.of_sources[i].status = if want.is_some() { 0 } else { 3 };
                if let Some(c) = &want {
                    ws::spawn_source(
                        i as u8,
                        c.clone(),
                        self.tx.clone(),
                        self.of_ext_gen[i].clone(),
                        g,
                    );
                }
                self.of_ext_sub[i] = want;
            }
        }
        // Liquidation feed (2.10.31; 2.10.32 strip):
        // the Liq card is always in the bottom strip
        // now, so subscribe while the Data page is open
        // and the BN source is on -- the hover float
        // must have prints the moment it opens, not
        // start connecting then. Anything else (leave
        // Data / BN off / Dock) disconnects.
        {
            let want_liq = if self.view == View::Data
                && !self.mini
                && self.of_sources[0].enabled
            {
                coin.clone()
            } else {
                None
            };
            if want_liq != self.liq_sub {
                let g = self.liq_gen.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                self.liq_prints.clear();
                self.liq_note.clear();
                self.liq_last_at = None;
                self.liq_status = if want_liq.is_some() { 0 } else { 3 };
                if let Some(c) = &want_liq {
                    ws::spawn_liq(c.clone(), self.tx.clone(), self.liq_gen.clone(), g);
                }
                self.liq_sub = want_liq;
            }
        }
        if self.view == View::Data && !self.mini {
            // Heatmap samples at 100ms.
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        } else if self.ws_sub.is_some() {
            // Push updates repaint on arrival; a 1s tick
            // guarantees the freshness bound visibly
            // (2.10.26 Single behaviour).
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
    }

    /// Wall corner-bubble rank history (2.10.43): the
    /// 2.10.40 bubble said "24h" but compared ~1 minute,
    /// so it only ever read "--" (Yip screenshot). Now:
    /// sample the full combined ranking every 5 minutes
    /// into DB rank_history (kept 26h, survives restart),
    /// delta vs the snapshot closest to 24h ago -- or the
    /// oldest >=10m snapshot while history builds, with
    /// the bubble label showing that true age. The
    /// 15-minute trigger fires on a rank change vs the
    /// previous meta only when the long-window delta is
    /// a real move, so a triggered bubble never sits up
    /// showing flat. Zero extra fetch: `all` is the meta
    /// payload already in hand.
    pub(crate) fn update_rank_history(&mut self, all: &[TickerItem], now: i64) {
        let current: HashMap<String, usize> = all
            .iter()
            .filter(|t| t.rank > 0)
            .map(|t| (t.market.coin.clone(), t.rank))
            .collect();
        if current.is_empty() {
            return;
        }
        // Sample at most every 5 minutes.
        let due = self
            .rank_history
            .back()
            .map(|(ts, _)| now - ts >= RANK_HISTORY_SAMPLE_MS)
            .unwrap_or(true);
        if due {
            let ranks: Vec<(String, usize)> =
                current.iter().map(|(c, r)| (c.clone(), *r)).collect();
            let _ = self.db_writer.send(DbWrite::RankSnapshot { ts: now, ranks, keep_ms: RANK_HISTORY_KEEP_MS });
            self.rank_history.push_back((now, current.clone()));
            while self
                .rank_history
                .front()
                .map(|(ts, _)| now - ts > RANK_HISTORY_KEEP_MS)
                .unwrap_or(false)
            {
                self.rank_history.pop_front();
            }
        }
        // Baseline + deltas for every rank.
        let times: Vec<i64> = self.rank_history.iter().map(|(ts, _)| *ts).collect();
        match rank_baseline_pick(&times, now) {
            Some(base_ts) => {
                if let Some((_, base)) =
                    self.rank_history.iter().find(|(ts, _)| *ts == base_ts)
                {
                    self.rank_deltas = current
                        .iter()
                        .filter_map(|(coin, rank)| {
                            base.get(coin)
                                .map(|old| (coin.clone(), rank_delta(*old, *rank)))
                        })
                        .collect();
                    self.rank_baseline_label =
                        rank_baseline_label(now - base_ts);
                }
            }
            None => {
                self.rank_deltas.clear();
                self.rank_baseline_label = "24h".to_string();
            }
        }
        // 15-minute trigger: rank changed vs previous meta
        // AND the long-window delta is non-flat.
        let mut triggered = false;
        if !self.rank_prev.is_empty() {
            for (coin, rank) in &current {
                if matches!(self.rank_deltas.get(coin), Some(d) if *d != 0)
                    && rank_trigger_record(
                        &mut self.rank_triggers,
                        coin,
                        self.rank_prev.get(coin).copied(),
                        *rank,
                        now,
                    )
                {
                    triggered = true;
                }
            }
        }
        let before = self.rank_triggers.len();
        self.rank_triggers
            .retain(|_, at| rank_trigger_active(Some(*at), now));
        let pruned = self.rank_triggers.len() != before;
        let since_save = self
            .rank_trigger_saved_at
            .map(|t| t.elapsed())
            .unwrap_or(Duration::from_secs(3600));
        if (triggered && since_save >= Duration::from_secs(5))
            || ((triggered || pruned) && since_save >= Duration::from_secs(60))
        {
            let text = rank_trigger_serialize(&self.rank_triggers, now);
            let _ = self.db_writer.send(DbWrite::Settings(vec![("wall_rank_trigger_15m".to_string(), text)]));
            self.rank_trigger_saved_at = Some(Instant::now());
        }
        self.rank_prev = current;
    }

    /// Merge one WS-pushed candle (2.10.48): replace
    /// the forming bar or append the rolled bar, trim
    /// to the window, mark push cover + DB-dirty.
    /// Only into series that already exist -- WS never
    /// invents a history window; REST seeds it once.
    pub(crate) fn apply_ws_candle(&mut self, coin: String, tf: String, candle: Candle) {
        if tf != self.tf {
            return;
        }
        self.ws_candle_at.insert(coin.clone(), Instant::now());
        let wall_cap = candle_window_points(&tf, self.settings.points);
        let focus_cap = candle_window_points(&tf, chart::FOCUS_CANDLES);
        for (map, cap) in [
            (&mut self.candles, wall_cap),
            (&mut self.focus_candles, focus_cap),
        ] {
            if let Some(cs) = map.get_mut(&coin) {
                match cs.last_mut() {
                    Some(last) if last.ts == candle.ts => *last = candle.clone(),
                    Some(last) if candle.ts > last.ts => cs.push(candle.clone()),
                    _ => {}
                }
                if cs.len() > cap {
                    cs.drain(0..cs.len() - cap);
                }
            }
        }
        self.ws_dirty_candles.insert(coin, (tf, candle));
    }

    pub(crate) fn poll_messages(&mut self) {
        // Per-frame budget (2.9.40): a meta + candle burst
        // used to be processed whole in one frame, spiking
        // frame time exactly while data was loading.
        // Held checking result (2.10.0): apply once the
        // random 3.0-5.0s checking minimum has elapsed.
        if self.pending_update.is_some()
            && self.check_started.map(|s| s.elapsed().as_secs_f32() >= self.check_min_secs).unwrap_or(true)
        {
            let result = self.pending_update.take().unwrap();
            self.apply_update_check(result);
        }
        let poll_start = Instant::now();
        let mut poll_count = 0usize;
        self.poll_backlog = false;
        while let Ok(msg) = self.rx.try_recv() {
            poll_count += 1;
            match msg {
                Msg::Meta { gen, scope, result } => {
                    self.meta_in_flight = false;
                    if gen != self.gen || scope != self.scope {
                        continue; // stale response, discard
                    }
                    match result {
                        Ok((markets, ticker, lists, all)) => {
                            // Rank-move preview seed (2.10.38,
                            // env-gated SYNTHETIC): keep the
                            // seeded all_markets / signals for
                            // screenshots; live meta would
                            // replace the SYN rows within ~2s.
                            // Never set outside preview shots.
                            let rank_move_seed = (env_override("RANK_MOVE").as_deref() == Some("1")
                                    || env_override("WALL_BADGES").as_deref() == Some("1"))
                                    && env_override("SHOT_OFFLINE").as_deref() == Some("1");
                            if !ticker.is_empty() {
                                // Ticker signals vs ~1m ago
                                // (2.10.12): volume-rank move +
                                // 1m price move, from meta
                                // snapshots -- zero extra fetch.
                                let now = now_ms();
                                let snap: HashMap<String, (usize, f64)> = ticker.iter()
                                    .map(|t| (t.market.coin.clone(), (t.rank, t.market.price)))
                                    .collect();
                                if !rank_move_seed {
                                    if let Some((_, old)) = self.ticker_hist.iter()
                                        .find(|(ts, _)| now - ts >= 55_000)
                                    {
                                        self.ticker_signals = snap
                                            .iter()
                                            .filter_map(|(coin, (rank, price))| {
                                                old.get(coin).map(|(orank, oprice)| {
                                                    (
                                                        coin.clone(),
                                                        (
                                                            rank_delta(*orank, *rank),
                                                            if *oprice > 0.0 {
                                                                ((price / oprice - 1.0) * 100.0)
                                                                    as f32
                                                            } else {
                                                                0.0
                                                            },
                                                        ),
                                                    )
                                                })
                                            })
                                            .collect();
                                    }
                                }
                                self.ticker_hist.push_back((now, snap));
                                while self.ticker_hist.front()
                                    .map(|(ts, _)| now - ts > 90_000).unwrap_or(false) {
                                    self.ticker_hist.pop_front();
                                }
                                self.ticker = ticker;
                            }
                            if lists.iter().any(|l| !l.is_empty()) {
                                self.top48_lists = lists;
                            }
                            if !all.is_empty() && !rank_move_seed {
                                // Wall bubble long-window
                                // baseline (2.10.43): sample /
                                // delta / trigger from the
                                // full combined ranking in
                                // this same payload.
                                self.update_rank_history(&all, now_ms());
                                self.all_markets = all;
                            }
                            let _ = self.db_writer.send(DbWrite::Markets(scope, markets.clone()));
                            // Focus/cursor follow their coin
                            // across the refresh (the pool
                            // reorders under them); the browse
                            // page stays put, clamped if the
                            // pool shrank (2.10.40).
                            let focus_coin = self.markets
                                .get(self.focus_idx).map(|m| m.coin.clone());
                            let cursor_coin = self.markets
                                .get(self.wall_cursor).map(|m| m.coin.clone());
                            if self.wall_watch {
                                self.rebuild_wall_watch();
                            } else if !rank_move_seed {
                                self.markets = markets;
                            }
                            if let Some(c) = &focus_coin {
                                if let Some(i) = self.markets.iter()
                                    .position(|m| &m.coin == c) {
                                    self.focus_idx = i;
                                }
                            }
                            if let Some(c) = &cursor_coin {
                                if let Some(i) = self.markets.iter()
                                    .position(|m| &m.coin == c) {
                                    self.wall_cursor = i;
                                }
                            }
                            self.grid_page = wall_page_clamp(
                                self.grid_page, self.markets.len());
                            if let Some(coin) = self.pending_focus_coin.take() {
                                self.open_coin_candle(coin);
                            } else {
                                // Keep a pinned pick in place
                                // across ranking refreshes.
                                self.apply_pinned_focus();
                            }
                            // Backfill only after the first screen is
                            // loaded (+8s), never competing with it.
                            if !self.backfill_started && self.backfill_due.is_none() {
                                self.backfill_due =
                                    Some(Instant::now() + Duration::from_secs(8));
                            }
                            if self.meta_fail_count > 0 {
                                let texts = i18n::t(self.settings.lang);
                                self.status_msg = texts.recovered.to_string();
                            }
                            self.meta_fail_count = 0;
                            self.next_retry_at = None;
                            if self.last_meta_ok.is_none() {
                                startup_log(&format!(
                                    "first meta ok: {} markets, {} universe",
                                    self.markets.len(),
                                    self.all_markets.len()
                                ));
                            }
                            self.last_meta_ok = Some(Instant::now());
                            self.queue_wall_candles();
                        }
                        Err(e) => {
                            self.meta_fail_count += 1;
                            let backoff = (5u64 << self.meta_fail_count.min(4)).min(60);
                            self.next_retry_at =
                                Some(Instant::now() + Duration::from_secs(backoff));
                            self.status_msg = e;
                        }
                    }
                }
                Msg::Candles { gen, coin, tf, points, fetch_points, focus, history, result } => {
                    self.candle_in_flight = self.candle_in_flight.saturating_sub(1);
                    if history {
                        self.history_in_flight = self.history_in_flight.saturating_sub(1);
                    } else {
                        self.visible_in_flight = self.visible_in_flight.saturating_sub(1);
                    }
                    let req = CandleReq {
                        coin: coin.clone(),
                        tf: tf.clone(),
                        points,
                        fetch_points,
                        focus,
                        history,
                    };
                    self.candle_in_flight_set.remove(&req.key());
                    // 429 (2.9.7): start/extend the global cooldown
                    // and put the request back at the FRONT of its
                    // queue — loading cells retry first once the
                    // cooldown expires instead of waiting for the
                    // next meta refresh. Success clears the streak.
                    // 2.9.36: also drain the token budget so history
                    // stays parked long after the cooldown ends.
                    match &result {
                        Ok(_) => self.rate_fail_streak = 0,
                        Err(e) if e.contains("429") => {
                            self.rate_fail_streak += 1;
                            let secs = rate_cooldown_secs(self.rate_fail_streak);
                            self.rate_cooldown_until =
                                Some(Instant::now() + Duration::from_secs(secs));
                            self.rate_tokens = self.rate_tokens.min(-300.0);
                            self.status_msg = if self.settings.lang == Lang::Zh {
                                format!("限流 (429) · 等 {secs} 秒")
                            } else {
                                format!("rate limited (429) · {secs}s")
                            };
                            if history {
                                if self.history_queued.insert(req.key()) {
                                    self.history_queue.insert(0, req);
                                }
                            } else if self.candle_queued.insert(req.key()) {
                                // 1m included (2.10.46 priority):
                                // requeue at the front like any
                                // visible TF; cooldown + drained
                                // tokens pace the retry.
                                self.candle_queue.insert(0, req);
                            }
                            continue;
                        }
                        Err(_) => {}
                    }
                    if history {
                        self.prefetch_done += 1;
                        // Young-coin proof (2.10.1): a completed
                        // full-window fetch means the API gave
                        // all the history there is; remember it
                        // so coverage never re-demands bars a
                        // young coin cannot have.
                        if fetch_points >= points && result.is_ok() {
                            self.db.set_setting(
                                &format!("hist_full:{coin}:{tf}"),
                                &now_ms().to_string(),
                            );
                        }
                        if tf == "1d" && self.daily_pending.remove(&coin) {
                            if let Ok(cs) = &result {
                                if let Some(last) = cs.last() {
                                    self.daily_hl
                                        .insert(coin.clone(), (last.high, last.low));
                                }
                            }
                        }
                        // Cache fill only: always store, never disturb
                        // the visible wall (even after scope/TF switches).
                        // Incremental rows merge into SQLite by PK.
                        if let Ok(cs) = result {
                            if db_stores_candle_tf(&tf) {
                                let _ = self.db_writer.send(DbWrite::Candles(coin, tf, cs));
                            }
                        }
                        continue;
                    }
                    if let Ok(cs) = result {
                        if !cs.is_empty() {
                            // Store even if the user already switched
                            // scope/TF (only the display merge is
                            // generation-gated); 1m reaches the
                            // writer (2.10.46), 3m never does.
                            if db_stores_candle_tf(&tf) {
                                let _ = self.db_writer.send(DbWrite::Candles(coin.clone(), tf.clone(), cs.clone()));
                            }
                            if gen == self.gen && tf == self.tf {
                                if focus {
                                    let existing = self
                                        .focus_candles
                                        .get(&coin)
                                        .cloned()
                                        .unwrap_or_default();
                                    let merged = merge_candles(&existing, &cs, points);
                                    let n = merged.len();
                                    self.focus_candles.insert(coin.clone(), merged);
                                    self.focus_fetched_at.insert(coin.clone(), Instant::now());
                                    let texts = i18n::t(self.settings.lang);
                                    self.status_msg =
                                        format!("{} {} {}×{}", texts.fetched_candles, coin, n, tf);
                                } else {
                                    let existing = self
                                        .candles
                                        .get(&coin)
                                        .cloned()
                                        .unwrap_or_default();
                                    let merged = merge_candles(&existing, &cs, points);
                                    self.candles.insert(coin.clone(), merged);
                                    self.candle_fetched_at.insert(coin, Instant::now());
                                }
                            }
                        }
                    }
                }
                Msg::WsTrunkStatus { live, note } => {
                    self.ws_trunk_live = live;
                    if live {
                        self.ws_trunk_last_at = Some(Instant::now());
                    } else if !note.is_empty() {
                        // Honest down state in the status
                        // line; STALE takes over after 15s
                        // of silence (is_live).
                        self.status_msg = format!("WS {note}");
                    }
                }
                Msg::WsMids(mids) => {
                    // Render-first: apply immediately.
                    // Wall Top-24 coins skip mids -- their
                    // activeAssetCtx mark is authoritative.
                    self.ws_trunk_live = true;
                    self.ws_trunk_last_at = Some(Instant::now());
                    let map: HashMap<&str, f64> =
                        mids.iter().map(|(c, px)| (c.as_str(), *px)).collect();
                    for m in self.markets.iter_mut() {
                        if !self.ws_trunk_coins.contains(&m.coin) {
                            if let Some(px) = map.get(m.coin.as_str()) {
                                m.price = *px;
                            }
                        }
                    }
                    for item in self.all_markets.iter_mut()
                        .chain(self.ticker.iter_mut())
                        .chain(self.top48_lists.iter_mut().flatten())
                    {
                        if let Some(px) = map.get(item.market.coin.as_str()) {
                            item.market.price = *px;
                        }
                    }
                    let touched: Vec<(String, f64)> = mids
                        .into_iter()
                        .filter(|(c, _)| self.candles.contains_key(c))
                        .collect();
                    for (coin, px) in touched {
                        self.ws_touch_last_candle(&coin, px);
                    }
                }
                Msg::WsCtx(ticks) => {
                    // Render-first ctx batch (<=10/s from
                    // the coalescing WS thread): markets,
                    // last-candle close (window %), 1m
                    // anomaly detection and live ranking
                    // all update now; DB follows batched.
                    self.ws_trunk_live = true;
                    self.ws_trunk_last_at = Some(Instant::now());
                    let now = now_ms();
                    for tick in &ticks {
                        for m in self.markets.iter_mut() {
                            if m.coin == tick.coin {
                                apply_ctx_tick(m, tick);
                            }
                        }
                        for item in self.all_markets.iter_mut()
                            .chain(self.ticker.iter_mut())
                            .chain(self.top48_lists.iter_mut().flatten())
                        {
                            if item.market.coin == tick.coin {
                                apply_ctx_tick(&mut item.market, tick);
                            }
                        }
                        self.ws_touch_last_candle(&tick.coin, tick.mark);
                        // 1m anomaly from the live price
                        // ring (same 0.30% threshold and
                        // minute-bucket dedup as REST).
                        let hist = self.ws_price_hist.entry(tick.coin.clone()).or_default();
                        if hist.back().map(|(ts, _)| now - ts >= 1_000).unwrap_or(true) {
                            hist.push_back((now, tick.mark));
                        }
                        while hist.front().map(|(ts, _)| now - ts > 90_000).unwrap_or(false) {
                            hist.pop_front();
                        }
                        if let Some(mv) = move_1m_pct(hist, now, tick.mark) {
                            // 1m% text + anomaly glow frame
                            // only (2.10.37): no 90m counting.
                            let sig = self.ticker_signals
                                .entry(tick.coin.clone()).or_insert((0, 0.0));
                            sig.1 = mv;
                        }
                    }
                    // Live ranking: re-sort the VISIBLE
                    // Wall page segment by WS day volume
                    // at most every 5s (cells do not
                    // jitter per tick; other pages keep
                    // meta order until visited/refresh);
                    // focus/cursor follow their coin, and
                    // a position change inside the Top 48
                    // (re)starts the bubble trigger.
                    let rerank_due = self.ws_rerank_at
                        .map(|t| t.elapsed() >= Duration::from_secs(5))
                        .unwrap_or(true);
                    if rerank_due && !self.wall_watch && self.markets.len() > 1 {
                        self.ws_rerank_at = Some(Instant::now());
                        let range = self.wall_visible_range();
                        let order = live_rank_order(&self.markets[range.clone()]);
                        if order.iter().enumerate().any(|(i, &o)| i != o) {
                            let prev_pos: HashMap<String, usize> = self.markets[range.clone()]
                                .iter().enumerate()
                                .map(|(i, m)| (m.coin.clone(), range.start + i + 1))
                                .collect();
                            let focus_coin = self.markets
                                .get(self.focus_idx).map(|m| m.coin.clone());
                            let cursor_coin = self.markets
                                .get(self.wall_cursor).map(|m| m.coin.clone());
                            let seg: Vec<Market> = order.iter()
                                .map(|&o| self.markets[range.start + o].clone()).collect();
                            self.markets[range.clone()].clone_from_slice(&seg);
                            let mut triggered = false;
                            for (i, m) in self.markets[range.clone()].iter().enumerate() {
                                let pos = range.start + i + 1;
                                if pos <= 48 && rank_trigger_record(
                                    &mut self.rank_triggers,
                                    &m.coin,
                                    prev_pos.get(&m.coin).copied(),
                                    pos,
                                    now,
                                ) {
                                    triggered = true;
                                }
                            }
                            if triggered {
                                let since_save = self.rank_trigger_saved_at
                                    .map(|t| t.elapsed())
                                    .unwrap_or(Duration::from_secs(3600));
                                if since_save >= Duration::from_secs(5) {
                                    let text = rank_trigger_serialize(
                                        &self.rank_triggers, now);
                                    let _ = self.db_writer.send(DbWrite::Settings(vec![("wall_rank_trigger_15m".to_string(), text)]));
                                    self.rank_trigger_saved_at = Some(Instant::now());
                                }
                            }
                            if let Some(c) = focus_coin {
                                if let Some(i) = self.markets.iter().position(|m| m.coin == c) {
                                    self.focus_idx = i;
                                }
                            }
                            if let Some(c) = cursor_coin {
                                if let Some(i) = self.markets.iter().position(|m| m.coin == c) {
                                    self.wall_cursor = i;
                                }
                            }
                        }
                    }
                    self.flush_ws_db();
                }
                Msg::WsCandle { coin, tf, candle } => {
                    self.apply_ws_candle(coin, tf, candle);
                }
                Msg::WsCandleBatch(batch) => {
                    // Visible-page candle push (2.10.48):
                    // same merge as Single, per coin.
                    for (coin, tf, candle) in batch {
                        self.apply_ws_candle(coin, tf, candle);
                    }
                }
                Msg::WsBook { src, coin, bids, asks, ts } => {
                    let i = src as usize;
                    if coin == self.of_coin && i < 4 && self.of_sources[i].enabled
                        && !bids.is_empty() && !asks.is_empty()
                    {
                        self.of_sources[i].book = Some((bids, asks, ts));
                        self.of_sources[i].last_at = Some(Instant::now());
                        self.of_sources[i].status = 1;
                        self.of_sources[i].note.clear();
                        // Heatmap: sample the merged book at
                        // most every 100ms (900 cols cap).
                        let now = now_ms();
                        let last_ts = self.of_heat.back().map(|c| c.ts).unwrap_or(0);
                        if now - last_ts >= 100 {
                            if let (Some((mb, ma, _)), _) = self.merged_of_book() {
                                if let (Some(bid), Some(ask)) = (mb.first(), ma.first()) {
                                    let bucket = orderflow::heat_bucket((bid.px + ask.px) / 2.0);
                                    self.of_heat.push_back(orderflow::make_heat_col(
                                        now, &mb, &ma, bucket,
                                    ));
                                    while self.of_heat.len() > 900 {
                                        self.of_heat.pop_front();
                                    }
                                }
                            }
                        }
                    }
                }
                Msg::WsTrades { src, coin, trades } => {
                    let i = src as usize;
                    if coin == self.of_coin && i < 4 && self.of_sources[i].enabled {
                        let st = &mut self.of_sources[i];
                        let last_ts = st.trades.back().map(|t| t.ts).unwrap_or(i64::MIN);
                        let mut added = 0u64;
                        let mut out_of_order = false;
                        for t in trades {
                            if t.ts < last_ts {
                                out_of_order = true;
                            }
                            let key = (t.ts, t.px.to_bits(), t.sz.to_bits(), t.buy);
                            if st.seen.insert(key) {
                                st.trades.push_back(t);
                                added += 1;
                            }
                        }
                        if added > 0 {
                            st.trade_count += added;
                            st.last_at = Some(Instant::now());
                            st.status = 1;
                            st.note.clear();
                            if out_of_order {
                                st.trades.make_contiguous().sort_by_key(|t| t.ts);
                            }
                            while st.trades.len() > 15_000 {
                                st.trades.pop_front();
                            }
                            if st.seen.len() > 30_000 {
                                st.seen.clear();
                            }
                        }
                    }
                }
                Msg::OfStatus { src, coin, status, note } => {
                    let i = src as usize;
                    if coin == self.of_coin && i < 4 && self.of_sources[i].enabled {
                        self.of_sources[i].status = status;
                        self.of_sources[i].note = note;
                        // Down: book stays but merged_of_book
                        // flags it STALE / excludes it when a
                        // fresh source exists -- never live.
                    }
                }
                Msg::WsLiq { coin, print } => {
                    if coin == self.of_coin && self.liq_sub.as_deref() == Some(coin.as_str()) {
                        self.liq_prints.push_back(print);
                        while self.liq_prints.len() > 500 {
                            self.liq_prints.pop_front();
                        }
                        self.liq_status = 1;
                        self.liq_note.clear();
                        self.liq_last_at = Some(Instant::now());
                    }
                }
                Msg::LiqStatus { coin, status, note } => {
                    if self.liq_sub.as_deref() == Some(coin.as_str()) {
                        self.liq_status = status;
                        self.liq_note = note;
                        if status == 1 {
                            self.liq_last_at = Some(Instant::now());
                        }
                    }
                }
                Msg::RankHistory(loaded) => {
                    // Async rank-history merge (2.10.49):
                    // loaded snapshots are older than any
                    // sampled since startup; prepend those
                    // not already present, trim to the
                    // keep window, recompute deltas if the
                    // universe is already in.
                    let existing: HashSet<i64> =
                        self.rank_history.iter().map(|(ts, _)| *ts).collect();
                    let mut merged: std::collections::VecDeque<_> = loaded
                        .into_iter()
                        .filter(|(ts, _)| !existing.contains(ts))
                        .collect();
                    let loaded_count = merged.len();
                    merged.append(&mut self.rank_history);
                    self.rank_history = merged;
                    let now = now_ms();
                    while self
                        .rank_history
                        .front()
                        .map(|(ts, _)| now - ts > RANK_HISTORY_KEEP_MS)
                        .unwrap_or(false)
                    {
                        self.rank_history.pop_front();
                    }
                    startup_log(&format!(
                        "rank history merged: {loaded_count} snapshots ({} total)",
                        self.rank_history.len()
                    ));
                    if !self.all_markets.is_empty() {
                        let all = self.all_markets.clone();
                        self.update_rank_history(&all, now);
                    }
                }
                Msg::Smart { address, result } => {
                    self.apply_smart_result(address, result);
                }
                Msg::UpdateCheck(result) => {
                    let too_fast = self.check_started
                        .map(|s| s.elapsed().as_secs_f32() < self.check_min_secs)
                        .unwrap_or(false);
                    if too_fast && matches!(self.update_state, UpdateState::Checking) {
                        self.pending_update = Some(result);
                    } else {
                        self.apply_update_check(result);
                    }
                }
                Msg::UpdateProgress(done, total) => {
                    if let UpdateState::Downloading(_, d, t) = &mut self.update_state {
                        *d = done;
                        *t = total;
                    }
                }
                Msg::UpdateDownloaded(is_exe, version, result) => {
                    self.update_state = match result {
                        Ok(path) if is_exe => UpdateState::ReadyToRestart(version, path),
                        Ok(path) => {
                            // Manual install (2.10.42): open the
                            // folder so the user installs by hand.
                            update::open_folder(&path);
                            UpdateState::ZipDownloaded(path)
                        }
                        Err(e) => UpdateState::Failed(e),
                    };
                }
            }
            // Frame budget (2.10.49): break on elapsed
            // time after any message, not only after 4 --
            // a burst of individually-cheap messages (WS
            // batches + candle arrivals on restart) must
            // not stretch one frame toward the Windows
            // "not responding" threshold. Backlog repaints
            // immediately (frame_prelude), so nothing is
            // delayed beyond a frame.
            if poll_count >= 1 && poll_start.elapsed() > Duration::from_millis(6) {
                self.poll_backlog = true;
                break;
            }
        }
        if !self.wall_complete_logged && self.markets.len() >= WALL_COUNT {
            let range = self.wall_visible_range();
            if !range.is_empty()
                && self.markets[range]
                    .iter()
                    .all(|m| self.candles.get(&m.coin).map(|c| c.len() >= 2).unwrap_or(false))
            {
                self.wall_complete_logged = true;
                startup_log("wall page complete: every visible cell has candles");
            }
        }
        self.pump_candle_queue();
    }

    /// Switch page. Entering Single Chart resets the Dock Loop timer so
    /// leaving the page effectively pauses the carousel (no background
    /// coin jumps, no instant jump on return).
    /// Open the full-market search picker with `query` already in
    /// the box (type-to-search, 2.9.2). The search field requests
    /// focus in ui_picker, so following letters keep typing.
    pub(crate) fn open_search(&mut self, query: String) {
        self.pending_letter = None;
        self.picker_open = Some(Scope::Hl);
        self.picker_watch = false;
        self.header_menu = None;
        self.picker_hover_armed = false;
        self.picker_query = query;
        self.picker_sel = 0;
        self.picker_scroll_to_sel = true;
        self.panel_opened_at = Instant::now();
        self.top48_wanted = true;
    }

    /// Run a lone function letter after its search window expires
    /// (2.9.2): L Wall/List, M mini, P pause, T TF cycle
    /// (Shift+T backwards), G grid cycle (Shift+G backwards,
    /// Wall only). TF/grid also live on toolbar buttons and the
    /// side wheel; arrows never change TF any more.
    pub(crate) fn execute_function_letter(&mut self, ctx: &egui::Context, c: char, shift: bool) {
        match c.to_ascii_lowercase() {
            'l' => self.switch_view(if self.view == View::List {
                View::Wall
            } else {
                View::List
            }),
            'm' => self.toggle_mini(ctx),
            'p' => match self.view {
                View::Wall => {
                    // P toggles wall auto-scroll (2.9.13), same
                    // state as the Wall toggle button, persisted.
                    let on = self.settings.wall_auto_scroll_on(self.effective_grid());
                    self.settings.wall_auto_scroll = Some(!on);
                    self.settings.save(&self.db);
                    self.page_started = Instant::now();
                }
                // Single: no carousel, P does nothing (2.9.38).
                _ => {}
            },
            't' => {
                if self.view != View::Settings {
                    let tf = cycle_tf_wrap(&self.tf, if shift { -1 } else { 1 });
                    self.set_tf(tf);
                }
            }
            'g' => {} // Wall fixed 24/page (2.10.7/2.10.40): G does nothing.
            _ => {}
        }
    }

    /// Settings leave (2.10.23, Yip: changes apply
    /// immediately): no leave-confirmation popup, no scrim.
    /// Kept as the single funnel old call sites used; it now
    /// simply switches to the target page.
    pub(crate) fn open_settings_return_popup(&mut self, target: View) {
        self.settings_return_popup = false;
        self.settings_popup_restore = false;
        self.cheatsheet = false;
        self.pending_letter = None;
        self.focus_zone = None;
        self.switch_view(if target == View::Settings {
            self.settings_return_view
        } else {
            target
        });
    }

    /// Restore-to-entry (2.10.23): edits already applied and
    /// saved the moment they were made; Restore re-applies
    /// the snapshot taken when Settings was entered and
    /// saves that, staying on the page.
    pub(crate) fn confirm_settings_popup(&mut self) {
        self.settings_return_popup = false;
        if self.settings_popup_restore {
            self.settings_popup_restore = false;
            if let Some(backup) = self.settings_backup.clone() {
                self.settings_draft = Some(backup.clone());
                self.settings.apply_page_draft(&backup);
                self.settings.save(&self.db);
                self.saved_at = Some(Instant::now());
            }
        }
    }

    pub(crate) fn switch_view(&mut self, target: View) {
        // Settings (2.10.23): edits apply + save immediately,
        // so leaving is never blocked and never asks -- Tab,
        // F1-F4, Esc-Esc, sidebar, Back all switch directly.
        self.settings_return_popup = false;
        self.settings_popup_restore = false;
        if self.view != target {
            // Remember where Settings was entered from so the
            // hold-Back button returns there (2.9.28).
            if target == View::Settings {
                self.settings_return_view = self.view;
            }
            // Leaving Settings: nothing to revert (2.10.23
            // immediate apply); drop the edit buffer and the
            // entry snapshot so the next visit re-snapshots.
            if target != View::Settings {
                self.settings_backup = None;
                self.settings_draft = None;
            }
            // Wall -> Single (2.10.6): the candle count takes
            // the Wall points value, so clicking a Wall cell
            // (or Enter / right-click Open) lands on Single
            // showing exactly the same window the cell drew.
            // Entering Single from List/Settings keeps the
            // user's own candle count (2.9.3).
            let from_wall = self.view == View::Wall;
            let from_focus = matches!(self.view, View::Focus | View::Data);
            self.view = target;
            // Single -> Wall (2.10.9): reverse of 2.10.6 —
            // however many candles Single shows, Wall points
            // take the same value on the way back.
            if from_focus && target == View::Wall {
                self.set_points(self.chart_view.visible);
            }
            if matches!(target, View::Focus | View::Data) {
                if from_wall {
                    self.chart_view.visible = clamp_points(self.settings.points);
                    self.chart_view.offset = 0;
                }
                self.last_switch = Instant::now();
            }
            if target == View::List {
                // Picker needs the combined Top-48 pool even when
                // the ticker tape itself is switched off.
                self.top48_wanted = true;
                if self.ticker.is_empty() {
                    self.last_meta_at = None;
                    self.request_meta();
                }
            }
        }
    }

    /// Which floating panel is open. Only the coin picker remains
    /// (the ? shortcuts panel was removed in 2.9.2; hold Tab for
    /// the cheatsheet instead).
    pub(crate) fn current_panel(&self) -> Panel {
        if self.picker_open.is_some() {
            Panel::Picker
        } else {
            Panel::None
        }
    }

    pub(crate) fn close_panels(&mut self) {
        self.header_menu = None;
        self.picker_open = None;
        self.picker_watch = false;
        self.picker_query.clear();
        self.panel_opened_at = Instant::now();
    }

    pub(crate) fn export_csv(&mut self) {
        let Some(m) = self.markets.get(self.focus_idx) else { return };
        let coin = m.coin.clone();
        // 1m exports from DB (newest 24h stored, 2.10.46);
        // 3m is memory-only and exports the in-memory window.
        let cs = if db_stores_candle_tf(&self.tf) {
            self.db.load_candles(&coin, &self.tf, 5000)
        } else {
            self.focus_candles
                .get(&coin)
                .or_else(|| self.candles.get(&coin))
                .cloned()
                .unwrap_or_default()
        };
        let fname = format!("{}-{}.csv", coin.replace(':', "-"), self.tf);
        let dir = self.db.path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let path = dir.join(&fname);
        let mut out = String::from("ts,open,high,low,close,volume\n");
        for c in &cs {
            out.push_str(&format!(
                "{},{},{},{},{},{}\n",
                c.ts, c.open, c.high, c.low, c.close, c.volume
            ));
        }
        if std::fs::write(&path, out).is_ok() {
            let texts = i18n::t(self.settings.lang);
            self.status_msg = format!("{} {}", texts.exported, path.display());
        }
    }
}


