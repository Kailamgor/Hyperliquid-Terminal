//! Data layer: meta/candle queueing, pump, prefetch, backfill.
//! Split from main.rs in 2.10.0; behaviour unchanged.

use crate::*;

impl App {
    pub(crate) fn is_live(&self) -> bool {
        // Live = REST meta fresh OR WS trunk data inside
        // 15s (2.10.35); both silent = STALE, honestly.
        let meta_fresh = self.last_meta_ok
            .map(|t| t.elapsed() < Duration::from_secs(self.settings.refresh_secs * 2 + 30))
            .unwrap_or(false);
        meta_fresh || self.ws_trunk_fresh()
    }

    pub(crate) fn ws_trunk_fresh(&self) -> bool {
        self.ws_trunk_live
            && !ws_data_stale(
                self.ws_trunk_last_at
                    .map(|t| now_ms() - t.elapsed().as_millis() as i64),
                now_ms(),
            )
    }

    pub(crate) fn request_meta(&mut self) {
        if self.meta_in_flight {
            return;
        }
        self.meta_in_flight = true;
        self.last_meta_at = Some(Instant::now());
        let tx = self.tx.clone();
        let want_ticker = true; // ticker + per-market Top-48 picker lists
        let (gen, scope) = (self.gen, self.scope);
        std::thread::spawn(move || {
            // One parallel dex pair feeds ranking AND ticker (was 4
            // meta requests: ranking and ticker fetched separately).
            let result = api::fetch_ranking_and_ticker(scope, want_ticker);
            let _ = tx.send(Msg::Meta { gen, scope, result });
        });
    }

    /// Queue wall candles, visible page first. Coins whose in-memory
    /// series is already fresh (newest bar is the current TF bar and
    /// count covers the points) are skipped — DB cache hits must not
    /// refetch on every launch / scope / TF switch.
    pub(crate) fn queue_wall_candles(&mut self) {
        // Visible page first (2.10.40 paging: the pool is
        // the whole ranking, only the 24 on screen queue
        // here; other pages arrive via predictive prefetch
        // / on flip). The focus coin queues too so the
        // header window % stays fed off-page.
        let range = self.wall_visible_range();
        let mut order: Vec<usize> = range.collect();
        if self.focus_idx < self.markets.len() && !order.contains(&self.focus_idx) {
            order.push(self.focus_idx);
        }
        for i in order {
            let Some(m) = self.markets.get(i) else { continue };
            let coin = m.coin.clone();
            if !self.candles.contains_key(&coin) {
                let cs = self.db.load_candles(&coin, &self.tf.clone(), self.settings.points);
                if !cs.is_empty() {
                    self.candles.insert(coin.clone(), cs);
                }
            }
            // REST only seeds/heals (2.10.48): the WS
            // candle lane covers the forming bar + rolls
            // for the visible page, so a covered coin
            // skips the periodic refresh (24x21 weight
            // every bar roll before this, ~8.4/s at 1m
            // TF) and REST returns at most every 10m to
            // heal gaps. Uncovered/short/stale queues
            // exactly as before.
            let (len, last_ts) = self
                .candles
                .get(&coin)
                .map(|cs| (cs.len(), cs.last().map(|c| c.ts)))
                .unwrap_or((0, None));
            let fetched_ago = self
                .candle_fetched_at
                .get(&coin)
                .map(|t| t.elapsed().as_millis() as i64);
            if wall_candle_rest_needed(
                len,
                self.settings.points,
                last_ts,
                &self.tf.clone(),
                now_ms(),
                self.ws_candle_live(&coin),
                fetched_ago,
            ) {
                self.queue_candles(&coin, self.settings.points, false);
            } else if fetched_ago.is_none() {
                // Start the 10m heal clock for a trusted
                // DB cache (2.10.48).
                self.candle_fetched_at.insert(coin.clone(), Instant::now());
            } else if fetched_ago.is_none() {
                // Start the 10m heal clock for a trusted
                // DB cache (2.10.48).
                self.candle_fetched_at.insert(coin.clone(), Instant::now());
            }
        }
    }

    /// List/picker visible rows first (2.10.12): rows the
    /// user actually scrolled to queue immediately (DB cache
    /// first) and join pump priority band 1. Before this,
    /// only the first 24 rows / selection neighbourhood ever
    /// queued, so scrolled-to coins (YZY/YGG/XTEN) showed
    /// a dash forever -- not a queue backlog, never queued.
    pub(crate) fn queue_list_visible(
        &mut self,
        items: &[TickerItem],
        range: std::ops::Range<usize>,
    ) {
        let mut coins = Vec::new();
        for item in items.get(range).unwrap_or(&[]) {
            let coin = item.market.coin.clone();
            if !self.candles.contains_key(&coin) {
                let cs = self.db.load_candles(&coin, &self.tf.clone(), self.settings.points);
                if !cs.is_empty() {
                    self.candles.insert(coin.clone(), cs);
                }
            }
            // Same REST seed/heal rule as the Wall
            // (2.10.48); List rows outside the WS candle
            // set simply have no push cover.
            let (len, last_ts) = self
                .candles
                .get(&coin)
                .map(|cs| (cs.len(), cs.last().map(|c| c.ts)))
                .unwrap_or((0, None));
            let fetched_ago = self
                .candle_fetched_at
                .get(&coin)
                .map(|t| t.elapsed().as_millis() as i64);
            if wall_candle_rest_needed(
                len,
                self.settings.points,
                last_ts,
                &self.tf.clone(),
                now_ms(),
                self.ws_candle_live(&coin),
                fetched_ago,
            ) {
                self.queue_candles(&coin, self.settings.points, false);
            }
            coins.push(coin);
        }
        self.list_visible_coins = coins;
    }

    pub(crate) fn queue_candles(&mut self, coin: &str, points: usize, focus: bool) {
        self.queue_candles_tf(coin, &self.tf.clone(), points, focus, false);
    }

    pub(crate) fn queue_candles_tf(
        &mut self,
        coin: &str,
        tf: &str,
        points: usize,
        focus: bool,
        history: bool,
    ) {
        // Collection policy at the queue trunk (2.10.47):
        // history/background collects tiered by combined
        // rank -- 1m top-48 first (off-screen too), then
        // 5m top-100 (+1d daily focus lookup); #101+ is
        // visible-lane trigger only. 1m window is 180
        // bars wherever it is fetched.
        if history && !db_background_collects_tf(tf) {
            return;
        }
        let points = candle_window_points(tf, points);
        // Incremental fetch (2.9.36): a warm cache only needs
        // the last few bars. Visible lanes check memory first,
        // then SQLite (loading the cached window into memory so
        // the merge on arrival has something to merge into);
        // history checks DB coverage. Cold/short/long-gap stays
        // a full-window fetch.
        let fetch_points = if history {
            let (covered, latest) = self.db.candle_coverage(coin, tf, points * 9 / 10);
            history_fetch_points(
                covered,
                (latest > 0).then_some(latest),
                points,
                tf,
                now_ms(),
            )
        } else if tf == self.tf {
            let have = if focus {
                self.focus_candles.get(coin)
            } else {
                self.candles.get(coin)
            };
            let (len, last) = have
                .map(|cs| (cs.len(), cs.last().map(|c| c.ts)))
                .unwrap_or((0, None));
            if len >= points {
                incremental_fetch_points(len, last, points, tf, now_ms())
            } else {
                let cached = self.db.load_candles(coin, tf, points);
                let (clen, clast) = (cached.len(), cached.last().map(|c| c.ts));
                if clen > len {
                    if focus {
                        self.focus_candles.insert(coin.to_string(), cached);
                    } else {
                        self.candles.insert(coin.to_string(), cached);
                    }
                }
                incremental_fetch_points(clen.max(len), clast.or(last), points, tf, now_ms())
            }
        } else {
            points
        };
        self.queue_candles_fetch(coin, tf, points, fetch_points, focus, history);
    }

    pub(crate) fn queue_candles_fetch(
        &mut self,
        coin: &str,
        tf: &str,
        points: usize,
        fetch_points: usize,
        focus: bool,
        history: bool,
    ) {
        self.queue_candles_fetch_ripple(coin, tf, points, fetch_points, focus, history, false)
    }

    /// Grid Ripple pool 1m fill (2.10.55): last-hour chart
    /// bars for pool coins outside the 1m top-48 background
    /// tier. History lane only (surplus above the reserve,
    /// screen lane never touched, 16 weight/s cap and the
    /// HL-web reserve unchanged); exempt from the rank-tier
    /// prune because the pool itself is the bound (top 100
    /// by 7-day volume). One 60-bar fetch is 21 weight;
    /// warm DB coverage fetches only the stale tail.
    pub(crate) fn queue_ripple_1m_fill(&mut self, coin: &str) {
        let points = 60usize;
        let (covered, latest) = self.db.candle_coverage(coin, "1m", points * 9 / 10);
        let fetch = history_fetch_points(
            covered,
            (latest > 0).then_some(latest),
            points,
            "1m",
            now_ms(),
        );
        self.queue_candles_fetch_ripple(coin, "1m", points, fetch, false, true, true);
    }

    #[allow(clippy::too_many_arguments)]
    fn queue_candles_fetch_ripple(
        &mut self,
        coin: &str,
        tf: &str,
        points: usize,
        fetch_points: usize,
        focus: bool,
        history: bool,
        ripple: bool,
    ) {
        if history && !db_background_collects_tf(tf) {
            return;
        }
        let points = candle_window_points(tf, points);
        let fetch_points = candle_window_points(tf, fetch_points);
        // de-duplicate: same coin+tf+size+purpose never flies twice
        let req = CandleReq {
            coin: coin.to_string(),
            tf: tf.to_string(),
            points,
            fetch_points: fetch_points.clamp(1, points.max(1)),
            focus,
            history,
            ripple,
        };
        if self.candle_in_flight_set.contains(&req.key()) {
            return;
        }
        // Coalesce same coin+TF+window across lanes
        // (2.10.50): the dedup key carries fetch size /
        // focus / history, so a visible 60-point fetch
        // and a background 5m 60-point fetch for the
        // same coin both flew (21 weight twice). Now:
        // history never duplicates a queued/in-flight
        // visible fetch; a visible fetch supersedes a
        // queued history twin (its arrival fills memory
        // + DB, the history twin would only fill DB and
        // leave the cell a skeleton). Focus 300-point
        // vs Wall 60-point are different windows and
        // still both fly -- merging those would starve
        // Single's long window.
        let same_window = |r: &CandleReq| {
            r.coin == req.coin && r.tf == req.tf && r.points == req.points
        };
        if history {
            if self.candle_queue.iter().any(&same_window)
                || self.candle_in_flight_set.iter().any(|k| {
                    k.starts_with(&format!("{}|{}|{}|", req.coin, req.tf, req.points))
                })
            {
                return;
            }
        } else if let Some(pos) = self.history_queue.iter().position(&same_window) {
            let dropped = self.history_queue.remove(pos);
            self.history_queued.remove(&dropped.key());
            self.prefetch_total = self.prefetch_total.saturating_sub(1);
        }
        if history {
            if self.history_queued.insert(req.key()) {
                self.history_queue.push(req);
                self.prefetch_total += 1;
            }
        } else if self.candle_queued.insert(req.key()) {
            self.candle_queue.push(req);
        }
    }

    /// Single history-enqueue path (2.9.48): backfill and
    /// predictive prefetch both come through here — same
    /// freshness check, same incremental fetch sizing, same
    /// dedup/budget/DB-write trunk as visible requests.
    pub(crate) fn queue_history_if_stale(&mut self, coin: &str, tf: &str, pts: usize) {
        // Background DB collection is tiered 1m + 5m
        // (plus the focus-coin 1d daily lookup);
        // predictive targets at any other TF simply do
        // not pre-collect.
        if !db_background_collects_tf(tf) {
            return;
        }
        // Rank tier gate (2.10.47, "全市場 to #48 5m
        // #100 其他觸發再補"): 1m background only for
        // combined-rank top-48, 5m only top-100,
        // watchlist at the top-48 tier; #101+ never
        // enters the history queue -- viewing it
        // (Wall page / List visible / focus / Dock)
        // fetches on the visible lane instead, and
        // that trigger does not enrol it here. Rank
        // is the combined_rank trunk Wall/List print.
        // Universe not loaded yet (rank None) collects
        // nothing until meta lands.
        let rank = self.combined_rank(coin).unwrap_or(0);
        let watched = self.settings.watchlist.iter().any(|w| w == coin);
        if !bg_collects_rank_tf(rank, tf, watched) {
            return;
        }
        let (covered, last_ts) = self.db.candle_coverage(coin, tf, pts * 9 / 10);
        // Young/short-history coins (2.10.1): a coin listed
        // <162d ago can never hold 90% of 4320 1h bars, so
        // coverage stayed false and every launch refetched the
        // full window (92 weight) forever. A full fetch in the
        // last 24h (recorded on completion) proves the API has
        // no more history to give: treat as covered and fetch
        // only the stale gap incrementally.
        let attempted_full = self
            .db
            .get_setting(&format!("hist_full:{coin}:{tf}"))
            .and_then(|v| v.parse::<i64>().ok())
            .map(|at| now_ms() - at < 86_400_000)
            .unwrap_or(false);
        let covered = covered || (attempted_full && last_ts > 0);
        let fresh = covered
            && last_ts > now_ms()
                - history_fresh_window_ms_slow(tf, self.settings.db_slow_mode);
        if !fresh {
            let fetch = history_fetch_points(
                covered,
                (last_ts > 0).then_some(last_ts),
                pts,
                tf,
                now_ms(),
            );
            self.queue_candles_fetch(coin, tf, pts, fetch, false, true);
        }
    }

    /// Background-collection tier sets (2.10.47) from
    /// the combined-rank universe + watchlist:
    /// (1m top-48 set, 5m top-100 set). Empty until
    /// the universe loads -- background collection
    /// never guesses ranks from a scope pool.
    pub(crate) fn bg_tier_coins(&self) -> (Vec<String>, Vec<String>) {
        let ranked: Vec<String> = self
            .all_markets
            .iter()
            .map(|t| t.market.coin.clone())
            .collect();
        bg_collect_sets(&ranked, &self.settings.watchlist)
    }

    /// Drop queued background requests whose coin fell
    /// out of its tier (2.10.47): falling out stops
    /// background increments, including ones already
    /// queued. Stored DB rows stay (prune unchanged);
    /// visible-lane requests are never touched, so a
    /// triggered #101+ fetch on screen still flies.
    /// prefetch_total is wound back for dropped items
    /// so sidebar done/total stays honest.
    pub(crate) fn prune_history_queue_to_tiers(&mut self) {
        if self.history_queue.is_empty() || self.all_markets.is_empty() {
            return;
        }
        let mut dropped = 0usize;
        let mut kept = Vec::with_capacity(self.history_queue.len());
        for req in std::mem::take(&mut self.history_queue) {
            let rank = self.combined_rank(&req.coin).unwrap_or(0);
            let watched =
                self.settings.watchlist.iter().any(|w| w == &req.coin);
            // Grid Ripple 1m fill (2.10.55) is exempt: the
            // pool (7d-volume top 100) is wider than the 1m
            // top-48 background tier; it still rides the
            // surplus history lane only.
            if req.ripple || bg_collects_rank_tf(rank, &req.tf, watched) {
                kept.push(req);
            } else {
                self.history_queued.remove(&req.key());
                dropped += 1;
            }
        }
        self.history_queue = kept;
        self.prefetch_total = self.prefetch_total.saturating_sub(dropped);
    }

    /// DB background collection (2.10.47, Yip: "全市場
    /// to #48 5m #100 其他觸發再補", narrowing the
    /// 2.10.46 full-market collection): queue the
    /// combined-rank top-48 at 1m FIRST (180 bars,
    /// off-screen included, into SQLite), then the
    /// top-100 at 5m behind it; watchlist coins join
    /// both tiers at any rank. #101+ queues nothing
    /// here -- viewing triggers it on the visible
    /// lane. Cold background is ~3,204 weight (~3.8
    /// min at the ~14/s bucket refill inside the
    /// 16/s guarantee) vs ~17,864 full-market in
    /// 2.10.46. Other >=5m TFs fetch on demand when
    /// viewed and cache then; 3m is memory-only.
    /// Fetching stays weight-budgeted (pump, visible
    /// lane first, then 1m tier, then 5m tier),
    /// anything already fresh in DB is skipped, and
    /// sidebar progress is real done/total.
    pub(crate) fn start_backfill(&mut self) {
        if self.backfill_started || self.all_markets.is_empty() {
            return;
        }
        self.backfill_started = true;
        let (one_m, five_m) = self.bg_tier_coins();
        let points = self.settings.points;
        // 1m tier block first: pump band order agrees
        // (visible, then 1m history, then 5m history).
        for coin in &one_m {
            self.queue_history_if_stale(
                coin,
                DB_BACKGROUND_1M_TF,
                ONE_MINUTE_VISIBLE_POINTS,
            );
        }
        self.last_1m_collect_at = Some(Instant::now());
        for coin in &five_m {
            self.queue_history_if_stale(coin, DB_BACKGROUND_TF, points);
        }
        startup_log(&format!(
            "backfill queued: 1m tier {} coins, 5m tier {} coins, history queue {}",
            one_m.len(),
            five_m.len(),
            self.history_queue.len()
        ));
    }

    /// Predictive DB prefetch (2.9.4) + periodic tiered
    /// re-collection (2.10.47): guess the user's next
    /// moves and warm the SQLite cache, and re-scan
    /// the tier sets at most every 5 minutes so stale
    /// (>30m) top-48 1m / top-100 5m re-queues
    /// incrementally (~1.7 weight/sec sustained,
    /// inside the 16/s cap) and rank risers enrol.
    /// History queue only, weight-budgeted; dispatch
    /// order is visible lane, then 1m tier, then 5m
    /// tier. Targets: focus-coin neighbours (±2),
    /// focus coin on adjacent TFs, next Wall page,
    /// List rows below the cursor, watchlist — the
    /// rank tier gate in queue_history_if_stale keeps
    /// #101+ predictive targets out of the background
    /// (they fetch when actually viewed instead), and
    /// other TFs fetch on demand. Fresh DB rows are
    /// skipped.
    pub(crate) fn queue_predictive_prefetch(&mut self) {
        if self.all_markets.is_empty() && self.markets.is_empty() {
            return;
        }
        // Drop anything that fell out of its tier since
        // it queued, then reprioritise: 1m tier first,
        // then 5m tier near the focus coin (focus +-150
        // in the full ranking), then the rest.
        self.prune_history_queue_to_tiers();
        {
            let focus_coin = self.pinned_focus_coin.clone()
                .or_else(|| self.markets.get(self.focus_idx).map(|m| m.coin.clone()));
            if let Some(fc) = &focus_coin {
                if let Some(fi) = self.all_markets.iter()
                    .position(|t| &t.market.coin == fc)
                {
                    let near: std::collections::HashSet<&str> = self.all_markets
                        .iter().enumerate()
                        .filter(|(i, _)| (*i as i64 - fi as i64).abs() <= 150)
                        .map(|(_, t)| t.market.coin.as_str())
                        .collect();
                    self.history_queue.sort_by_key(|r| {
                        (
                            history_lane_band(&r.tf),
                            !(r.tf == DB_BACKGROUND_TF
                                && near.contains(r.coin.as_str())),
                        )
                    });
                }
            }
        }
        let points = self.settings.points;
        let tf = self.tf.clone();
        let mut targets: Vec<(String, String, usize)> = Vec::new();
        let focus_coin = self.pinned_focus_coin.clone()
            .or_else(|| self.markets.get(self.focus_idx).map(|m| m.coin.clone()));
        // Neighbours of the focus coin in the full ranking.
        if let Some(fc) = &focus_coin {
            if let Some(i) = self.all_markets.iter().position(|t| &t.market.coin == fc) {
                for d in [-2i32, -1, 1, 2] {
                    let j = i as i32 + d;
                    if j >= 0 {
                        if let Some(t) = self.all_markets.get(j as usize) {
                            targets.push((t.market.coin.clone(), tf.clone(), chart::FOCUS_CANDLES));
                        }
                    }
                }
            }
            // Adjacent TFs for the focus coin (T / Shift+T).
            if let Some(i) = TIMEFRAMES.iter().position(|t| *t == tf) {
                for d in [-1i32, 1] {
                    let j = i as i32 + d;
                    if j >= 0 {
                        if let Some(ntf) = TIMEFRAMES.get(j as usize) {
                            targets.push((fc.clone(), ntf.to_string(), chart::FOCUS_CANDLES));
                        }
                    }
                }
            }
        }
        // Next Wall page (2.10.40 paging lands there).
        let pool = self.markets.len();
        if pool > 0 {
            let pages = wall_page_count(pool);
            if pages > 1 {
                let next = (self.grid_page + 1) % pages;
                for i in wall_page_range(next, pool) {
                    if let Some(m) = self.markets.get(i) {
                        targets.push((m.coin.clone(), tf.clone(), points));
                    }
                }
            }
        }
        // List rows just below the cursor (scrolling down).
        let list = &self.top48_lists[self.top48_scope.index()];
        for t in list.iter().skip(self.list_sel).take(16) {
            targets.push((t.market.coin.clone(), tf.clone(), points));
        }
        // Watchlist (4 key / mini cycling pool).
        for coin in self.settings.watchlist.clone() {
            targets.push((coin, tf.clone(), points));
        }
        for (coin, t, pts) in targets {
            self.queue_history_if_stale(&coin, &t, pts);
        }
        // Periodic tiered re-collection (2.10.47):
        // scan at most every 5 minutes; queue_history_
        // if_stale only re-queues tier coins whose
        // stored series is >30m old, incrementally.
        // Recomputing the sets from live ranks enrols
        // risers into top-48/top-100 automatically;
        // fallers were pruned from the queue above and
        // simply stop re-queueing (stored rows stay).
        // Dedup makes overlapping scans harmless.
        let scan_due = self
            .last_1m_collect_at
            .map(|t| {
                t.elapsed()
                    >= Duration::from_secs(
                        db_slow_params(self.settings.db_slow_mode).tier_rescan_secs,
                    )
            })
            .unwrap_or(true);
        if scan_due && !self.all_markets.is_empty() {
            self.last_1m_collect_at = Some(Instant::now());
            let (one_m, five_m) = self.bg_tier_coins();
            for coin in &one_m {
                self.queue_history_if_stale(
                    coin,
                    DB_BACKGROUND_1M_TF,
                    ONE_MINUTE_VISIBLE_POINTS,
                );
            }
            for coin in &five_m {
                self.queue_history_if_stale(coin, DB_BACKGROUND_TF, points);
            }
        }
    }

    /// Candle mode on demand: fetch the long window for
    /// the focus coin (300 bars; 1m is 180 bars,
    /// DB-backed). Focus is a viewing trigger: any
    /// rank fetches here on the visible lane (2.10.47),
    /// without enrolling in background collection.
    pub(crate) fn ensure_focus_candles(&mut self, coin: &str) {
        let want = candle_window_points(&self.tf, chart::FOCUS_CANDLES);
        let fresh = self
            .focus_fetched_at
            .get(coin)
            .map(|t| t.elapsed() < Duration::from_secs(60))
            .unwrap_or(false);
        let have = self.focus_candles.get(coin).map(|c| c.len()).unwrap_or(0);
        if fresh && have >= want {
            return;
        }
        // DB cache first (instant; 1m loads hit the
        // off-screen collection), fetch if short/stale.
        if have < want {
            let cs = self.db.load_candles(coin, &self.tf.clone(), want);
            if cs.len() > have {
                self.focus_candles.insert(coin.to_string(), cs);
            }
        }
        let attempted_recently = self
            .focus_attempt_at
            .get(coin)
            .map(|t| t.elapsed() < Duration::from_secs(30))
            .unwrap_or(false);
        if attempted_recently {
            return;
        }
        self.focus_attempt_at.insert(coin.to_string(), Instant::now());
        let texts = i18n::t(self.settings.lang);
        self.status_msg = format!(
            "{} {} {}×{}…",
            texts.fetching_candles, coin, want, self.tf
        );
        self.queue_candles(coin, want, true);
    }

    pub(crate) fn pump_candle_queue(&mut self) {
        // Refill the weight token budget (2.9.36) even during
        // cooldown, so recovery pacing reflects elapsed time.
        {
            let now = Instant::now();
            let elapsed = now.duration_since(self.rate_tokens_at).as_secs_f64();
            self.rate_tokens_at = now;
            let refill = candle_budget_refill_per_sec(self.settings.refresh_secs);
            self.rate_tokens =
                (self.rate_tokens + elapsed * refill).min(CANDLE_BUDGET_CAPACITY);
        }
        // Global 429 cooldown (2.9.7): dispatch nothing until it
        // expires — visible or prefetch alike.
        if let Some(until) = self.rate_cooldown_until {
            if Instant::now() < until {
                return;
            }
            self.rate_cooldown_until = None;
        }
        // Current screen first (2.9.7): re-sort the visible queue
        // every pump so whatever is loading on screen right now
        // (focus coin, visible Wall page) jumps ahead of pool /
        // list / stale-TF leftovers. Stable sort keeps FIFO
        // inside each priority band.
        if self.candle_queue.len() > 1 {
            let range = self.wall_visible_range();
            let mut visible: Vec<String> = range
                .filter_map(|i| self.markets.get(i).map(|m| m.coin.clone()))
                .collect();
            // List/picker rows on screen share band 1 (2.10.12).
            visible.extend(self.list_visible_coins.iter().cloned());
            // Band 2 = the visible page itself (the pool is
            // the whole ranking since 2.10.40; off-page coins
            // are prefetch, not wall batch).
            let pool: Vec<String> = visible.clone();
            let cur_tf = self.tf.clone();
            self.candle_queue.sort_by_key(|r| {
                candle_priority(r.focus, &r.coin, &r.tf, &cur_tf, &visible, &pool)
            });
        }
        // Start credit (2.10.48): spacing as a rate.
        // The old gate reset on every dispatch and the
        // pump runs once per frame, so visible starts
        // were one per frame (~50ms at 60fps, 60ms on
        // the queue wakeup) -- 24 starts took 1.2-1.44s
        // before the last cell even began, whatever
        // the 35ms spacing said. Credit earned since
        // the last start is spent in one pump round:
        // 12ms spacing puts 24 starts in ~0.28s of
        // schedule, two round-trip waves at 12-wide.
        let mut visible_credit = match self.last_visible_start {
            None => VISIBLE_CANDLE_CONCURRENCY,
            Some(t) => dispatch_start_allowance(
                t.elapsed().as_millis() as u64,
                VISIBLE_CANDLE_START_MS,
                VISIBLE_CANDLE_CONCURRENCY,
            ),
        };
        // DB slow mode (2.10.60): background starts
        // stretch 150ms/3-wide -> 5s/1-wide and the
        // reserve rises 336 -> 448, read fresh every
        // pump so the toggle applies (and un-applies)
        // in the same frame. Visible credit above is
        // deliberately not parameterised: screen pace
        // never slows.
        let slow = db_slow_params(self.settings.db_slow_mode);
        let mut history_credit = match self.last_history_start {
            None => slow.history_concurrency,
            Some(t) => dispatch_start_allowance(
                t.elapsed().as_millis() as u64,
                slow.history_start_ms,
                slow.history_concurrency,
            ),
        };
        loop {
            // Concurrency (2.9.36, weight-budgeted):
            // visible 12-wide, history 3-wide at 150ms
            // spacing. Shared-IP guarantee (2.10.45,
            // "排隊到16"): every lane queues under 16
            // weight/sec total, leaving 240/min for HL
            // web/app on the same PC. Priority inside
            // that cap (2.10.48 first-page absolute):
            // the visible lane dispatches first and
            // background history does not dispatch at
            // all while visible work is queued (it used
            // to yield only per-round and still ate 3
            // of 12 slots + the overdraft between
            // visible starts); history tiers spend only
            // surplus above the 336 reserve, so reserve
            // + overdraft = one full Wall page burst is
            // always intact. Sustained spend cannot
            // pass 16/s: refill + deficit floor are
            // unchanged.
            // Head-of-line (2.10.1): the queue is TF-major, so
            // a 1h block (92 weight each) at the head blocked
            // every cheap 21-weight item behind it while tokens
            // rebuilt. Dispatch the first affordable item;
            // expensive items still go once tokens cover them
            // and nothing cheaper is queued ahead.
            // Background bands in order (2.10.47): 1m
            // top-48 history first, then 5m top-100,
            // then other history, wherever each sits in
            // the queue (a 429-requeued 5m at the front
            // cannot jump a queued 1m). First affordable
            // request inside the best band wins.
            let history_idx = (0..=2u8).find_map(|band| {
                self.history_queue.iter().position(|r| {
                    history_lane_band(&r.tf) == band
                        && history_dispatch_affordable_reserve(
                            &r.tf,
                            self.rate_tokens,
                            candle_request_weight(r.fetch_points),
                            slow.history_reserve,
                        )
                })
            });
            // First dispatchable visible request under the
            // 16/s guarantee (1m included, same overdraft
            // terms). A parked head never blocks others.
            let visible_idx = self.candle_queue.iter().position(|r| {
                visible_dispatch_affordable(
                    &r.tf,
                    self.rate_tokens,
                    candle_request_weight(r.fetch_points),
                )
            });
            let can_visible = visible_idx.is_some()
                && visible_credit > 0
                && self.visible_in_flight < VISIBLE_CANDLE_CONCURRENCY
                && self.candle_in_flight < TOTAL_CANDLE_CONCURRENCY;
            // Absolute visible priority (2.10.48):
            // background never takes a slot or a token
            // while screen work is queued. The visible
            // queue drains in seconds and WS push keeps
            // it empty in steady state, so background
            // tiers still progress between screen loads.
            let can_history = history_idx.is_some()
                && history_credit > 0
                && self.candle_queue.is_empty()
                && self.history_in_flight < slow.history_concurrency
                && self.candle_in_flight < TOTAL_CANDLE_CONCURRENCY;
            let req = if can_visible {
                let req = self.candle_queue.remove(visible_idx.unwrap());
                self.candle_queued.remove(&req.key());
                self.last_visible_start = Some(Instant::now());
                visible_credit -= 1;
                self.visible_in_flight += 1;
                req
            } else if can_history {
                let req = self.history_queue.remove(history_idx.unwrap());
                self.history_queued.remove(&req.key());
                self.last_history_start = Some(Instant::now());
                history_credit -= 1;
                self.history_in_flight += 1;
                req
            } else {
                break;
            };
            self.rate_tokens = (self.rate_tokens
                - candle_request_weight(req.fetch_points))
            .max(CANDLE_BUDGET_DEFICIT_FLOOR);
            self.candle_in_flight_set.insert(req.key());
            self.candle_in_flight += 1;
            let tx = self.tx.clone();
            let gen = self.gen;
            std::thread::spawn(move || {
                let result = api::fetch_candles(&req.coin, &req.tf, req.fetch_points);
                let _ = tx.send(Msg::Candles {
                    gen,
                    coin: req.coin,
                    tf: req.tf,
                    points: req.points,
                    fetch_points: req.fetch_points,
                    focus: req.focus,
                    history: req.history,
                    ripple: req.ripple,
                    result,
                });
            });
        }
    }

    pub(crate) fn request_daily(&mut self, coin: &str) {
        if self.daily_hl.contains_key(coin) || self.daily_pending.contains(coin) {
            return;
        }
        // DB first (same trunk): a fresh 1d series already in
        // SQLite answers without any network request.
        let cached = self.db.load_candles(coin, "1d", 2);
        if let Some(last) = cached.last() {
            if last.ts > now_ms() - tf_millis("1d") * 2 {
                self.daily_hl.insert(coin.to_string(), (last.high, last.low));
                return;
            }
        }
        // Otherwise ride the unified history queue (budget,
        // dedup, DB write); result lands via Msg::Candles.
        self.daily_pending.insert(coin.to_string());
        let pts = api::history_points("1d");
        self.queue_history_if_stale(coin, "1d", pts);
    }

    /// Switch timeframe (toolbar buttons, ‹ ›, Q–I, Wall ←/→).
    pub(crate) fn set_tf(&mut self, tf: &str) {
        if self.tf != tf {
            self.tf = tf.to_string();
            // TF change keeps the browse page (2.10.40);
            // only a scope/pool change resets to page 1.
            let page = self.grid_page;
            self.on_scope_or_tf_changed();
            self.grid_page = wall_page_clamp(page, self.markets.len());
            self.queue_wall_candles();
        }
    }

    /// Jump wall points to a preset tier (60/90/180;
    /// toolbar ▲▼, settings presets): slice from DB cache when it
    /// already holds enough, refetch only the short ones.
    pub(crate) fn set_points(&mut self, points: usize) {
        let points = clamp_points(points);
        if self.settings.points == points {
            return;
        }
        self.settings.points = points;
        self.settings.save(&self.db);
        self.points_fetch_due = None;
        // Points change keeps the browse page (2.10.40).
        self.apply_points_fetch();
    }

    /// Wheel adjust on the Wall page: reversed, 10 points per notch (2.9.7),
    /// clamped 60..=180. The value (and window label) updates
    /// instantly — decreasing slices the loaded series, increasing
    /// shows what is loaded — while the candle fetch is debounced
    /// until scrolling settles, so a fast scroll never fires a
    /// 24-coin request per notch.
    pub(crate) fn wheel_set_points(&mut self, points: usize) {
        let points = clamp_points(points);
        if self.settings.points == points {
            return;
        }
        self.settings.points = points;
        self.db.set_setting("points", &points.to_string());
        let range = self.wall_visible_range();
        let need_more = self.markets[range]
            .iter()
            .any(|m| self.candles.get(&m.coin).map(|c| c.len()).unwrap_or(0) < points);
        self.points_fetch_due = if need_more {
            Some(Instant::now() + Duration::from_millis(350))
        } else {
            None
        };
    }

    /// Load DB cache for the current points value and queue fetches
    /// for coins still short.
    pub(crate) fn apply_points_fetch(&mut self) {
        let points = self.settings.points;
        self.gen += 1;
        self.candle_fetched_at.clear();
        let range = self.wall_visible_range();
        let coins: Vec<String> = self.markets[range].iter().map(|m| m.coin.clone()).collect();
        let cached = self.db.load_candles_batch(&coins, &self.tf.clone(), points);
        for (coin, cs) in cached {
            if cs.len() >= points {
                self.candles.insert(coin, cs);
            }
        }
        self.queue_wall_candles();
    }

    /// Open a coin's K-line (candle) Single Chart from the Top-48
    /// picker or the ticker tape. The coin may sit outside the
    /// current scope pool: it is pinned so meta refreshes keep
    /// showing it, and the Dock Loop pauses so it stays put.
    pub(crate) fn open_coin_candle(&mut self, coin: String) {
        self.pinned_focus_coin = Some(coin.clone());
        if self.markets.iter().any(|m| m.coin == coin)
            || self.ticker.iter().any(|t| t.market.coin == coin)
            || self
                .top48_lists
                .iter()
                .any(|l| l.iter().any(|t| t.market.coin == coin))
            || self.all_markets.iter().any(|t| t.market.coin == coin)
        {
            self.apply_pinned_focus();
            self.switch_view(View::Focus);
            self.chart_view.offset = 0; // keep user candle count (2.9.3)
        } else {
            // Not loaded yet: resolve when the next ranking lands.
            self.pending_focus_coin = Some(coin);
            self.last_meta_at = None;
            self.request_meta();
        }
    }

    // Rows currently visible in the picker: empty search = the
    // market's Top-48 in the chosen sort order; typing searches
    // the FULL universe across both dexes (2.7), relevance-ranked
    // (exact > prefix > substring, volume inside a tier) unless a
    // non-volume sort is chosen. Capped at 50 rows + total count.
}

