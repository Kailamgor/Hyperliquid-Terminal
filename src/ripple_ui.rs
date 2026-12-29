//! Grid Ripple page (2.10.51, Yip: 加一個tab / grid
//! ripple / tab 2 / 和wall一樣配置 / 指出5m 15m 1h 4h
//! 變化的排序 / 作為尋找波動交易機會的 / 主要都是最近
//! 7日vol頭100 / 也根據3scope篩選).
//!
//! Wall-configured: same universal header (coin / market /
//! TF / points, one button per function), same scope/TF/
//! points trunk, same cell language (radius 8, #rank before
//! the coin, price / 24h% / vol $ + share), 24 cells a page
//! with the Wall pager, click selects, double-click opens
//! Single, hover is pure preview, same right-click menu,
//! selection frame idles out like the Wall.
//!
//! What is different is the pool and the signal: the top
//! 100 by trailing-7-day volume inside the current scope
//! (HL / Crypto / xyz / watchlist), each cell pointing out
//! its 5m/15m/1h/4h change and that change's amplitude
//! rank inside the pool, a volatility score, multi-horizon
//! resonance marks, ripple rings from the strongest cell
//! on the page, and a 5-second volatility-weighted raffle
//! event card explaining why the drawn coin is worth a
//! look. Uncalibrated indicator only -- not investment
//! advice, never an order, Long/Short wording only.
//!
//! Data: zero extra REST for the page itself. 7-day volume
//! and horizon reference closes come from the DB 5m trunk
//! on a background thread; live marks come from the same
//! meta/WS trunk as every other page. Coins whose DB
//! history is short are labelled (partial coverage / 24h
//! estimate) and queued for surplus-only history fill
//! under the existing 16 weight/s budget -- the screen
//! lane and the HL-web reserve are never touched.

use crate::*;
use std::sync::mpsc::channel;

/// One pool row as loaded by the background DB job: the
/// market snapshot at load time (live marks overlay it
/// each frame), its 7-day volume evidence + score, and
/// the reference close per horizon (None = no DB history
/// there yet, printed as an honest dash).
#[derive(Clone)]
pub(crate) struct RippleRow {
    pub(crate) item: TickerItem,
    pub(crate) vol7: Vol7,
    pub(crate) score: f64,
    pub(crate) refs: [Option<f64>; 4],
}

/// Per-frame computed cell data (live mark applied).
pub(crate) struct RippleCell {
    pub(crate) market: Market,
    pub(crate) changes: [Option<f64>; 4],
    pub(crate) ranks: [Option<usize>; 4],
    pub(crate) volatility: Option<f64>,
    pub(crate) resonance: Option<bool>,
    pub(crate) direction: RippleDir,
    pub(crate) dir_basis: Option<usize>,
}

pub(crate) fn ripple_sort_label(sort: RippleSort, zh: bool) -> String {
    match sort {
        RippleSort::Volatility => {
            if zh { "波動".to_string() } else { "Volatility".to_string() }
        }
        RippleSort::Vol7d => {
            if zh { "7日量".to_string() } else { "7d volume".to_string() }
        }
        RippleSort::Vol24h => {
            if zh { "24h量".to_string() } else { "24h volume".to_string() }
        }
        RippleSort::Horizon(h) => {
            let label = ["5m", "15m", "1h", "4h"][h];
            if zh {
                format!("{label}變化")
            } else {
                format!("{label} change")
            }
        }
    }
}

fn horizon_label(h: usize) -> &'static str {
    ["5m", "15m", "1h", "4h"][h]
}

/// Horizon % with adaptive precision: two decimals under
/// 1% (where the second decimal is the signal), one above.
fn fmt_horizon_pct(v: f64) -> String {
    if v.abs() < 1.0 {
        format!("{v:+.2}%")
    } else {
        format!("{v:+.1}%")
    }
}

impl App {
    /// Scope/watch key the loaded pool belongs to; a scope
    /// switch changes it and triggers a reload, so the
    /// grid never shows one scope's pool under another
    /// scope's header.
    pub(crate) fn ripple_key(&self) -> String {
        let (scope, watch) = ripple_effective_scope(self.scope, self.wall_watch);
        format!(
            "{}|{}|{}",
            scope.key(),
            watch,
            self.settings.watchlist.join(",")
        )
    }

    /// Live per-cell snapshot: marks from the all_markets
    /// trunk (same numbers the Wall/header print), changes
    /// vs the loaded reference closes, amplitude ranks and
    /// volatility across the whole pool.
    pub(crate) fn ripple_snapshot(&self) -> Vec<RippleCell> {
        let live: HashMap<&str, &Market> = self
            .all_markets
            .iter()
            .map(|t| (t.market.coin.as_str(), &t.market))
            .collect();
        let mut cells: Vec<RippleCell> = self
            .ripple_rows
            .iter()
            .map(|row| {
                let market = live
                    .get(row.item.market.coin.as_str())
                    .map(|m| (*m).clone())
                    .unwrap_or_else(|| row.item.market.clone());
                let mut changes = [None; 4];
                for h in 0..4 {
                    // DB 5m reference first; fall back to
                    // candles already in memory (Wall/Single
                    // trunk) so a fresh DB still shows
                    // horizons for coins already loaded.
                    // Zero extra REST either way.
                    let reference = row.refs[h].or_else(|| {
                        self.candles.get(&market.coin).and_then(|cs| {
                            let bars: Vec<(i64, f64)> =
                                cs.iter().map(|c| (c.ts, c.close)).collect();
                            ripple_ref_from_candles(
                                &bars,
                                now_ms(),
                                RIPPLE_HORIZONS_MIN[h],
                            )
                        })
                    });
                    changes[h] = ripple_change_pct(market.price, reference);
                }
                let volatility = ripple_volatility(&changes);
                let resonance = ripple_resonance(&changes);
                let (direction, dir_basis) =
                    ripple_direction(&changes, market.change_24h_pct());
                RippleCell {
                    market,
                    changes,
                    ranks: [None; 4],
                    volatility,
                    resonance,
                    direction,
                    dir_basis,
                }
            })
            .collect();
        for h in 0..4 {
            let col: Vec<Option<f64>> = cells.iter().map(|c| c.changes[h]).collect();
            let ranks = ripple_amplitude_ranks(&col);
            for (cell, rank) in cells.iter_mut().zip(ranks) {
                cell.ranks[h] = rank;
            }
        }
        cells
    }

    pub(crate) fn ripple_display(&self, cells: &[RippleCell]) -> Vec<usize> {
        let vol7: Vec<f64> = self.ripple_rows.iter().map(|r| r.score).collect();
        let day: Vec<f64> = cells.iter().map(|c| c.market.day_volume).collect();
        let changes: Vec<[Option<f64>; 4]> = cells.iter().map(|c| c.changes).collect();
        let vol: Vec<Option<f64>> = cells.iter().map(|c| c.volatility).collect();
        ripple_display_order(cells.len(), self.ripple_sort, &vol7, &day, &changes, &vol)
    }

    /// Background pool load: 7-day volume aggregate + pool
    /// pick + horizon reference closes, all from the DB 5m
    /// trunk on its own connection. The UI thread never
    /// runs the aggregate and never waits on it.
    fn spawn_ripple_load(&mut self, key: String) {
        let (tx, rx) = channel::<(String, Vec<RippleRow>)>();
        self.ripple_rx = Some(rx);
        self.ripple_loading = true;
        let all = if self.all_markets.is_empty() {
            self.markets
                .iter()
                .enumerate()
                .map(|(i, m)| TickerItem {
                    market: m.clone(),
                    source: if m.is_xyz() { Scope::Xyz } else { Scope::Crypto },
                    rank: i + 1,
                })
                .collect::<Vec<_>>()
        } else {
            self.all_markets.clone()
        };
        let (scope, watch) = ripple_effective_scope(self.scope, self.wall_watch);
        let watchlist = self.settings.watchlist.clone();
        let db_path = self.db.path.clone();
        std::thread::spawn(move || {
            let rows = (|| -> Vec<RippleRow> {
                let Ok(mut db) = Db::open(db_path) else {
                    return Vec::new();
                };
                let now = now_ms();
                let vol7 = db.vol7_from_5m(now);
                let pool = ripple_pool(&all, &vol7, scope, watch, &watchlist);
                let coins: Vec<String> =
                    pool.iter().map(|r| r.0.market.coin.clone()).collect();
                // 60 x 5m bars cover the 4h reference with
                // room for the tolerance check.
                let batch = db.load_candles_batch(&coins, "5m", 60);
                pool.into_iter()
                    .map(|(item, v, score)| {
                        let empty: Vec<Candle> = Vec::new();
                        let cs = batch.get(&item.market.coin).unwrap_or(&empty);
                        let mut refs = [None; 4];
                        for h in 0..4 {
                            refs[h] = ripple_ref_close(cs, now, RIPPLE_HORIZONS_MIN[h]);
                        }
                        RippleRow { item, vol7: v, score, refs }
                    })
                    .collect()
            })();
            let _ = tx.send((key, rows));
        });
    }

    /// Synthetic preview seed (env-gated, shots only):
    /// HLTERMINAL_RIPPLE_SEED=1 builds deterministic rows
    /// from whatever universe is loaded so the page can be
    /// photographed offline. Labelled synthetic in reports;
    /// never persisted, never live data.
    fn seed_ripple_synthetic(&mut self) -> bool {
        if env_override("RIPPLE_SEED").as_deref() != Some("1") {
            return false;
        }
        if self.ripple_loaded_key == "synthetic" {
            return true;
        }
        let all = if self.all_markets.is_empty() {
            self.markets
                .iter()
                .enumerate()
                .map(|(i, m)| TickerItem {
                    market: m.clone(),
                    source: if m.is_xyz() { Scope::Xyz } else { Scope::Crypto },
                    rank: i + 1,
                })
                .collect::<Vec<_>>()
        } else {
            self.all_markets.clone()
        };
        if all.is_empty() {
            return false;
        }
        let vol7: HashMap<String, Vol7> = all
            .iter()
            .map(|t| {
                (
                    t.market.coin.clone(),
                    Vol7 {
                        measured_usd: t.market.day_volume * 6.8,
                        coverage_days: 7.0,
                    },
                )
            })
            .collect();
        let (eff_scope, eff_watch) =
            ripple_effective_scope(self.scope, self.wall_watch);
        let pool = ripple_pool(
            &all,
            &vol7,
            eff_scope,
            eff_watch,
            &self.settings.watchlist,
        );
        self.ripple_rows = pool
            .into_iter()
            .enumerate()
            .map(|(i, (item, v, score))| {
                // Deterministic pseudo-moves: a few strong
                // resonant movers, most quiet, some mixed.
                let f = i as f64;
                let base = ((f * 0.618_034).fract() - 0.5) * 2.0;
                let amp = if i % 17 == 3 {
                    4.4
                } else if i % 7 == 2 {
                    1.6
                } else {
                    0.5
                };
                let mut changes = [
                    base * amp * 0.35,
                    base * amp * 0.6,
                    base * amp,
                    base * amp * 1.7,
                ];
                // Most seed coins are mixed-direction; only
                // every fifth resonates, like a real pool.
                if i % 5 != 0 {
                    for h in 0..4 {
                        if (i + h) % 3 == 0 {
                            changes[h] *= -0.6;
                        }
                    }
                }
                let mut refs = [None; 4];
                for h in 0..4 {
                    // A couple of honest dashes in the seed.
                    if !(i % 23 == 5 && h == 3) {
                        refs[h] = Some(item.market.price / (1.0 + changes[h] / 100.0));
                    }
                }
                RippleRow { item, vol7: v, score, refs }
            })
            .collect();
        self.ripple_loaded_key = "synthetic".to_string();
        self.ripple_loading = false;
        self.ripple_refresh_at = Some(Instant::now() + Duration::from_secs(3600));
        true
    }

    fn poll_ripple_load(&mut self) {
        let key = self.ripple_key();
        if let Some(rx) = &self.ripple_rx {
            if let Ok((done_key, rows)) = rx.try_recv() {
                self.ripple_loading = false;
                self.ripple_rx = None;
                if done_key == key {
                    self.ripple_rows = rows;
                    self.ripple_loaded_key = key.clone();
                    self.ripple_refresh_at =
                        Some(Instant::now() + Duration::from_secs(60));
                    self.ripple_cursor =
                        self.ripple_cursor.min(self.ripple_rows.len().saturating_sub(1));
                    if let Some((coin, _)) = &self.ripple_raffle {
                        if !self.ripple_rows.iter().any(|r| &r.item.market.coin == coin) {
                            self.ripple_raffle = None;
                        }
                    }
                    // Surplus-only fill for short DB history
                    // (history lane: reserve-protected, never
                    // the screen lane, deduped by the queue
                    // trunk). The next 60s reload picks the
                    // filled bars up.
                    let missing: Vec<String> = self
                        .ripple_rows
                        .iter()
                        .filter(|r| {
                            r.vol7.coverage_days < 6.5 || r.refs.iter().any(|x| x.is_none())
                        })
                        .map(|r| r.item.market.coin.clone())
                        .collect();
                    for coin in missing {
                        self.queue_candles_tf(&coin, "5m", 60, false, true);
                    }
                }
            }
        }
        if self.seed_ripple_synthetic() {
            return;
        }
        if !self.ripple_loading
            && (self.ripple_loaded_key != key
                || self
                    .ripple_refresh_at
                    .map(|t| Instant::now() >= t)
                    .unwrap_or(true))
            && (!self.all_markets.is_empty() || !self.markets.is_empty())
        {
            if self.ripple_loaded_key != key {
                // Scope changed: the old pool is the wrong
                // scope's answer -- clear rather than show
                // it under the new header while loading.
                self.ripple_rows.clear();
                self.ripple_raffle = None;
                self.ripple_page = 0;
                self.ripple_cursor = 0;
            }
            self.spawn_ripple_load(key);
        }
    }

    pub(crate) fn ui_ripple(&mut self, ui: &mut egui::Ui, pal: &theme::Palette, texts: &i18n::T) {
        let zh = self.settings.lang == Lang::Zh;
        self.poll_ripple_load();
        // Wheel over the grid adjusts points, exactly like
        // the Wall (same state, same direction, clamp
        // 60-180); paging is PgUp/PgDn + the pager strip.
        let avail_rect = ui.available_rect_before_wrap();
        let pointer_over = ui
            .ctx()
            .input(|i| i.pointer.hover_pos())
            .map(|p| avail_rect.contains(p))
            .unwrap_or(false);
        if pointer_over {
            let mouse_input = ui.ctx().input(|i| {
                i.pointer.delta() != egui::Vec2::ZERO
                    || i.pointer.any_pressed()
                    || i.raw_scroll_delta.x.abs() > 0.01
                    || i.raw_scroll_delta.y.abs() > 0.01
            });
            if mouse_input {
                self.wall_mouse_input_at = Some(Instant::now());
            }
            let smooth_y = ui.ctx().input(|i| i.smooth_scroll_delta.y);
            if smooth_y != 0.0 {
                self.wheel_accum_px += smooth_y;
                let (points, remainder) =
                    wall_wheel_points(self.settings.points, self.wheel_accum_px);
                self.wheel_accum_px = remainder;
                self.wheel_set_points(points);
                ui.ctx().request_repaint();
            }
        }

        let cells = self.ripple_snapshot();
        let order = self.ripple_display(&cells);
        let pool_len = cells.len();
        let pages = wall_page_count(pool_len);
        self.ripple_page = wall_page_clamp(self.ripple_page, pool_len);
        let range = wall_page_range(self.ripple_page, pool_len);
        let vol_total = self.vol_total();

        // Raffle: every 5s while the page is on screen,
        // volatility-weighted over the whole pool. The
        // card states the weighting; quiet coins keep a
        // base weight so the draw is not just the top mover
        // on repeat.
        if pool_len > 0 {
            let due = self
                .ripple_raffle
                .as_ref()
                .map(|(_, at)| at.elapsed() >= Duration::from_secs(5))
                .unwrap_or(true);
            if due {
                let weights: Vec<f64> = cells
                    .iter()
                    .map(|c| ripple_raffle_weight(c.volatility))
                    .collect();
                let nanos = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_nanos() as u64)
                    .unwrap_or(0);
                // xorshift mix so consecutive draws differ
                // even inside one timer tick.
                let mut x = nanos ^ (pool_len as u64).wrapping_mul(0x9E37_79B9);
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                let u = (x % 1_000_000) as f64 / 1_000_000.0;
                if let Some(idx) = ripple_raffle_pick(&weights, u) {
                    self.ripple_raffle = Some((
                        self.ripple_rows[idx].item.market.coin.clone(),
                        Instant::now(),
                    ));
                }
            }
            if let Some((_, at)) = &self.ripple_raffle {
                let remain = Duration::from_secs(5).saturating_sub(at.elapsed());
                ui.ctx().request_repaint_after(remain.max(Duration::from_millis(50)));
            }
        }

        let avail = avail_rect.size();
        let gap = 8.0;
        let event_h = 62.0;
        let note_h = 24.0;
        let cols = if avail.x >= 1150.0 { 6 } else { 4 };
        self.ripple_cols = cols;
        let rows = (24 + cols - 1) / cols;
        let grid_h = (avail.y - event_h - note_h - gap * 2.0).max(80.0);
        let cell_w = (avail.x - gap * (cols as f32 - 1.0)) / cols as f32;
        let cell_h = (grid_h - gap * (rows as f32 - 1.0)) / rows as f32;
        let origin = avail_rect.min;
        let grid_rect = Rect::from_min_size(origin, Vec2::new(avail.x, grid_h));

        // Selection frame idles out on the Wall rule
        // (2.10.24): input-timed, still mouse = no frame.
        let force_selection =
            std::env::var("HLTERMINAL_SELECTION").as_deref() == Ok("1");
        let cursor_alpha = if force_selection {
            1.0
        } else {
            let mouse = if pointer_over {
                wall_selection_alpha(
                    self.wall_mouse_input_at.map(|t| t.elapsed().as_secs_f32()),
                )
            } else {
                0.0
            };
            let key = wall_selection_alpha(
                self.wall_key_input_at.map(|t| t.elapsed().as_secs_f32()),
            );
            mouse.max(key)
        };
        if !force_selection && cursor_alpha > 0.0 {
            ui.ctx().request_repaint_after(Duration::from_millis(120));
        }

        // Pass 1: allocate + backgrounds (semantic tint by
        // 24h% amplitude, capped so text stays readable in
        // both themes; hover lifts one surface step like
        // the Wall, pure preview).
        struct Geom {
            rect: Rect,
            pool_idx: usize,
            resp: egui::Response,
        }
        let mut geoms: Vec<Geom> = Vec::new();
        let mut source: Option<(usize, f64)> = None; // (geom idx, volatility)
        for slot in 0..24usize {
            let Some(&pool_idx) = order.get(range.start + slot) else {
                break;
            };
            let (r, c) = (slot / cols, slot % cols);
            let rect = Rect::from_min_size(
                Pos2::new(
                    origin.x + c as f32 * (cell_w + gap),
                    origin.y + r as f32 * (cell_h + gap),
                ),
                Vec2::new(cell_w, cell_h),
            );
            let resp = ui.allocate_rect(rect, egui::Sense::click());
            let cell = &cells[pool_idx];
            let ch24 = cell.market.change_24h_pct();
            let tint_col = if ch24 >= 0.0 { pal.up } else { pal.down };
            let tint = ((ch24.abs() / 8.0).min(1.0) * 0.10) as f32;
            let ht = anim::hover_t(
                ui.ctx(),
                resp.id.with("ripple-hover"),
                resp.hovered(),
            );
            let base = anim::blend(pal.cell_bg, pal.raised_bg, ht);
            let fill = anim::blend(base, tint_col, tint);
            let painter = ui.painter_at(rect);
            painter.rect(
                rect,
                8.0,
                fill,
                egui::Stroke::new(1.0_f32, pal.hairline),
                egui::StrokeKind::Inside,
            );
            if let Some(up) = cell.resonance {
                // Resonance frame: semantic colour, inside
                // the cell rect, no second ring outside it.
                let col = if up { pal.up } else { pal.down };
                painter.rect_stroke(
                    rect.shrink(0.75),
                    7.25,
                    egui::Stroke::new(
                        1.5_f32,
                        egui::Color32::from_rgba_unmultiplied(
                            col.r(),
                            col.g(),
                            col.b(),
                            170,
                        ),
                    ),
                    egui::StrokeKind::Inside,
                );
            }
            if let Some(v) = cell.volatility {
                if source.map(|(_, sv)| v > sv).unwrap_or(true) {
                    source = Some((geoms.len(), v));
                }
            }
            geoms.push(Geom { rect, pool_idx, resp });
        }

        if pool_len == 0 {
            let painter = ui.painter_at(grid_rect);
            let msg = if self.ripple_loading {
                if zh {
                    "計緊最近7日量（DB 5m 主幹）…"
                } else {
                    "Measuring 7-day volume (DB 5m trunk)..."
                }
            } else if zh {
                "未有數據：等市場數據到咗先有池"
            } else {
                "No data yet: the pool appears once market data lands"
            };
            painter.text(
                grid_rect.center(),
                egui::Align2::CENTER_CENTER,
                msg,
                egui::FontId::proportional(13.0),
                pal.muted,
            );
            if self.ripple_loading {
                ui.ctx().request_repaint_after(Duration::from_millis(120));
            }
        }

        // Ripple rings from the strongest cell on this
        // page, under the text layer, clipped to the grid.
        // Repaint only while this page is drawn.
        if let Some((gi, vol)) = source {
            let center = geoms[gi].rect.center();
            let cell = &cells[geoms[gi].pool_idx];
            let col = match cell.direction {
                RippleDir::Long => pal.up,
                RippleDir::Short => pal.down,
                RippleDir::Neutral => pal.accent,
            };
            let painter = ui.painter_at(grid_rect);
            anim::ripple_wave(
                &painter,
                center,
                cell_w * 2.3,
                ui.ctx().input(|i| i.time),
                col,
                (vol / 2.0).clamp(0.2, 1.0) as f32,
            );
            ui.ctx().request_repaint();
        }

        // Violent-move shake (2.10.51): any horizon at
        // 1.5x its sqrt-scaled anomaly line shakes; at
        // most the strongest 4 cells on the page, content
        // offset only, frames stay on the cell rect.
        let shake_amps = {
            let strengths: Vec<f64> = geoms
                .iter()
                .map(|g| {
                    let moves: Vec<(i64, f64)> = cells[g.pool_idx]
                        .changes
                        .iter()
                        .enumerate()
                        .filter_map(|(h, c)| c.map(|v| (RIPPLE_HORIZONS_MIN[h], v)))
                        .collect();
                    shake_strength(&moves)
                })
                .collect();
            shake_amplitudes(&strengths)
        };
        // Pass 2: text + interaction per cell.
        let mut action: Option<(wall::CellAction, usize)> = None;
        let raffle_coin = self.ripple_raffle.as_ref().map(|(c, _)| c.clone());
        for (gi, geom) in geoms.iter().enumerate() {
            let pool_idx = geom.pool_idx;
            let cell = &cells[pool_idx];
            let row = &self.ripple_rows[pool_idx];
            let rect = geom.rect;
            let painter = ui.painter_at(rect);
            let shake = anim::shake_offset(
                ui.ctx().input(|i| i.time),
                shake_amps.get(gi).copied().unwrap_or(0.0),
                pool_idx as f32 * 1.37,
            );
            let inner = rect.shrink(8.0).translate(shake);
            let sc = (rect.height() / 134.0).min(rect.width() / 200.0).clamp(0.62, 1.15);
            let measure = |text: &str, size: f32| -> f32 {
                ui.ctx().fonts(|f| {
                    f.layout_no_wrap(
                        text.to_string(),
                        egui::FontId::proportional(size),
                        pal.text,
                    )
                    .size()
                    .x
                })
            };
            // Row 1: #7d-rank COIN [resonance] ... vol score
            let y1 = inner.top() + 10.0 * sc;
            let rank_text = format!("#{}", pool_idx + 1);
            let coin_text = cell.market.short_name().to_string();
            let vol_text = match cell.volatility {
                Some(v) => {
                    if zh {
                        format!("波動 {v:.2}")
                    } else {
                        format!("vol {v:.2}")
                    }
                }
                None => {
                    if zh { "波動 —".to_string() } else { "vol —".to_string() }
                }
            };
            let vol_w = measure(&vol_text, 11.0 * sc);
            let mut x = inner.left();
            painter.text(
                Pos2::new(x, y1),
                egui::Align2::LEFT_CENTER,
                &rank_text,
                egui::FontId::proportional(11.5 * sc),
                pal.faint,
            );
            x += measure(&rank_text, 11.5 * sc) + 6.0 * sc;
            // Coin name auto-fits: shrink before anything
            // truncates (Wall rule).
            let mut coin_size = 15.0 * sc;
            while coin_size > 10.0
                && x + measure(&coin_text, coin_size) > inner.right() - vol_w - 8.0
            {
                coin_size -= 0.5;
            }
            painter.text(
                Pos2::new(x, y1),
                egui::Align2::LEFT_CENTER,
                &coin_text,
                egui::FontId::proportional(coin_size),
                pal.text,
            );
            x += measure(&coin_text, coin_size) + 6.0 * sc;
            if let Some(up) = cell.resonance {
                let label = if zh { "共振" } else { "resonance" };
                let lw = measure(label, 10.0 * sc) + 10.0;
                if x + lw < inner.right() - vol_w - 4.0 {
                    let col = if up { pal.up } else { pal.down };
                    let pill = Rect::from_min_size(
                        Pos2::new(x, y1 - 8.0 * sc),
                        Vec2::new(lw, 16.0 * sc),
                    );
                    painter.rect_filled(
                        pill,
                        8.0,
                        egui::Color32::from_rgba_unmultiplied(
                            col.r(),
                            col.g(),
                            col.b(),
                            if pal.dark { 46 } else { 34 },
                        ),
                    );
                    painter.text(
                        pill.center(),
                        egui::Align2::CENTER_CENTER,
                        label,
                        egui::FontId::proportional(10.0 * sc),
                        col,
                    );
                }
            }
            painter.text(
                Pos2::new(inner.right(), y1),
                egui::Align2::RIGHT_CENTER,
                &vol_text,
                egui::FontId::proportional(11.0 * sc),
                pal.muted,
            );
            // Row 2: price, 24h%, vol $ + share (Wall row,
            // measured tiers shed share, then vol, never
            // the price or the %).
            let y2 = y1 + 21.0 * sc;
            let ch24 = cell.market.change_24h_pct();
            let ch24_col = if ch24 >= 0.0 { pal.up } else { pal.down };
            let price_text = fmt_price(cell.market.price);
            let ch24_text = format!("24h {}", fmt_pct(ch24));
            let share = vol_share_pct(cell.market.day_volume, vol_total)
                .map(fmt_vol_share)
                .unwrap_or_else(|| "—".to_string());
            let vol_full = format!(
                "{} {} · {}",
                texts.vol_inline,
                fmt_usd(cell.market.day_volume),
                share
            );
            let vol_compact = format!("{} · {}", fmt_usd(cell.market.day_volume), share);
            // Measured tiers: full vol, compact vol, then
            // shed the 24h label (value stays) before
            // shedding vol -- Wall row rule.
            let ch24_bare = fmt_pct(ch24);
            let price_w = measure(&price_text, 13.5 * sc);
            let mut chosen: Option<(&str, Option<&str>)> = None;
            for (label, vol) in [
                (ch24_text.as_str(), Some(vol_full.as_str())),
                (ch24_text.as_str(), Some(vol_compact.as_str())),
                (ch24_bare.as_str(), Some(vol_compact.as_str())),
                (ch24_text.as_str(), None),
            ] {
                let need = price_w
                    + 8.0 * sc
                    + measure(label, 11.5 * sc)
                    + vol.map(|v| 8.0 * sc + measure(v, 11.0 * sc)).unwrap_or(0.0);
                if need <= inner.width() {
                    chosen = Some((label, vol));
                    break;
                }
            }
            let (ch24_label, vol_label) =
                chosen.unwrap_or((ch24_bare.as_str(), None));
            let mut x = inner.left();
            painter.text(
                Pos2::new(x, y2),
                egui::Align2::LEFT_CENTER,
                &price_text,
                egui::FontId::proportional(13.5 * sc),
                pal.text,
            );
            x += price_w + 8.0 * sc;
            painter.text(
                Pos2::new(x, y2),
                egui::Align2::LEFT_CENTER,
                ch24_label,
                egui::FontId::proportional(11.5 * sc),
                ch24_col,
            );
            x += measure(ch24_label, 11.5 * sc) + 8.0 * sc;
            if let Some(vol) = vol_label {
                painter.text(
                    Pos2::new(x, y2),
                    egui::Align2::LEFT_CENTER,
                    vol,
                    egui::FontId::proportional(11.0 * sc),
                    pal.muted,
                );
            }
            // Rows 3-4: horizon changes, two per row, each
            // with its amplitude rank inside the pool.
            // Narrow cells shed the rank first, then shrink.
            for h in 0..4usize {
                let col_x = inner.left() + (h % 2) as f32 * (inner.width() / 2.0);
                let y = y2 + (22.0 + (h / 2) as f32 * 20.0) * sc;
                let seg_w = inner.width() / 2.0 - 4.0;
                let label = horizon_label(h);
                painter.text(
                    Pos2::new(col_x, y),
                    egui::Align2::LEFT_CENTER,
                    label,
                    egui::FontId::proportional(10.5 * sc),
                    pal.faint,
                );
                let lx = col_x + measure(label, 10.5 * sc) + 5.0 * sc;
                match cell.changes[h] {
                    Some(v) => {
                        let pct = fmt_horizon_pct(v);
                        let col = if v >= 0.0 { pal.up } else { pal.down };
                        painter.text(
                            Pos2::new(lx, y),
                            egui::Align2::LEFT_CENTER,
                            &pct,
                            egui::FontId::proportional(11.5 * sc),
                            col,
                        );
                        if let Some(rank) = cell.ranks[h] {
                            let rank_text = format!("#{rank}");
                            let rx = lx + measure(&pct, 11.5 * sc) + 5.0 * sc;
                            if rx + measure(&rank_text, 10.0 * sc) <= col_x + seg_w {
                                painter.text(
                                    Pos2::new(rx, y),
                                    egui::Align2::LEFT_CENTER,
                                    &rank_text,
                                    egui::FontId::proportional(10.0 * sc),
                                    pal.faint,
                                );
                            }
                        }
                    }
                    None => {
                        painter.text(
                            Pos2::new(lx, y),
                            egui::Align2::LEFT_CENTER,
                            "—",
                            egui::FontId::proportional(11.5 * sc),
                            pal.faint,
                        );
                    }
                }
            }
            // Row 5: 7-day volume figure with its honesty
            // label, 24h combined rank at the right.
            let y5 = y2 + 64.0 * sc;
            if y5 < inner.bottom() - 4.0 {
                let kind_label = match row.vol7.kind() {
                    Vol7Kind::Measured => String::new(),
                    Vol7Kind::Partial => {
                        if zh {
                            format!("（已有{:.1}日）", row.vol7.coverage_days)
                        } else {
                            format!(" ({:.1}d data)", row.vol7.coverage_days)
                        }
                    }
                    Vol7Kind::Estimate24h => {
                        if zh {
                            "（估算24h×7）".to_string()
                        } else {
                            " (est. 24h×7)".to_string()
                        }
                    }
                };
                let text7 = if zh {
                    format!("7日量 {}{}", fmt_usd(row.score), kind_label)
                } else {
                    format!("7d vol {}{}", fmt_usd(row.score), kind_label)
                };
                let rank24 = self.combined_rank(&cell.market.coin);
                let rank24_text = rank24.map(|r| {
                    if zh {
                        format!("24h量#{r}")
                    } else {
                        format!("24h vol #{r}")
                    }
                });
                // Honesty label outranks the 24h rank: a
                // partial/estimate 7-day figure must never
                // print bare. Shed the rank first, then
                // (only at extreme narrow) the label.
                let reserve = rank24_text
                    .as_ref()
                    .map(|t| measure(t, 10.5 * sc) + 8.0)
                    .unwrap_or(0.0);
                let show_rank24 =
                    measure(&text7, 11.0 * sc) + reserve <= inner.width();
                if measure(&text7, 11.0 * sc) <= inner.width() {
                    painter.text(
                        Pos2::new(inner.left(), y5),
                        egui::Align2::LEFT_CENTER,
                        &text7,
                        egui::FontId::proportional(11.0 * sc),
                        pal.muted,
                    );
                } else {
                    // Shed the kind label's words, keep the
                    // figure; the full label is on hover.
                    let short = if zh {
                        format!("7日量 {}", fmt_usd(row.score))
                    } else {
                        format!("7d vol {}", fmt_usd(row.score))
                    };
                    painter.text(
                        Pos2::new(inner.left(), y5),
                        egui::Align2::LEFT_CENTER,
                        &short,
                        egui::FontId::proportional(11.0 * sc),
                        pal.muted,
                    );
                }
                if let Some(t) = rank24_text.as_ref().filter(|_| show_rank24) {
                    painter.text(
                        Pos2::new(inner.right(), y5),
                        egui::Align2::RIGHT_CENTER,
                        t,
                        egui::FontId::proportional(10.5 * sc),
                        pal.faint,
                    );
                }
            }
            // Watchlist star, Wall position.
            if self.settings.watchlist.iter().any(|c| c == &cell.market.coin) {
                painter.text(
                    Pos2::new(rect.right() - 12.0, rect.bottom() - 12.0),
                    egui::Align2::CENTER_CENTER,
                    "★",
                    egui::FontId::proportional(13.0),
                    pal.accent,
                );
            }
            // Raffle marker on the drawn coin's cell.
            if raffle_coin.as_deref() == Some(cell.market.coin.as_str()) {
                painter.circle_filled(
                    Pos2::new(rect.left() + 10.0, rect.top() + 10.0),
                    3.5,
                    pal.accent,
                );
                painter.circle_stroke(
                    Pos2::new(rect.left() + 10.0, rect.top() + 10.0),
                    6.5,
                    egui::Stroke::new(1.4_f32, pal.accent),
                );
            }
            // Interaction: same contract as a Wall cell.
            let starred = self.settings.watchlist.iter().any(|c| c == &cell.market.coin);
            let mut cell_action = match click_intent(
                geom.resp.clicked(),
                geom.resp.double_clicked(),
            ) {
                2 => wall::CellAction::Open,
                1 => wall::CellAction::Select,
                _ => wall::CellAction::None,
            };
            let menu = |ui: &mut egui::Ui| {
                if wall::menu_item(ui, pal, 0, texts.open_hl, true, true) {
                    cell_action = wall::CellAction::OpenHl;
                    ui.close();
                }
                if wall::menu_item(
                    ui,
                    pal,
                    2,
                    if starred { texts.remove_watch } else { texts.add_watch },
                    false,
                    false,
                ) {
                    cell_action = wall::CellAction::ToggleWatch;
                    ui.close();
                }
                if wall::menu_item(ui, pal, 4, texts.copy_coin, false, false) {
                    cell_action = wall::CellAction::CopyCoin;
                    ui.close();
                }
            };
            geom.resp.context_menu(menu);
            if cell_action != wall::CellAction::None {
                action = Some((cell_action, pool_idx));
            }
        }

        // Selection frame (Wall language, idle-faded).
        if cursor_alpha > 0.01 {
            if let Some(geom) = geoms.iter().find(|g| g.pool_idx == self.ripple_cursor) {
                let a = pal.accent;
                ui.painter().rect_stroke(
                    geom.rect.shrink(0.75),
                    7.25,
                    egui::Stroke::new(
                        1.5_f32,
                        egui::Color32::from_rgba_unmultiplied(
                            a.r(),
                            a.g(),
                            a.b(),
                            (150.0 * cursor_alpha) as u8,
                        ),
                    ),
                    egui::StrokeKind::Inside,
                );
            }
        }

        // Event card strip + note/pager strip.
        let event_rect = Rect::from_min_size(
            Pos2::new(origin.x, origin.y + grid_h + gap),
            Vec2::new(avail.x, event_h),
        );
        self.ui_ripple_event_card(ui, pal, texts, event_rect, &cells, &order);
        let note_rect = Rect::from_min_size(
            Pos2::new(origin.x, origin.y + grid_h + gap + event_h + gap),
            Vec2::new(avail.x, note_h),
        );
        self.ui_ripple_note(ui, pal, texts, note_rect, pool_len, pages);

        if let Some((cell_action, pool_idx)) = action {
            let coin = self.ripple_rows[pool_idx].item.market.coin.clone();
            match cell_action {
                wall::CellAction::Select => {
                    self.ripple_cursor = pool_idx;
                    self.select_focus_coin(&coin);
                    self.wall_mouse_input_at = Some(Instant::now());
                    ui.ctx().request_repaint();
                }
                wall::CellAction::Open => {
                    self.ripple_cursor = pool_idx;
                    self.select_focus_coin(&coin);
                    self.switch_view(View::Focus);
                    self.chart_view.offset = 0;
                }
                wall::CellAction::CopyCoin => ui.ctx().copy_text(coin),
                wall::CellAction::ToggleWatch => self.toggle_watch(&coin),
                wall::CellAction::OpenHl => open_hl_page(&coin),
                wall::CellAction::None => {}
            }
        }
    }

    fn ui_ripple_event_card(
        &mut self,
        ui: &mut egui::Ui,
        pal: &theme::Palette,
        texts: &i18n::T,
        rect: Rect,
        cells: &[RippleCell],
        order: &[usize],
    ) {
        let zh = self.settings.lang == Lang::Zh;
        let resp = ui.allocate_rect(rect, egui::Sense::click());
        let painter = ui.painter_at(rect.expand(2.0));
        // Spring entrance on each draw (2.10.50 language):
        // the card settles from a slight shrink + fade;
        // numbers never move once settled.
        let age = self
            .ripple_raffle
            .as_ref()
            .map(|(_, at)| at.elapsed().as_secs_f32())
            .unwrap_or(9.9);
        let pop = anim::spring_pop(age);
        if age < 0.6 {
            ui.ctx().request_repaint();
        }
        let card = Rect::from_center_size(
            rect.center(),
            Vec2::new(
                rect.width() * (0.985 + 0.015 * pop.min(1.0)),
                rect.height() * (0.92 + 0.08 * pop.min(1.0)),
            ),
        );
        let fade = (0.35 + 0.65 * pop.min(1.0)).clamp(0.0, 1.0);
        let with_fade = |c: egui::Color32| {
            egui::Color32::from_rgba_unmultiplied(
                c.r(),
                c.g(),
                c.b(),
                (c.a() as f32 * fade) as u8,
            )
        };
        painter.rect(
            card,
            8.0,
            with_fade(if resp.hovered() { pal.raised_bg } else { pal.cell_bg }),
            egui::Stroke::new(1.0_f32, with_fade(pal.border)),
            egui::StrokeKind::Inside,
        );
        let measure = |text: &str, size: f32| -> f32 {
            ui.ctx().fonts(|f| {
                f.layout_no_wrap(text.to_string(), egui::FontId::proportional(size), pal.text)
                    .size()
                    .x
            })
        };
        let inner = card.shrink2(Vec2::new(12.0, 6.0));
        let Some((coin, _)) = self.ripple_raffle.clone() else {
            painter.text(
                inner.left_center(),
                egui::Align2::LEFT_CENTER,
                if zh {
                    "事件卡：等池載入後每5秒波動加權抽一隻"
                } else {
                    "Event card: volatility-weighted draw every 5s once the pool loads"
                },
                egui::FontId::proportional(12.5),
                with_fade(pal.muted),
            );
            return;
        };
        let Some(pool_idx) = self
            .ripple_rows
            .iter()
            .position(|r| r.item.market.coin == coin)
        else {
            return;
        };
        let cell = &cells[pool_idx];
        // Left: label + #rank coin + direction pill.
        let mut x = inner.left();
        let label = if zh { "事件卡" } else { "Event" };
        painter.text(
            Pos2::new(x, inner.top() + 12.0),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(11.0),
            with_fade(pal.faint),
        );
        let title = format!("#{} {}", pool_idx + 1, cell.market.short_name());
        painter.text(
            Pos2::new(x, inner.top() + 34.0),
            egui::Align2::LEFT_CENTER,
            &title,
            egui::FontId::proportional(17.0),
            with_fade(pal.text),
        );
        x += measure(&title, 17.0).max(measure(label, 11.0)) + 14.0;
        let (dir_text, dir_col) = match cell.direction {
            RippleDir::Long => ("Long", pal.up),
            RippleDir::Short => ("Short", pal.down),
            RippleDir::Neutral => {
                if zh {
                    ("中性", pal.muted)
                } else {
                    ("Neutral", pal.muted)
                }
            }
        };
        let pill_w = measure(dir_text, 12.5) + 20.0;
        let pill = Rect::from_min_size(
            Pos2::new(x, inner.center().y - 12.0),
            Vec2::new(pill_w, 24.0),
        );
        painter.rect_filled(
            pill,
            8.0,
            with_fade(egui::Color32::from_rgba_unmultiplied(
                dir_col.r(),
                dir_col.g(),
                dir_col.b(),
                if pal.dark { 52 } else { 38 },
            )),
        );
        painter.text(
            pill.center(),
            egui::Align2::CENTER_CENTER,
            dir_text,
            egui::FontId::proportional(12.5),
            with_fade(dir_col),
        );
        x += pill_w + 16.0;
        // Right: honesty + weighting, always visible.
        let disclaimer = if zh {
            "未校準·純指標·唔係投資建議"
        } else {
            "Uncalibrated - indicator only - not investment advice"
        };
        let weight_note = if zh {
            "每5秒波動加權抽（唔係均勻隨機）"
        } else {
            "Drawn every 5s, volatility-weighted (not uniform)"
        };
        let right_w = measure(disclaimer, 11.5).max(measure(weight_note, 10.5));
        painter.text(
            Pos2::new(inner.right(), inner.top() + 12.0),
            egui::Align2::RIGHT_CENTER,
            disclaimer,
            egui::FontId::proportional(11.5),
            with_fade(pal.muted),
        );
        painter.text(
            Pos2::new(inner.right(), inner.top() + 34.0),
            egui::Align2::RIGHT_CENTER,
            weight_note,
            egui::FontId::proportional(10.5),
            with_fade(pal.faint),
        );
        // Middle: why this coin -- best horizon amplitude
        // rank, resonance, volatility, 24h. Segments shed
        // from the end as width runs out; the direction
        // basis is stated, never implied.
        let best_h = (0..4)
            .filter(|&h| cell.changes[h].is_some())
            .max_by(|&a, &b| {
                let ka = cell.changes[a].unwrap().abs()
                    / (RIPPLE_HORIZONS_MIN[a] as f64).sqrt();
                let kb = cell.changes[b].unwrap().abs()
                    / (RIPPLE_HORIZONS_MIN[b] as f64).sqrt();
                ka.partial_cmp(&kb).unwrap_or(std::cmp::Ordering::Equal)
            });
        let mut segs: Vec<String> = Vec::new();
        if let Some(h) = best_h {
            let v = cell.changes[h].unwrap();
            let rank = cell.ranks[h]
                .map(|r| {
                    if zh {
                        format!("池內幅度#{r}")
                    } else {
                        format!("pool amplitude #{r}")
                    }
                })
                .unwrap_or_default();
            segs.push(format!("{} {} {}", horizon_label(h), fmt_horizon_pct(v), rank));
        }
        if let Some(up) = cell.resonance {
            segs.push(if zh {
                if up { "四周期共振向上".to_string() } else { "四周期共振向下".to_string() }
            } else if up {
                "4-horizon resonance up".to_string()
            } else {
                "4-horizon resonance down".to_string()
            });
        }
        if let Some(v) = cell.volatility {
            segs.push(if zh {
                format!("波動分 {v:.2}")
            } else {
                format!("volatility {v:.2}")
            });
        }
        segs.push(format!("24h {}", fmt_pct(cell.market.change_24h_pct())));
        segs.push(format!(
            "{} {}",
            texts.volume24,
            fmt_usd(cell.market.day_volume)
        ));
        let basis = match (cell.resonance, cell.dir_basis) {
            (Some(_), _) => {
                if zh {
                    "方向跟共振".to_string()
                } else {
                    "direction from resonance".to_string()
                }
            }
            (None, Some(h)) => {
                if zh {
                    format!("方向跟{}變化", horizon_label(h))
                } else {
                    format!("direction from {} change", horizon_label(h))
                }
            }
            (None, None) => {
                if zh {
                    "方向跟24h變化".to_string()
                } else {
                    "direction from 24h change".to_string()
                }
            }
        };
        segs.push(basis);
        let avail_w = (inner.right() - right_w - 16.0 - x).max(0.0);
        let mut line = String::new();
        for seg in &segs {
            let cand = if line.is_empty() {
                seg.clone()
            } else {
                format!("{line} · {seg}")
            };
            if measure(&cand, 12.5) <= avail_w {
                line = cand;
            } else {
                break;
            }
        }
        painter.text(
            Pos2::new(x, inner.center().y),
            egui::Align2::LEFT_CENTER,
            &line,
            egui::FontId::proportional(12.5),
            with_fade(pal.text),
        );
        // Click the card: select the coin and jump the
        // grid to its page (the draw is pool-wide, the
        // coin may sit on another page).
        if resp.clicked() {
            self.ripple_cursor = pool_idx;
            if let Some(pos) = order.iter().position(|&i| i == pool_idx) {
                self.ripple_page = pos / 24;
            }
            self.select_focus_coin(&coin);
            self.wall_mouse_input_at = Some(Instant::now());
        }
    }

    fn ui_ripple_note(
        &mut self,
        ui: &mut egui::Ui,
        pal: &theme::Palette,
        _texts: &i18n::T,
        rect: Rect,
        pool_len: usize,
        pages: usize,
    ) {
        let zh = self.settings.lang == Lang::Zh;
        let (eff_scope, eff_watch) =
            ripple_effective_scope(self.scope, self.wall_watch);
        let scope_label = if eff_watch {
            if zh { "自選" } else { "Watchlist" }
        } else {
            eff_scope.label()
        };
        let note = if zh {
            format!(
                "池＝{scope_label}最近7日量頭{} · #＝7日量排名（排序唔改號）· 順位＝池內幅度排名 · 變化＝現價 vs 約N分鐘前收市（DB 5m）· 單擊選定 · 雙擊入單圖",
                pool_len.min(100)
            )
        } else {
            format!(
                "Pool = {scope_label} top {} by 7d volume - # = 7d-volume rank (sort never renumbers) - horizon rank = pool amplitude - change = mark vs close ~N min ago (DB 5m) - click selects, double-click opens Single",
                pool_len.min(100)
            )
        };
        let page_label = if zh {
            format!("第{}/{}頁", self.ripple_page + 1, pages)
        } else {
            format!("Page {}/{}", self.ripple_page + 1, pages)
        };
        let prev_label = if zh { "‹ 上一頁" } else { "‹ Prev" };
        let next_label = if zh { "下一頁 ›" } else { "Next ›" };
        let font = egui::FontId::proportional(11.0);
        let measure = |t: &str| {
            ui.ctx().fonts(|f| {
                f.layout_no_wrap(t.to_string(), font.clone(), pal.muted)
                    .size()
                    .x
            })
        };
        let prev_w = measure(prev_label) + 16.0;
        let next_w = measure(next_label) + 16.0;
        let label_w = measure(&page_label);
        let pager_w = prev_w + 8.0 + label_w + 8.0 + next_w;
        let note_w = (rect.width() - pager_w - 16.0).max(60.0);
        let mut note_text = note;
        if measure(&note_text) > note_w {
            while !note_text.is_empty()
                && measure(&format!("{note_text}…")) > note_w
            {
                note_text.pop();
            }
            note_text.push('…');
        }
        let painter = ui.painter_at(rect);
        painter.text(
            Pos2::new(rect.left(), rect.center().y),
            egui::Align2::LEFT_CENTER,
            &note_text,
            font.clone(),
            pal.muted,
        );
        let mut px = rect.right() - pager_w;
        let mut page_dir: i32 = 0;
        for (label, w, dir, enabled) in [
            (prev_label, prev_w, -1i32, self.ripple_page > 0),
            (next_label, next_w, 1i32, self.ripple_page + 1 < pages),
        ] {
            if dir > 0 {
                painter.text(
                    Pos2::new(px + label_w / 2.0, rect.center().y),
                    egui::Align2::CENTER_CENTER,
                    &page_label,
                    font.clone(),
                    pal.text,
                );
                px += label_w + 8.0;
            }
            let btn = Rect::from_min_size(
                Pos2::new(px, rect.top() + 2.0),
                Vec2::new(w, 20.0),
            );
            let resp = ui.allocate_rect(btn, egui::Sense::click());
            let hovered = enabled && resp.hovered();
            let bp = ui.painter_at(btn);
            bp.rect(
                btn,
                8.0,
                if hovered { pal.raised_bg } else { pal.cell_bg },
                egui::Stroke::new(
                    1.0_f32,
                    if hovered { pal.accent } else { pal.border },
                ),
                egui::StrokeKind::Inside,
            );
            bp.text(
                btn.center(),
                egui::Align2::CENTER_CENTER,
                label,
                font.clone(),
                if enabled { pal.text } else { pal.faint },
            );
            if enabled && resp.clicked() {
                page_dir = dir;
            }
            px += w + 8.0;
        }
        if page_dir != 0 {
            self.ripple_page = wall_page_step(self.ripple_page, pool_len, page_dir);
        }
    }
}

impl App {
    /// Arrow-key cell selection on Grid Ripple, Wall
    /// contract: arrows move the cursor in display order
    /// (page follows, header follows), Enter opens Single.
    /// Left/right wrap the pool like the Wall cursor;
    /// up/down step one visual row and clamp at the ends.
    pub(crate) fn ripple_key_move(&mut self, dx: i32, dy: i32, enter: bool) {
        if self.ripple_rows.is_empty() {
            return;
        }
        let cells = self.ripple_snapshot();
        let order = self.ripple_display(&cells);
        let pos = order
            .iter()
            .position(|&i| i == self.ripple_cursor)
            .unwrap_or(0) as i32;
        let n = order.len() as i32;
        let cols = self.ripple_cols.max(1) as i32;
        let next = if dx != 0 {
            (pos + dx).rem_euclid(n)
        } else if dy != 0 {
            (pos + dy * cols).clamp(0, n - 1)
        } else {
            pos
        };
        self.ripple_cursor = order[next as usize];
        self.ripple_page = (next as usize) / 24;
        let coin = self.ripple_rows[self.ripple_cursor]
            .item
            .market
            .coin
            .clone();
        self.select_focus_coin(&coin);
        if enter {
            self.switch_view(View::Focus);
            self.chart_view.offset = 0;
        }
    }
}
