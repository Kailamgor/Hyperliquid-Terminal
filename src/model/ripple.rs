//! Grid Ripple (2.10.51, Yip: 加一個tab / grid ripple /
//! tab 2 / 和wall一樣配置 / 指出5m 15m 1h 4h變化的排序 /
//! 作為尋找波動交易機會的 / 主要都是最近7日vol頭100 /
//! 也根據3scope篩選): pure pool / change / rank /
//! volatility maths for the volatility-opportunity grid.
//!
//! Pool: the top 100 coins by trailing-7-day volume inside
//! the current market scope (HL combined / Crypto / xyz /
//! watchlist -- the same scope trunk Wall/List use). The
//! 7-day volume itself is measured from the DB 5m candle
//! trunk (sum of volume x close, zero extra REST); coins
//! whose DB history is shorter than 7 days are scored by a
//! labelled estimate, never dressed up as a full 7 days.
//!
//! Horizon changes (5m/15m/1h/4h) are mark price vs the
//! close about that long ago, from the same DB 5m trunk.
//! Ranks inside the pool are by amplitude |change| (a big
//! short move is as much an opportunity as a big long one);
//! the sign stays on the printed %. Sorting the grid never
//! renumbers the true 7-day-volume rank printed on a cell.
//!
//! Everything here is an uncalibrated indicator for finding
//! volatility, not investment advice and never an order.

use super::*;

/// Horizons shown per cell, minutes.
pub const RIPPLE_HORIZONS_MIN: [i64; 4] = [5, 15, 60, 240];
/// Pool size: trailing-7-day volume top 100 in scope.
pub const RIPPLE_POOL: usize = 100;
/// Direction dead-band: |change| under this reads neutral.
pub const RIPPLE_NEUTRAL_PCT: f64 = 0.10;
/// Resonance dead-band per horizon (uncalibrated).
pub const RIPPLE_RESONANCE_EPS_PCT: f64 = 0.05;

/// How a coin's 7-day volume figure was obtained.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vol7Kind {
    /// DB 5m history covers (nearly) the full 7 days.
    Measured,
    /// Partial DB history (days carried alongside): the
    /// score annualises the measured part to 7 days.
    Partial,
    /// No usable DB history: score is 24h volume x 7.
    Estimate24h,
}

/// One pool candidate with its 7-day volume evidence.
/// `measured_usd` is the DB 5m notional sum over the last
/// 7 days; `coverage_days` is how much of that window the
/// DB actually holds (0..=7).
#[derive(Clone, Debug)]
pub struct Vol7 {
    pub measured_usd: f64,
    pub coverage_days: f64,
}

impl Vol7 {
    pub fn kind(&self) -> Vol7Kind {
        if self.coverage_days >= 6.5 {
            Vol7Kind::Measured
        } else if self.coverage_days >= 1.0 && self.measured_usd > 0.0 {
            Vol7Kind::Partial
        } else {
            Vol7Kind::Estimate24h
        }
    }
    /// Ranking score + the figure to print. Measured coins
    /// print their measured sum; partial coins print the
    /// 7-day annualisation of what is measured (labelled
    /// with the real coverage); no-history coins print the
    /// 24h x 7 estimate (labelled as such). The score is
    /// the printed figure in every case, so the printed
    /// order always matches the printed numbers.
    pub fn score(&self, day_volume: f64) -> f64 {
        match self.kind() {
            Vol7Kind::Measured => self.measured_usd,
            Vol7Kind::Partial => self.measured_usd / self.coverage_days * 7.0,
            Vol7Kind::Estimate24h => day_volume * 7.0,
        }
    }
}

/// Scope filter for the pool (2.10.51): the same three
/// scopes as Wall/List plus the watchlist (key 4).
/// `watch` wins over `scope`, mirroring the Wall pool.
pub fn ripple_in_scope(item: &TickerItem, scope: Scope, watch: bool, watchlist: &[String]) -> bool {
    if watch {
        watchlist.iter().any(|c| c == &item.market.coin)
    } else {
        scope == Scope::Hl || item.source == scope
    }
}

/// Rank candidates by 7-day volume score inside the scope
/// and keep the top `RIPPLE_POOL`. Returns (item, vol7,
/// score) in rank order; the index+1 is the true
/// 7-day-volume rank printed on the cell. Ties break by
/// 24h volume then coin name so the order is stable.
pub fn ripple_pool(
    all: &[TickerItem],
    vol7: &std::collections::HashMap<String, Vol7>,
    scope: Scope,
    watch: bool,
    watchlist: &[String],
) -> Vec<(TickerItem, Vol7, f64)> {
    let mut rows: Vec<(TickerItem, Vol7, f64)> = all
        .iter()
        .filter(|t| ripple_in_scope(t, scope, watch, watchlist))
        .filter(|t| t.market.price > 0.0)
        .map(|t| {
            let v = vol7.get(&t.market.coin).cloned().unwrap_or(Vol7 {
                measured_usd: 0.0,
                coverage_days: 0.0,
            });
            let score = v.score(t.market.day_volume);
            (t.clone(), v, score)
        })
        .collect();
    rows.sort_by(|a, b| {
        b.2.partial_cmp(&a.2)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                b.0.market
                    .day_volume
                    .partial_cmp(&a.0.market.day_volume)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| a.0.market.coin.cmp(&b.0.market.coin))
    });
    rows.truncate(RIPPLE_POOL);
    rows
}

/// Reference close about `horizon_min` before `now_ms`
/// from a 5m candle series (ascending): the close of the
/// last bar that had fully closed by then. A reference
/// older than one extra bar of tolerance is a data hole,
/// not a price -- None, the cell prints an honest dash.
pub fn ripple_ref_close(candles: &[Candle], now_ms: i64, horizon_min: i64) -> Option<f64> {
    let bar_ms = 5 * 60_000i64;
    let target = now_ms - horizon_min * 60_000;
    let mut best: Option<&Candle> = None;
    for c in candles {
        if c.ts + bar_ms <= target {
            best = Some(c);
        } else {
            break;
        }
    }
    let c = best?;
    // The reference bar must end within one bar before the
    // target; a wider gap means missing history.
    if target - (c.ts + bar_ms) > bar_ms {
        return None;
    }
    if c.close > 0.0 {
        Some(c.close)
    } else {
        None
    }
}

/// Horizon change %: live mark vs the reference close.
pub fn ripple_change_pct(mark: f64, ref_close: Option<f64>) -> Option<f64> {
    let r = ref_close?;
    if mark > 0.0 && r > 0.0 {
        Some((mark / r - 1.0) * 100.0)
    } else {
        None
    }
}

/// Amplitude ranks inside the pool for one horizon:
/// rank 1 = biggest |change| either direction. Missing
/// changes get None (printed as a dash, never ranked).
/// Equal amplitudes share the better rank (competition
/// ranking), so a tie never invents an order.
pub fn ripple_amplitude_ranks(changes: &[Option<f64>]) -> Vec<Option<usize>> {
    changes
        .iter()
        .map(|c| {
            let v = (*c)?.abs();
            let greater = changes
                .iter()
                .filter_map(|o| *o)
                .filter(|o| o.abs() > v + 1e-12)
                .count();
            Some(greater + 1)
        })
        .collect()
}

/// Volatility score: RMS of the horizon changes scaled to
/// a 1-hour equivalent (change / sqrt(hours)), so a 5m
/// jump and a 4h drift are comparable instead of the 4h
/// figure always winning on size alone. Missing horizons
/// are excluded; no data at all is None. Uncalibrated.
pub fn ripple_volatility(changes: &[Option<f64>; 4]) -> Option<f64> {
    let mut sum = 0.0f64;
    let mut n = 0usize;
    for (i, c) in changes.iter().enumerate() {
        if let Some(v) = c {
            let hours = RIPPLE_HORIZONS_MIN[i] as f64 / 60.0;
            sum += v * v / hours;
            n += 1;
        }
    }
    if n == 0 {
        None
    } else {
        Some((sum / n as f64).sqrt())
    }
}

/// Multi-horizon resonance: all four horizons present and
/// all beyond the dead-band in the same direction.
/// Returns Some(true) all-up, Some(false) all-down.
pub fn ripple_resonance(changes: &[Option<f64>; 4]) -> Option<bool> {
    let mut up = true;
    let mut down = true;
    for c in changes.iter() {
        let v = (*c)?;
        if v <= RIPPLE_RESONANCE_EPS_PCT {
            up = false;
        }
        if v >= -RIPPLE_RESONANCE_EPS_PCT {
            down = false;
        }
    }
    if up {
        Some(true)
    } else if down {
        Some(false)
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RippleDir {
    Long,
    Short,
    Neutral,
}

/// Direction call with its basis horizon index (None =
/// 24h fallback). Resonance wins; otherwise the 1h change,
/// then 15m, then 24h. Inside the dead-band: neutral.
/// Descriptive only -- Long/Short wording, never an order.
pub fn ripple_direction(
    changes: &[Option<f64>; 4],
    change_24h: f64,
) -> (RippleDir, Option<usize>) {
    if let Some(up) = ripple_resonance(changes) {
        return (
            if up { RippleDir::Long } else { RippleDir::Short },
            None,
        );
    }
    for idx in [2usize, 1, 3, 0] {
        if let Some(v) = changes[idx] {
            return (dir_of(v), Some(idx));
        }
    }
    (dir_of(change_24h), None)
}

fn dir_of(v: f64) -> RippleDir {
    if v >= RIPPLE_NEUTRAL_PCT {
        RippleDir::Long
    } else if v <= -RIPPLE_NEUTRAL_PCT {
        RippleDir::Short
    } else {
        RippleDir::Neutral
    }
}

/// Grid sort keys. Default is volatility: the page exists
/// to find volatile opportunities, so the strongest movers
/// lead; 24h volume (the Wall order) is one pick away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RippleSort {
    Volatility,
    Vol24h,
    Vol7d,
    Horizon(usize), // index into RIPPLE_HORIZONS_MIN
}

impl RippleSort {
    pub const ALL: [RippleSort; 7] = [
        RippleSort::Volatility,
        RippleSort::Vol7d,
        RippleSort::Vol24h,
        RippleSort::Horizon(0),
        RippleSort::Horizon(1),
        RippleSort::Horizon(2),
        RippleSort::Horizon(3),
    ];
    pub fn index(self) -> usize {
        RippleSort::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }
    pub fn stepped(self, steps: i32) -> RippleSort {
        let i = (self.index() as i32 + steps).clamp(0, RippleSort::ALL.len() as i32 - 1);
        RippleSort::ALL[i as usize]
    }
}

/// Display order over pool indices for a sort key. Missing
/// values sink to the end (never ranked as zero movers);
/// ties keep 7-day rank order. The pool itself -- and the
/// true rank printed on each cell -- never changes.
pub fn ripple_display_order(
    pool_len: usize,
    sort: RippleSort,
    vol7_score: &[f64],
    day_volume: &[f64],
    changes: &[[Option<f64>; 4]],
    volatility: &[Option<f64>],
) -> Vec<usize> {
    let key = |i: usize| -> Option<f64> {
        match sort {
            RippleSort::Volatility => volatility.get(i).copied().flatten(),
            RippleSort::Vol7d => vol7_score.get(i).copied(),
            RippleSort::Vol24h => day_volume.get(i).copied(),
            RippleSort::Horizon(h) => changes
                .get(i)
                .and_then(|c| c[h])
                .map(|v| v.abs()),
        }
    };
    let mut order: Vec<usize> = (0..pool_len).collect();
    order.sort_by(|&a, &b| match (key(a), key(b)) {
        (Some(x), Some(y)) => y
            .partial_cmp(&x)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.cmp(&b)),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.cmp(&b),
    });
    order
}

/// Raffle weight: quiet coins can still be drawn, volatile
/// ones are favoured in proportion to their score. The
/// card states this weighting; it is not uniform random.
pub fn ripple_raffle_weight(volatility: Option<f64>) -> f64 {
    1.0 + volatility.unwrap_or(0.0).max(0.0)
}

/// Deterministic weighted pick for u in [0,1).
pub fn ripple_raffle_pick(weights: &[f64], u: f64) -> Option<usize> {
    let total: f64 = weights.iter().sum();
    if weights.is_empty() || total <= 0.0 {
        return None;
    }
    let mut target = u.clamp(0.0, 0.999_999) * total;
    for (i, w) in weights.iter().enumerate() {
        if target < *w {
            return Some(i);
        }
        target -= *w;
    }
    Some(weights.len() - 1)
}

/// Ripple ring phase: deterministic expanding rings from
/// the strongest cell. Returns (radius_frac, alpha) pairs
/// for `rings` rings at time `t_secs`; radius grows
/// 0..1 over one period, alpha fades to 0 at the edge.
/// Pure function of time -- no particle state, and the
/// page only repaints while it is on screen.
pub fn ripple_rings(t_secs: f64, rings: usize) -> Vec<(f32, f32)> {
    const PERIOD: f64 = 2.8;
    (0..rings)
        .map(|i| {
            let phase = ((t_secs / PERIOD) + i as f64 / rings.max(1) as f64).fract();
            let radius = phase as f32;
            // Fade in fast, out slow; never a hard blink.
            let alpha = ((phase * 6.0).min(1.0) * (1.0 - phase).powf(1.4)) as f32;
            (radius, alpha.clamp(0.0, 1.0))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(coin: &str, source: Scope, day_volume: f64, rank: usize) -> TickerItem {
        TickerItem {
            market: Market {
                coin: coin.to_string(),
                price: 100.0,
                prev_day_px: 100.0,
                day_volume,
                funding: 0.0,
                open_interest: 0.0,
                day_high: 0.0,
                day_low: 0.0,
            },
            source,
            rank,
        }
    }

    #[test]
    fn vol7_kinds_and_scores_are_honest() {
        let full = Vol7 { measured_usd: 700.0, coverage_days: 7.0 };
        assert_eq!(full.kind(), Vol7Kind::Measured);
        assert_eq!(full.score(50.0), 700.0);
        // 3.5 days measured at 350 -> 7-day figure 700,
        // labelled partial, never "measured 7 days".
        let part = Vol7 { measured_usd: 350.0, coverage_days: 3.5 };
        assert_eq!(part.kind(), Vol7Kind::Partial);
        assert_eq!(part.score(50.0), 700.0);
        // No history: 24h x 7 estimate.
        let none = Vol7 { measured_usd: 0.0, coverage_days: 0.0 };
        assert_eq!(none.kind(), Vol7Kind::Estimate24h);
        assert_eq!(none.score(50.0), 350.0);
        // A few hours of history is not annualised (a single
        // busy hour would explode the score).
        let thin = Vol7 { measured_usd: 10.0, coverage_days: 0.2 };
        assert_eq!(thin.kind(), Vol7Kind::Estimate24h);
    }

    #[test]
    fn pool_ranks_by_7d_inside_scope() {
        let all = vec![
            item("BTC", Scope::Crypto, 100.0, 1),
            item("ETH", Scope::Crypto, 90.0, 2),
            item("xyz:AAA", Scope::Xyz, 80.0, 3),
            item("xyz:BBB", Scope::Xyz, 10.0, 4),
        ];
        let mut vol7 = std::collections::HashMap::new();
        // ETH has the bigger measured 7-day volume despite
        // the smaller 24h figure: 7-day order wins.
        vol7.insert("BTC".to_string(), Vol7 { measured_usd: 600.0, coverage_days: 7.0 });
        vol7.insert("ETH".to_string(), Vol7 { measured_usd: 900.0, coverage_days: 7.0 });
        vol7.insert("xyz:AAA".to_string(), Vol7 { measured_usd: 500.0, coverage_days: 7.0 });
        // xyz:BBB missing -> 24h x 7 = 70 estimate, last.
        let hl = ripple_pool(&all, &vol7, Scope::Hl, false, &[]);
        let coins: Vec<&str> = hl.iter().map(|r| r.0.market.coin.as_str()).collect();
        assert_eq!(coins, ["ETH", "BTC", "xyz:AAA", "xyz:BBB"]);
        assert_eq!(hl[3].1.kind(), Vol7Kind::Estimate24h);
        // Crypto scope excludes xyz entirely.
        let crypto = ripple_pool(&all, &vol7, Scope::Crypto, false, &[]);
        assert_eq!(crypto.len(), 2);
        assert!(crypto.iter().all(|r| r.0.source == Scope::Crypto));
        // xyz scope ranks inside xyz only.
        let xyz = ripple_pool(&all, &vol7, Scope::Xyz, false, &[]);
        assert_eq!(xyz[0].0.market.coin, "xyz:AAA");
        // Watchlist pool: only watched coins, 7-day order.
        let watch = ripple_pool(
            &all,
            &vol7,
            Scope::Hl,
            true,
            &["xyz:BBB".to_string(), "BTC".to_string()],
        );
        let coins: Vec<&str> = watch.iter().map(|r| r.0.market.coin.as_str()).collect();
        assert_eq!(coins, ["BTC", "xyz:BBB"]);
    }

    #[test]
    fn pool_caps_at_100_without_fake_cells() {
        let all: Vec<TickerItem> = (0..130)
            .map(|i| item(&format!("C{i}"), Scope::Crypto, (130 - i) as f64, i + 1))
            .collect();
        let pool = ripple_pool(&all, &Default::default(), Scope::Hl, false, &[]);
        assert_eq!(pool.len(), 100);
        assert_eq!(pool[0].0.market.coin, "C0");
        assert_eq!(pool[99].0.market.coin, "C99");
        // A short universe stays short -- no filler.
        let few = ripple_pool(&all[..3], &Default::default(), Scope::Hl, false, &[]);
        assert_eq!(few.len(), 3);
    }

    fn candle(ts: i64, close: f64) -> Candle {
        Candle { ts, open: close, high: close, low: close, close, volume: 1.0 }
    }

    #[test]
    fn horizon_changes_from_5m_trunk() {
        // Bars every 5m from t=0; now = 4h05m.
        let now = 245 * 60_000i64;
        let cs: Vec<Candle> = (0..=48)
            .map(|i| candle(i * 300_000, 100.0 + i as f64))
            .collect();
        // 5m ago target 240m: last bar closed by then opens
        // 235m, closes 240m at 147.
        assert_eq!(ripple_ref_close(&cs, now, 5), Some(147.0));
        // 4h ago target 5m: bar opening 0 closes 5m at 100.
        assert_eq!(ripple_ref_close(&cs, now, 240), Some(100.0));
        let ch = ripple_change_pct(110.0, Some(100.0)).unwrap();
        assert!((ch - 10.0).abs() < 1e-9);
        assert_eq!(ripple_change_pct(110.0, None), None);
        // A hole at the reference point reads None, not a
        // stale price from long before.
        let holed: Vec<Candle> = cs
            .iter()
            .filter(|c| c.ts < 200 * 60_000 || c.ts > 240 * 60_000)
            .cloned()
            .collect();
        assert_eq!(ripple_ref_close(&holed, now, 5), None);
        // No history at all.
        assert_eq!(ripple_ref_close(&[], now, 15), None);
    }

    #[test]
    fn amplitude_ranks_ties_and_missing() {
        let changes = [Some(1.0), Some(-3.0), Some(3.0), None, Some(0.5)];
        let ranks = ripple_amplitude_ranks(&changes);
        // -3 and +3 share rank 1 (amplitude), +1 is 3rd.
        assert_eq!(ranks, [Some(3), Some(1), Some(1), None, Some(4)]);
    }

    #[test]
    fn volatility_and_resonance() {
        // A 5m +1% jump scores like a 1h +3.46% drift.
        let jump = [Some(1.0), None, None, None];
        let drift = [None, None, Some(3.4641), None];
        let a = ripple_volatility(&jump).unwrap();
        let b = ripple_volatility(&drift).unwrap();
        assert!((a - b).abs() < 0.01, "{a} vs {b}");
        assert_eq!(ripple_volatility(&[None; 4]), None);
        // Resonance needs all four beyond the dead-band.
        assert_eq!(
            ripple_resonance(&[Some(0.2), Some(0.3), Some(0.4), Some(0.5)]),
            Some(true)
        );
        assert_eq!(
            ripple_resonance(&[Some(-0.2), Some(-0.3), Some(-0.4), Some(-0.5)]),
            Some(false)
        );
        assert_eq!(
            ripple_resonance(&[Some(0.2), Some(-0.3), Some(0.4), Some(0.5)]),
            None
        );
        assert_eq!(
            ripple_resonance(&[Some(0.2), Some(0.3), Some(0.4), None]),
            None
        );
        // Inside the dead-band is not resonance.
        assert_eq!(
            ripple_resonance(&[Some(0.01), Some(0.3), Some(0.4), Some(0.5)]),
            None
        );
    }

    #[test]
    fn direction_basis_and_neutral() {
        // Resonance wins over any single horizon.
        let (d, basis) = ripple_direction(
            &[Some(-0.2), Some(-0.3), Some(-0.4), Some(-0.5)],
            9.0,
        );
        assert_eq!(d, RippleDir::Short);
        assert_eq!(basis, None);
        // Otherwise 1h decides.
        let (d, basis) = ripple_direction(
            &[Some(2.0), Some(1.0), Some(-0.5), Some(0.3)],
            9.0,
        );
        assert_eq!(d, RippleDir::Short);
        assert_eq!(basis, Some(2));
        // Near-zero 1h is neutral even if 5m jumped.
        let (d, _) = ripple_direction(
            &[Some(2.0), Some(1.0), Some(0.05), Some(0.3)],
            9.0,
        );
        assert_eq!(d, RippleDir::Neutral);
        // No horizon data: 24h fallback.
        let (d, basis) = ripple_direction(&[None; 4], -2.0);
        assert_eq!(d, RippleDir::Short);
        assert_eq!(basis, None);
    }

    #[test]
    fn sort_order_never_renumbers_true_rank() {
        let vol7 = [300.0, 200.0, 100.0];
        let day = [30.0, 90.0, 60.0];
        let changes = [
            [Some(0.1), None, None, None],
            [Some(-2.0), None, None, None],
            [None, None, None, None],
        ];
        let vol = [Some(0.3), Some(2.0), None];
        // Volatility: coin1, coin0, missing last.
        assert_eq!(
            ripple_display_order(3, RippleSort::Volatility, &vol7, &day, &changes, &vol),
            [1, 0, 2]
        );
        // 24h volume order differs; pool indices (true
        // 7-day ranks) are untouched by display order.
        assert_eq!(
            ripple_display_order(3, RippleSort::Vol24h, &vol7, &day, &changes, &vol),
            [1, 2, 0]
        );
        // Horizon amplitude: |-2| first, missing last.
        assert_eq!(
            ripple_display_order(3, RippleSort::Horizon(0), &vol7, &day, &changes, &vol),
            [1, 0, 2]
        );
        assert_eq!(
            ripple_display_order(3, RippleSort::Vol7d, &vol7, &day, &changes, &vol),
            [0, 1, 2]
        );
        // Sort stepping clamps at both ends (wheel rule).
        assert_eq!(RippleSort::Volatility.stepped(-1), RippleSort::Volatility);
        assert_eq!(RippleSort::Horizon(3).stepped(1), RippleSort::Horizon(3));
        assert_eq!(RippleSort::Volatility.stepped(1), RippleSort::Vol7d);
    }

    #[test]
    fn raffle_is_volatility_weighted_and_deterministic() {
        assert_eq!(ripple_raffle_weight(None), 1.0);
        assert_eq!(ripple_raffle_weight(Some(3.0)), 4.0);
        let w = [1.0, 3.0];
        assert_eq!(ripple_raffle_pick(&w, 0.0), Some(0));
        assert_eq!(ripple_raffle_pick(&w, 0.24), Some(0));
        assert_eq!(ripple_raffle_pick(&w, 0.26), Some(1));
        assert_eq!(ripple_raffle_pick(&w, 0.999), Some(1));
        assert_eq!(ripple_raffle_pick(&[], 0.5), None);
    }

    #[test]
    fn ripple_rings_are_deterministic_and_fade() {
        let a = ripple_rings(1.234, 3);
        let b = ripple_rings(1.234, 3);
        assert_eq!(a, b);
        for (radius, alpha) in &a {
            assert!(*radius >= 0.0 && *radius < 1.0);
            assert!(*alpha >= 0.0 && *alpha <= 1.0);
        }
        // One period later the pattern repeats exactly.
        let c = ripple_rings(1.234 + 2.8, 3);
        for ((r1, a1), (r2, a2)) in a.iter().zip(c.iter()) {
            assert!((r1 - r2).abs() < 1e-6);
            assert!((a1 - a2).abs() < 1e-6);
        }
        // Rings are phase-spread, not stacked.
        assert!(a[0].0 != a[1].0 && a[1].0 != a[2].0);
    }
}

/// Violent-move shake (2.10.51, Yip: 有劇烈波動就震動 /
/// wall也震動): one trigger rule for Grid Ripple and the
/// Wall. The existing 1m anomaly threshold is
/// |move| >= 0.30% (ANOMALY_MOVE_PCT, glow frame only);
/// scaled by sqrt(minutes) it gives the per-horizon
/// anomaly line (5m 0.67%, 15m 1.16%, 1h 2.32%, 4h
/// 4.65%). A move is "violent" -- and shakes -- at 1.5x
/// that line (Wall 1m >= 0.45%, Ripple 5m >= 1.01% /
/// 15m >= 1.74% / 1h >= 3.49% / 4h >= 6.97%). Thresholds
/// are uncalibrated and labelled as such.
pub const SHAKE_RATIO: f64 = 1.5;
/// At most this many cells shake at once per page (the
/// strongest ones), so a market-wide move never turns
/// the whole grid unreadable.
pub const SHAKE_MAX_CELLS: usize = 4;
/// Shake amplitude cap in points: visible, never wild,
/// never pushing into the 8px grid gap.
pub const SHAKE_MAX_PX: f32 = 2.5;

/// Violent-move strength: max over horizons of
/// |change| / scaled-anomaly-threshold. >= SHAKE_RATIO
/// shakes. `moves` is (horizon minutes, change %).
pub fn shake_strength(moves: &[(i64, f64)]) -> f64 {
    moves
        .iter()
        .map(|(min, pct)| {
            let thr = ANOMALY_MOVE_PCT as f64 * (*min as f64).sqrt();
            if thr > 0.0 { pct.abs() / thr } else { 0.0 }
        })
        .fold(0.0f64, f64::max)
}

/// Shake amplitude in points for a strength: 0 below the
/// violent line, then growing with strength, capped.
pub fn shake_amplitude(strength: f64) -> f32 {
    // 1e-6 tolerance: the 0.30% anomaly constant is f32,
    // so an exact 0.45% 1m move lands a hair under 1.5x.
    if strength < SHAKE_RATIO - 1e-6 {
        0.0
    } else {
        (0.8 + (strength - SHAKE_RATIO) as f32 * 0.9).min(SHAKE_MAX_PX)
    }
}

/// Which of the page's cells shake: the strongest
/// SHAKE_MAX_CELLS at/over the violent line. Returns
/// per-cell amplitude (0 = still).
pub fn shake_amplitudes(strengths: &[f64]) -> Vec<f32> {
    let mut ranked: Vec<usize> = (0..strengths.len())
        .filter(|&i| strengths[i] >= SHAKE_RATIO - 1e-6)
        .collect();
    ranked.sort_by(|&a, &b| {
        strengths[b]
            .partial_cmp(&strengths[a])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.cmp(&b))
    });
    let mut out = vec![0.0f32; strengths.len()];
    for &i in ranked.iter().take(SHAKE_MAX_CELLS) {
        out[i] = shake_amplitude(strengths[i]);
    }
    out
}

#[cfg(test)]
mod shake_tests {
    use super::*;

    #[test]
    fn shake_trigger_scales_from_1m_anomaly() {
        // Wall: 1m anomaly 0.30% glows only; violent at
        // 1.5x = 0.45% shakes.
        assert!(shake_strength(&[(1, 0.30)]) < SHAKE_RATIO);
        assert!(shake_amplitude(shake_strength(&[(1, -0.45)])) > 0.0);
        // Ripple horizons scale by sqrt(minutes).
        assert!(shake_strength(&[(5, 0.9)]) < SHAKE_RATIO);
        assert!(shake_strength(&[(5, 1.05)]) >= SHAKE_RATIO);
        assert!(shake_strength(&[(240, 6.0)]) < SHAKE_RATIO);
        assert!(shake_strength(&[(240, 7.2)]) >= SHAKE_RATIO);
        // Any one horizon can trigger.
        assert!(
            shake_strength(&[(5, 0.1), (15, 0.2), (60, 3.6), (240, 1.0)])
                >= SHAKE_RATIO
        );
        assert_eq!(shake_strength(&[]), 0.0);
    }

    #[test]
    fn shake_amplitude_capped_and_cell_count_limited() {
        assert_eq!(shake_amplitude(1.49), 0.0);
        assert!(shake_amplitude(1.5) >= 0.8);
        assert_eq!(shake_amplitude(100.0), SHAKE_MAX_PX);
        // Six violent cells: only the strongest four shake.
        let strengths = [2.0, 5.0, 1.6, 4.0, 3.0, 1.0];
        let amps = shake_amplitudes(&strengths);
        assert_eq!(amps.iter().filter(|a| **a > 0.0).count(), 4);
        assert_eq!(amps[2], 0.0); // weakest violent stays still
        assert_eq!(amps[5], 0.0); // below the line
        assert!(amps.iter().all(|a| *a <= SHAKE_MAX_PX));
    }
}

/// Grid Ripple scope (2.10.51, Yip: tab 2 頂部移除1 /
/// 用Hover): the Ripple top selector carries only
/// Crypto / xyz / watchlist -- no HL combined pool on
/// this page. Other pages keep 1 HL / 2 Crypto / 3 xyz /
/// 4 watchlist unchanged. Entering Ripple while the
/// shared scope is HL therefore reads as Crypto here
/// (the shared scope itself is not mutated, so Wall
/// still returns to HL); watchlist wins as on the Wall.
/// Returns (effective scope, watch).
pub fn ripple_effective_scope(scope: Scope, watch: bool) -> (Scope, bool) {
    if watch {
        (scope, true)
    } else if scope == Scope::Hl {
        (Scope::Crypto, false)
    } else {
        (scope, false)
    }
}

/// Market-state indices offered on the Ripple top
/// selector (1 Crypto / 2 xyz in Scope::index terms,
/// 3 watchlist). Index 0 (HL combined) is absent by
/// design on this page only.
pub const RIPPLE_SCOPE_STATES: [usize; 3] = [1, 2, 3];

#[cfg(test)]
mod scope_tests {
    use super::*;

    #[test]
    fn ripple_scope_has_no_hl_combined() {
        assert_eq!(
            ripple_effective_scope(Scope::Hl, false),
            (Scope::Crypto, false)
        );
        assert_eq!(
            ripple_effective_scope(Scope::Crypto, false),
            (Scope::Crypto, false)
        );
        assert_eq!(
            ripple_effective_scope(Scope::Xyz, false),
            (Scope::Xyz, false)
        );
        assert_eq!(
            ripple_effective_scope(Scope::Hl, true),
            (Scope::Hl, true)
        );
        assert_eq!(RIPPLE_SCOPE_STATES, [1, 2, 3]);
        assert!(!RIPPLE_SCOPE_STATES.contains(&0));
    }
}

/// Reference close from in-memory candles (the existing
/// Wall/Single trunk) when the DB 5m reference is not
/// loaded yet: close of the last bar that had fully
/// closed by now-horizon, with the same one-bar hole
/// tolerance as the DB path. Zero extra REST -- this
/// only reads candles already in memory.
pub fn ripple_ref_from_candles(
    bars: &[(i64, f64)],
    now_ms: i64,
    horizon_min: i64,
) -> Option<f64> {
    if bars.len() < 2 {
        return None;
    }
    let interval = bars[1].0 - bars[0].0;
    if interval <= 0 {
        return None;
    }
    let target = now_ms - horizon_min * 60_000;
    let mut best: Option<(i64, f64)> = None;
    for &(ts, close) in bars {
        if ts + interval <= target {
            best = Some((ts, close));
        } else {
            break;
        }
    }
    let (ts, close) = best?;
    if target - (ts + interval) > interval {
        return None;
    }
    if close > 0.0 {
        Some(close)
    } else {
        None
    }
}

#[cfg(test)]
mod ref_candle_tests {
    use super::*;

    #[test]
    fn ref_from_memory_candles() {
        // 15m bars ending at t=100 (minutes, in ms).
        let bars: Vec<(i64, f64)> = (0..20i64)
            .map(|i| (i * 900_000, 100.0 + i as f64))
            .collect();
        let now = 20 * 900_000;
        // 1h ago target = bar 16 close time; ref = bar 15.
        assert_eq!(
            ripple_ref_from_candles(&bars, now, 60),
            Some(115.0)
        );
        // 4h ago target is bar 3's close.
        assert_eq!(
            ripple_ref_from_candles(&bars, now, 240),
            Some(103.0)
        );
        assert_eq!(ripple_ref_from_candles(&[], now, 5), None);
    }
}
