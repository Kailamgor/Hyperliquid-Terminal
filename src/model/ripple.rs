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

/// Top-N pool indices by raffle (draw) weight (2.10.66
/// event-card Top 5 list): highest weight first, ties
/// keep pool-rank order so the list is stable between
/// draws. Same weights the 5s draw itself uses -- the
/// list is the draw pool's head, not a second ranking.
pub fn ripple_top_by_weight(weights: &[f64], n: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..weights.len()).collect();
    order.sort_by(|&a, &b| {
        weights[b]
            .partial_cmp(&weights[a])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.cmp(&b))
    });
    order.truncate(n);
    order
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

}

/// Violent-move line (2.10.51 trigger, shake removed
/// 2.10.57 Yip: 不要震動 -- neither Grid Ripple nor the
/// Wall offsets cell content any more; the cell wave /
/// Wall light pulse / alarm card / glow frame stay).
/// One trigger rule for the alarm classification and
/// the Wall light pulse: the existing 1m anomaly
/// threshold is |move| >= 0.30% (ANOMALY_MOVE_PCT, glow
/// frame only); scaled by sqrt(minutes) it gives the
/// per-horizon anomaly line (5m 0.67%, 15m 1.16%,
/// 1h 2.32%, 4h 4.65%). A move is "violent" at 1.5x
/// that line (Wall 1m >= 0.45%, Ripple 5m >= 1.01% /
/// 15m >= 1.74% / 1h >= 3.49% / 4h >= 6.97%).
/// Thresholds are uncalibrated and labelled as such.
pub const VIOLENT_RATIO: f64 = 1.5;

/// Violent-move strength: max over horizons of
/// |change| / scaled-anomaly-threshold. >= VIOLENT_RATIO
/// is violent. `moves` is (horizon minutes, change %).
pub fn violent_strength(moves: &[(i64, f64)]) -> f64 {
    moves
        .iter()
        .map(|(min, pct)| {
            let thr = ANOMALY_MOVE_PCT as f64 * (*min as f64).sqrt();
            if thr > 0.0 { pct.abs() / thr } else { 0.0 }
        })
        .fold(0.0f64, f64::max)
}

#[cfg(test)]
mod violent_tests {
    use super::*;

    #[test]
    fn violent_line_scales_from_1m_anomaly() {
        // Wall: 1m anomaly 0.30% glows only; violent at
        // 1.5x = 0.45% (light pulse, no shake).
        assert!(violent_strength(&[(1, 0.30)]) < VIOLENT_RATIO);
        assert!(violent_strength(&[(1, -0.45)]) >= VIOLENT_RATIO - 1e-6);
        // Ripple horizons scale by sqrt(minutes).
        assert!(violent_strength(&[(5, 0.9)]) < VIOLENT_RATIO);
        assert!(violent_strength(&[(5, 1.05)]) >= VIOLENT_RATIO);
        assert!(violent_strength(&[(240, 6.0)]) < VIOLENT_RATIO);
        assert!(violent_strength(&[(240, 7.2)]) >= VIOLENT_RATIO);
        // Any one horizon can trigger.
        assert!(
            violent_strength(&[(5, 0.1), (15, 0.2), (60, 3.6), (240, 1.0)])
                >= VIOLENT_RATIO
        );
        assert_eq!(violent_strength(&[]), 0.0);
    }
}

/// Grid Ripple scope (2.10.57, Yip: 漣漪牆左上角 Hoover
/// 用翻原本嗰一套 + 呢個列表向上移動 1 HL 406): the
/// Ripple header top row is the four-cell market
/// selector again -- 1 HL / 2 Crypto / 3 xyz /
/// 4 watchlist with counts, click picks, hover wheel
/// steps with end stops, 1/2/3/4 keys, hover alone
/// never switches. The
/// 2.10.51/52 three-cell hover-to-switch selector (no
/// 1 HL, HL silently read as Crypto) is retired: the
/// effective scope is the true shared scope, so 1 HL is
/// the real combined Crypto+xyz pool (7-day-volume
/// top 100 across both). Watchlist still wins over
/// scope, mirroring the Wall pool. Returns (scope, watch).
pub fn ripple_effective_scope(scope: Scope, watch: bool) -> (Scope, bool) {
    (scope, watch)
}

#[cfg(test)]
mod scope_tests {
    use super::*;

    #[test]
    fn ripple_scope_is_the_true_scope_including_hl() {
        // 2.10.57: 1 HL is back and means the real
        // combined pool -- never silently Crypto.
        assert_eq!(
            ripple_effective_scope(Scope::Hl, false),
            (Scope::Hl, false)
        );
        assert_eq!(
            ripple_effective_scope(Scope::Crypto, false),
            (Scope::Crypto, false)
        );
        assert_eq!(
            ripple_effective_scope(Scope::Xyz, false),
            (Scope::Xyz, false)
        );
        // Watchlist still wins over scope.
        assert_eq!(
            ripple_effective_scope(Scope::Hl, true),
            (Scope::Hl, true)
        );
        assert_eq!(
            ripple_effective_scope(Scope::Crypto, true),
            (Scope::Crypto, true)
        );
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

/// Short-horizon opportunity alarms (2.10.53, Yip:
/// grip ripple 的 1h 內有順勢 反向劇烈波動 等類似的
/// 就出警報觸發 ripple / 是短線 1-4h 內有交易機會
/// 的提示): classification + cooldown for violent moves
/// inside the last hour, read as a short-term (1-4h)
/// opportunity hint -- never an entry signal, never a
/// promise that an opportunity exists, no entry price /
/// stop / size anywhere. Pure logic over the existing
/// 5m/15m/1h/4h changes; zero extra fetch.
///
/// "Violent" is the violent line above: a horizon is
/// violent at VIOLENT_RATIO (1.5x) its sqrt(minutes)-scaled
/// anomaly threshold (5m >= ~1.01%, 15m >= ~1.74%,
/// 1h >= ~3.49%). The 1h change is the trend reference:
/// |1h| >= ALARM_TREND_MIN_PCT reads as a trend, flatter
/// than that the hour has no direction to follow or fight.
/// All thresholds uncalibrated, labelled as such in the UI.
pub const ALARM_TREND_MIN_PCT: f64 = 0.30;
/// Same coin + same kind + same direction re-alerts at
/// most once per cooldown. 15 minutes fits the 1-4h
/// horizon: this is a short-term hint, not a tick alarm,
/// so one wave must not re-fire on every refresh.
pub const ALARM_COOLDOWN_MS: i64 = 15 * 60_000;
/// A direction flip / kind change, or a strength
/// escalation of ALARM_ESCALATION_FACTOR, may re-alert
/// sooner -- but never inside this floor, so chop around
/// the line cannot spam either.
pub const ALARM_ESCALATION_MIN_MS: i64 = 5 * 60_000;
pub const ALARM_ESCALATION_FACTOR: f64 = 1.5;
/// At most this many alarm ripples animate at once (the
/// strongest); further candidates wait for a free slot
/// instead of lighting up the whole grid at once.
pub const ALARM_MAX_SOURCES: usize = 3;
/// How long a fired alarm's cell wave runs (two waves,
/// see RippleTierSpec). The alert card stays readable
/// longer; the wave does not.
pub const ALARM_RIPPLE_MS: i64 = 3_600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RippleAlarmKind {
    /// Short horizon violent in the 1h trend direction:
    /// short-term continuation hint along the trend.
    Trend,
    /// Short horizon violent against the 1h trend:
    /// short-term rebound / pullback hint against it.
    Counter,
    /// Short horizon violent while the 1h is flat
    /// (|1h| < trend line): a breakout from a quiet hour.
    Breakout,
    /// All four horizons resonate and at least one of
    /// 5m/15m/1h is violent: aligned violent move.
    Resonance,
    /// The 1h itself is violent but no short horizon is:
    /// an extreme hour with no fresh short push yet.
    HourExtreme,
}

impl RippleAlarmKind {
    /// Tie-break priority when strengths are equal:
    /// aligned resonance first, then the reversal read
    /// (counter), then continuation, breakout, hour-only.
    pub fn priority(self) -> u8 {
        match self {
            RippleAlarmKind::Resonance => 4,
            RippleAlarmKind::Counter => 3,
            RippleAlarmKind::Trend => 2,
            RippleAlarmKind::Breakout => 1,
            RippleAlarmKind::HourExtreme => 0,
        }
    }
}

/// One classified alarm candidate. `up` is the violent
/// move's direction (the short push, or the hour for
/// HourExtreme); `strength` is the strongest violent
/// horizon's ratio to its anomaly line (>= VIOLENT_RATIO);
/// `trigger_horizon` indexes RIPPLE_HORIZONS_MIN.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RippleAlarm {
    pub kind: RippleAlarmKind,
    pub up: bool,
    pub strength: f64,
    pub trigger_horizon: usize,
}

fn alarm_ratio(horizon: usize, pct: f64) -> f64 {
    let thr = ANOMALY_MOVE_PCT as f64
        * (RIPPLE_HORIZONS_MIN[horizon] as f64).sqrt();
    if thr > 0.0 { pct.abs() / thr } else { 0.0 }
}

fn alarm_violent(ratio: f64) -> bool {
    // f32-constant tolerance: an exact 0.45% 1m move
    // lands a hair under 1.5x the f32 anomaly constant.
    ratio >= VIOLENT_RATIO - 1e-6
}

/// Classify one coin's horizon changes. The 1h change is
/// required: without it trend/counter cannot be told
/// apart, so missing 1h data never alarms (no fake
/// alerts from partial history). Missing short horizons
/// only remove those triggers; a violent 1h alone still
/// classifies as HourExtreme.
pub fn ripple_alarm(changes: &[Option<f64>; 4]) -> Option<RippleAlarm> {
    let hour = changes[2]?;
    let hour_ratio = alarm_ratio(2, hour);
    // Strongest violent short horizon (5m / 15m), if any.
    let mut short: Option<(usize, f64, f64)> = None; // (h, pct, ratio)
    for h in 0..2usize {
        if let Some(v) = changes[h] {
            let ratio = alarm_ratio(h, v);
            if alarm_violent(ratio)
                && short.map(|(_, _, r)| ratio > r).unwrap_or(true)
            {
                short = Some((h, v, ratio));
            }
        }
    }
    // Resonance first: four aligned horizons with a
    // violent push inside the hour is its own read, not
    // just "trend".
    if let Some(up) = ripple_resonance(changes) {
        let mut best: Option<(usize, f64)> = None;
        for h in 0..3usize {
            if let Some(v) = changes[h] {
                let ratio = alarm_ratio(h, v);
                if alarm_violent(ratio)
                    && best.map(|(_, r)| ratio > r).unwrap_or(true)
                {
                    best = Some((h, ratio));
                }
            }
        }
        if let Some((h, ratio)) = best {
            return Some(RippleAlarm {
                kind: RippleAlarmKind::Resonance,
                up,
                strength: ratio,
                trigger_horizon: h,
            });
        }
    }
    if let Some((h, v, ratio)) = short {
        let up = v > 0.0;
        let kind = if hour.abs() < ALARM_TREND_MIN_PCT {
            RippleAlarmKind::Breakout
        } else if (hour > 0.0) == up {
            RippleAlarmKind::Trend
        } else {
            RippleAlarmKind::Counter
        };
        return Some(RippleAlarm {
            kind,
            up,
            strength: ratio,
            trigger_horizon: h,
        });
    }
    if alarm_violent(hour_ratio) {
        return Some(RippleAlarm {
            kind: RippleAlarmKind::HourExtreme,
            up: hour > 0.0,
            strength: hour_ratio,
            trigger_horizon: 2,
        });
    }
    None
}

/// Order alarm candidates strongest-first (kind priority
/// breaks ties, pool index last) and cap the count, so a
/// market-wide move shows the strongest few ripples, not
/// a grid full of rings. Input is (pool index, alarm);
/// output is pool indices in firing order.
pub fn ripple_alarm_select(
    candidates: &[(usize, RippleAlarm)],
    max: usize,
) -> Vec<usize> {
    let mut ranked: Vec<&(usize, RippleAlarm)> = candidates.iter().collect();
    ranked.sort_by(|a, b| {
        b.1.strength
            .partial_cmp(&a.1.strength)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(b.1.kind.priority().cmp(&a.1.kind.priority()))
            .then(a.0.cmp(&b.0))
    });
    ranked.iter().take(max).map(|c| c.0).collect()
}

/// Per-coin cooldown / dedup gate. Time is passed in
/// (epoch ms) so the logic is pure and testable; the UI
/// owns the clock. A rejected candidate does not move
/// the recorded fire time -- the cooldown runs from the
/// alert the user actually saw, never slides forward on
/// every refresh and starves the next real alert.
#[derive(Default)]
pub struct RippleAlarmGate {
    last: std::collections::HashMap<String, (RippleAlarmKind, bool, i64, f64)>,
}

impl RippleAlarmGate {
    pub fn new() -> Self {
        Self::default()
    }

    /// Decide whether `alarm` for `coin` may fire at
    /// `now_ms`; records the fire when admitted.
    pub fn admit(&mut self, coin: &str, alarm: &RippleAlarm, now_ms: i64) -> bool {
        // Keep the map bounded over a long session: entries
        // far past any cooldown carry no information.
        if self.last.len() > 512 {
            self.last
                .retain(|_, (_, _, at, _)| now_ms - *at < ALARM_COOLDOWN_MS * 4);
        }
        let fire = match self.last.get(coin) {
            None => true,
            Some(&(kind, up, at, strength)) => {
                let age = now_ms - at;
                if kind == alarm.kind && up == alarm.up {
                    age >= ALARM_COOLDOWN_MS
                        || (age >= ALARM_ESCALATION_MIN_MS
                            && alarm.strength
                                >= strength * ALARM_ESCALATION_FACTOR)
                } else {
                    // Flip / kind change is a new read, but
                    // chop inside the floor stays silent.
                    age >= ALARM_ESCALATION_MIN_MS
                }
            }
        };
        if fire {
            self.last.insert(
                coin.to_string(),
                (alarm.kind, alarm.up, now_ms, alarm.strength),
            );
        }
        fire
    }
}

/// Whether a fired alarm's ripple rings are still
/// running at `now_ms`.
pub fn ripple_alarm_rippling(fired_ms: i64, now_ms: i64) -> bool {
    let age = now_ms - fired_ms;
    (0..ALARM_RIPPLE_MS).contains(&age)
}

#[cfg(test)]
mod alarm_tests {
    use super::*;

    // Violent lines: 5m ~1.01%, 15m ~1.74%, 1h ~3.49%.

    #[test]
    fn trend_violent_same_direction_as_hour() {
        // 1h up trend, fresh 5m violent push up (4h the
        // other way, so this is trend, not resonance).
        let a = ripple_alarm(&[Some(1.3), Some(0.8), Some(2.2), Some(-1.0)])
            .expect("trend alarm");
        assert_eq!(a.kind, RippleAlarmKind::Trend);
        assert!(a.up);
        assert_eq!(a.trigger_horizon, 0);
        assert!(a.strength >= VIOLENT_RATIO);
        // Down version: 15m violent down inside a down hour.
        let a = ripple_alarm(&[Some(-0.4), Some(-2.1), Some(-2.6), Some(0.8)])
            .expect("trend down alarm");
        assert_eq!(a.kind, RippleAlarmKind::Trend);
        assert!(!a.up);
        assert_eq!(a.trigger_horizon, 1);
    }

    #[test]
    fn counter_violent_against_hour() {
        // 1h up, 5m violent down: pullback read.
        let a = ripple_alarm(&[Some(-1.4), Some(-0.9), Some(2.2), Some(3.0)])
            .expect("counter alarm");
        assert_eq!(a.kind, RippleAlarmKind::Counter);
        assert!(!a.up);
        // 1h down, 15m violent up: rebound read.
        let a = ripple_alarm(&[Some(0.3), Some(2.0), Some(-1.8), Some(-2.0)])
            .expect("counter up alarm");
        assert_eq!(a.kind, RippleAlarmKind::Counter);
        assert!(a.up);
    }

    #[test]
    fn breakout_resonance_and_hour_extreme() {
        // Flat hour, violent 5m: breakout, not trend.
        let a = ripple_alarm(&[Some(1.2), Some(0.5), Some(0.1), Some(-0.4)])
            .expect("breakout alarm");
        assert_eq!(a.kind, RippleAlarmKind::Breakout);
        assert!(a.up);
        // Four aligned + violent short: resonance wins
        // over plain trend.
        let a = ripple_alarm(&[Some(1.3), Some(2.0), Some(3.8), Some(5.0)])
            .expect("resonance alarm");
        assert_eq!(a.kind, RippleAlarmKind::Resonance);
        assert!(a.up);
        // Violent 1h, quiet shorts: hour extreme only.
        let a = ripple_alarm(&[Some(0.2), Some(0.6), Some(-3.8), Some(-4.0)])
            .expect("hour extreme alarm");
        assert_eq!(a.kind, RippleAlarmKind::HourExtreme);
        assert!(!a.up);
        assert_eq!(a.trigger_horizon, 2);
    }

    #[test]
    fn not_violent_enough_never_alarms() {
        // Every horizon moving, none violent: silent.
        assert_eq!(
            ripple_alarm(&[Some(0.9), Some(1.5), Some(3.0), Some(6.0)]),
            None
        );
        // Resonance without a violent push is a frame,
        // not an alarm.
        assert_eq!(
            ripple_alarm(&[Some(0.2), Some(0.4), Some(0.9), Some(1.5)]),
            None
        );
        assert_eq!(ripple_alarm(&[Some(0.0); 4]), None);
    }

    #[test]
    fn missing_data_never_alarms() {
        // No 1h reference: trend/counter cannot be told
        // apart, so even a huge 5m stays silent.
        assert_eq!(
            ripple_alarm(&[Some(3.0), Some(4.0), None, Some(5.0)]),
            None
        );
        assert_eq!(ripple_alarm(&[None; 4]), None);
        // Shorts missing but 1h violent: hour extreme is
        // still an honest read.
        let a = ripple_alarm(&[None, None, Some(4.0), None])
            .expect("hour extreme from 1h alone");
        assert_eq!(a.kind, RippleAlarmKind::HourExtreme);
        // One short present is enough to classify.
        let a = ripple_alarm(&[None, Some(-2.0), Some(1.5), None])
            .expect("counter from 15m alone");
        assert_eq!(a.kind, RippleAlarmKind::Counter);
    }

    fn alarm(kind: RippleAlarmKind, up: bool, strength: f64) -> RippleAlarm {
        RippleAlarm { kind, up, strength, trigger_horizon: 0 }
    }

    #[test]
    fn cooldown_dedups_same_wave() {
        let mut gate = RippleAlarmGate::new();
        let a = alarm(RippleAlarmKind::Trend, true, 2.0);
        assert!(gate.admit("BTC", &a, 0));
        // Same wave on later refreshes: silent, and the
        // rejections do not slide the cooldown forward.
        assert!(!gate.admit("BTC", &a, 60_000));
        assert!(!gate.admit("BTC", &a, ALARM_COOLDOWN_MS - 1));
        assert!(gate.admit("BTC", &a, ALARM_COOLDOWN_MS));
        // Another coin is independent.
        assert!(gate.admit("ETH", &a, 60_000));
    }

    #[test]
    fn escalation_and_flip_realert_after_floor() {
        let mut gate = RippleAlarmGate::new();
        let a = alarm(RippleAlarmKind::Trend, true, 2.0);
        assert!(gate.admit("BTC", &a, 0));
        // Stronger but inside the 5m floor: still silent.
        let big = alarm(RippleAlarmKind::Trend, true, 3.5);
        assert!(!gate.admit("BTC", &big, ALARM_ESCALATION_MIN_MS - 1));
        // 1.5x escalation after the floor re-alerts.
        assert!(gate.admit("BTC", &big, ALARM_ESCALATION_MIN_MS));
        // A flip is a new read after the floor...
        let flip = alarm(RippleAlarmKind::Counter, false, 2.0);
        assert!(!gate.admit(
            "BTC",
            &flip,
            ALARM_ESCALATION_MIN_MS + ALARM_ESCALATION_MIN_MS - 1
        ));
        assert!(gate.admit(
            "BTC",
            &flip,
            ALARM_ESCALATION_MIN_MS + ALARM_ESCALATION_MIN_MS
        ));
        // Modest strengthening (under 1.5x) waits for the
        // full cooldown.
        let mut gate = RippleAlarmGate::new();
        assert!(gate.admit("SOL", &a, 0));
        let mild = alarm(RippleAlarmKind::Trend, true, 2.5);
        assert!(!gate.admit("SOL", &mild, ALARM_ESCALATION_MIN_MS));
        assert!(gate.admit("SOL", &mild, ALARM_COOLDOWN_MS));
    }

    #[test]
    fn select_caps_at_strongest_with_priority_ties() {
        let cands = vec![
            (0, alarm(RippleAlarmKind::Trend, true, 2.0)),
            (1, alarm(RippleAlarmKind::Counter, false, 3.0)),
            (2, alarm(RippleAlarmKind::Resonance, true, 2.0)),
            (3, alarm(RippleAlarmKind::Breakout, true, 4.0)),
            (4, alarm(RippleAlarmKind::HourExtreme, true, 1.6)),
        ];
        // Strongest first; the 2.0 tie goes to resonance
        // over trend; capped at ALARM_MAX_SOURCES.
        assert_eq!(
            ripple_alarm_select(&cands, ALARM_MAX_SOURCES),
            [3, 1, 2]
        );
        assert!(ripple_alarm_select(&[], 3).is_empty());
    }

    #[test]
    fn ripple_window_is_bounded() {
        assert!(ripple_alarm_rippling(1_000, 1_000));
        assert!(ripple_alarm_rippling(1_000, 1_000 + ALARM_RIPPLE_MS - 1));
        assert!(!ripple_alarm_rippling(1_000, 1_000 + ALARM_RIPPLE_MS));
        assert!(!ripple_alarm_rippling(1_000, 999));
    }
}

/// Two ripple tiers (2.10.53 tiers, 2.10.54 cell-wave
/// drawing, Yip: 不是這種 事grip ripple uiux 裡面看):
/// Wall 1m violent = light tier (instant-move nudge, no
/// alert card); Grid Ripple 1h trend/counter violent =
/// alarm tier (short-term 1-4h opportunity hint, alert
/// card + cell marker).
///
/// The ripple is a wave travelling through the GRID
/// itself, never circles drawn over the cells: the
/// source cell lights first (semantic frame glow + pale
/// fill pulse, radius 8 on the cell rect, solid 2px
/// inset outline marking the origin), then each
/// Manhattan step of neighbours lights after
/// `ring_delay_ms`, weaker per step, and fades. Only
/// the frame and the fill move -- text and numbers stay
/// fully readable for the whole wave (effects never
/// cover data; the frame is one concept).
///
/// The tiers are separated by a hard gap on every visual
/// dimension -- spread rings, waves, duration, frame
/// width, peak alpha -- so they read apart at a glance,
/// in a screenshot, and without relying on colour
/// alone. Within a tier the peak alpha scales a little
/// with strength, capped so the light tier can never
/// grow into the alarm tier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RippleTier {
    Light,
    Alarm,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RippleTierSpec {
    /// Manhattan steps of neighbours the wave reaches
    /// beyond the source cell. Light: 0 (own cell only,
    /// never spreads). Alarm: 3.
    pub spread_rings: usize,
    /// Delay before each successive step lights.
    pub ring_delay_ms: i64,
    /// Total wave run time, all waves included.
    pub duration_ms: i64,
    pub waves: usize,
    /// Source-cell frame width at peak, px.
    pub border_px: f32,
    /// Peak frame alpha at the source, 0..=255.
    pub border_alpha: f32,
    /// Peak fill (pale tint) alpha at the source.
    pub fill_alpha: f32,
    /// Whether this tier carries alert information
    /// (card + cell marker). Light: no. Alarm: yes.
    pub alert_info: bool,
}

pub fn ripple_tier_spec(tier: RippleTier) -> RippleTierSpec {
    match tier {
        // Own cell only: one soft frame/fill pulse inside
        // a second, no spread, no alert info -- a nudge.
        RippleTier::Light => RippleTierSpec {
            spread_rings: 0,
            ring_delay_ms: 0,
            duration_ms: WALL_LIGHT_RIPPLE_MS,
            waves: 1,
            border_px: 1.5,
            border_alpha: 110.0,
            fill_alpha: 26.0,
            alert_info: false,
        },
        // Source lights strongest and longest, then the
        // wave steps outward cell by cell, two waves
        // over ~3.6s, with the alert card + cell marker.
        // Propagation follows the spring page grid
        // ripple (2.10.57 reference: Manhattan distance,
        // per-step delay, peak at 35% of the pulse --
        // adapted, not copied: 75ms/step here vs their
        // 55ms on 40 tiny cells, spread capped at 3
        // steps with decaying gain instead of the whole
        // grid at equal strength, so the source stays
        // unambiguous over data cells; no scale transform
        // -- content never moves or distorts).
        RippleTier::Alarm => RippleTierSpec {
            spread_rings: 3,
            ring_delay_ms: 75,
            duration_ms: ALARM_RIPPLE_MS,
            waves: 2,
            border_px: 2.6,
            border_alpha: 210.0,
            fill_alpha: 52.0,
            alert_info: true,
        },
    }
}

/// Strength scaling inside a tier: (border_alpha,
/// fill_alpha) peaks at the source cell for a violent
/// strength (>= VIOLENT_RATIO). Both capped per tier with
/// a hard gap between tiers -- light max border alpha
/// 110 / fill 26 stays under alarm min 168 / 41.6.
pub fn ripple_tier_peak(tier: RippleTier, strength: f64) -> (f32, f32) {
    let spec = ripple_tier_spec(tier);
    // 0 at the violent line, 1 at 3x the anomaly line.
    let t = ((strength - VIOLENT_RATIO) / (3.0 - VIOLENT_RATIO)).clamp(0.0, 1.0) as f32;
    match tier {
        RippleTier::Light => (
            spec.border_alpha * (0.7 + 0.3 * t),
            spec.fill_alpha * (0.7 + 0.3 * t),
        ),
        RippleTier::Alarm => (
            spec.border_alpha * (0.8 + 0.2 * t),
            spec.fill_alpha * (0.8 + 0.2 * t),
        ),
    }
}

/// Cell-wave intensity 0..=1 for one cell at Manhattan
/// `distance` from the source (spring grid-ripple
/// propagation, 2.10.57), `age_ms` after the trigger
/// fired. Pure function of time -- no state.
///
/// Each wave lights the source first, then step d after
/// d * ring_delay_ms (75ms, spring-adapted). A cell's
/// pulse envelope peaks at 35% of its length (the
/// spring keyframe), smoothstep up then ease-out decay;
/// the source pulse runs longer and every step out is
/// weaker (1.0 / 0.62 / 0.38 / 0.22), so the source
/// stays the strongest, longest-lit cell and the wave
/// visibly travels outward as a diamond. The second
/// alarm wave lands softer (0.7x). Cells beyond
/// spread_rings never light -- the light tier
/// (spread 0) can never touch a neighbour.
pub fn ripple_cell_intensity(tier: RippleTier, age_ms: f32, distance: usize) -> f32 {
    let spec = ripple_tier_spec(tier);
    if distance > spec.spread_rings || age_ms < 0.0 || age_ms >= spec.duration_ms as f32 {
        return 0.0;
    }
    let wave_len = spec.duration_ms as f32 / spec.waves.max(1) as f32;
    // Pulse length: source holds longest; neighbours
    // flash and fade inside the wave. Light tier's one
    // pulse spans its whole (single-wave) duration.
    let pulse_ms = match tier {
        RippleTier::Light => wave_len,
        RippleTier::Alarm => {
            if distance == 0 {
                wave_len * 0.78
            } else {
                wave_len * 0.52
            }
        }
    };
    let ring_gain = match distance {
        0 => 1.0,
        1 => 0.62,
        2 => 0.38,
        _ => 0.22,
    };
    let mut best = 0.0f32;
    for w in 0..spec.waves {
        let start = w as f32 * wave_len + distance as f32 * spec.ring_delay_ms as f32;
        let local = age_ms - start;
        if local < 0.0 || local >= pulse_ms {
            continue;
        }
        let u = local / pulse_ms;
        // Spring keyframe envelope: rise to the peak at
        // 35% of the pulse, then ease-out decay to zero
        // at the end (their scale/brightness peak, here
        // border/fill alpha -- content never scales).
        let envelope = if u < 0.35 {
            let a = u / 0.35;
            a * a * (3.0 - 2.0 * a)
        } else {
            ((1.0 - u) / 0.65).powf(1.35)
        };
        let wave_gain = if w == 0 { 1.0 } else { 0.7 };
        best = best.max(envelope * ring_gain * wave_gain);
    }
    best.clamp(0.0, 1.0)
}

/// Wall light ripple (2.10.53): the existing Wall 1m
/// violent line unchanged -- |1m| >= 0.45% (1.5x the
/// 0.30% anomaly line). The 1m% text and anomaly glow
/// frame stay; the light pulse is the violent signal
/// (cell shake removed 2.10.57, both pages;
/// 2.10.58: Wall chart stays exactly as original,
/// the cell ripple is the only addition).
/// Missing 1m signal (None) never triggers.
pub const WALL_LIGHT_COOLDOWN_MS: i64 = 60_000;
pub const WALL_LIGHT_FLIP_MIN_MS: i64 = 20_000;
pub const WALL_LIGHT_MAX_SOURCES: usize = 3;
pub const WALL_LIGHT_RIPPLE_MS: i64 = 900;

pub fn wall_light_ripple(move_1m_pct: Option<f32>) -> Option<(bool, f64)> {
    let mv = move_1m_pct? as f64;
    let strength = violent_strength(&[(1, mv)]);
    if alarm_violent(strength) {
        Some((mv > 0.0, strength))
    } else {
        None
    }
}

/// Per-coin light-ripple cooldown: same direction at
/// most once a minute (the 1m window itself), a flip
/// after a 20s floor. Rejections do not slide the
/// recorded fire time, same rule as the alarm gate.
#[derive(Default)]
pub struct WallLightGate {
    last: std::collections::HashMap<String, (bool, i64)>,
}

impl WallLightGate {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn admit(&mut self, coin: &str, up: bool, now_ms: i64) -> bool {
        if self.last.len() > 512 {
            self.last
                .retain(|_, (_, at)| now_ms - *at < WALL_LIGHT_COOLDOWN_MS * 4);
        }
        let fire = match self.last.get(coin) {
            None => true,
            Some(&(last_up, at)) => {
                let age = now_ms - at;
                if last_up == up {
                    age >= WALL_LIGHT_COOLDOWN_MS
                } else {
                    age >= WALL_LIGHT_FLIP_MIN_MS
                }
            }
        };
        if fire {
            self.last.insert(coin.to_string(), (up, now_ms));
        }
        fire
    }
}

#[cfg(test)]
mod tier_tests {
    use super::*;

    #[test]
    fn tiers_have_a_hard_gap_on_every_dimension() {
        let light = ripple_tier_spec(RippleTier::Light);
        let alarm = ripple_tier_spec(RippleTier::Alarm);
        // Spread is the headline gap: light never leaves
        // its own cell, alarm reaches three Manhattan steps.
        assert_eq!(light.spread_rings, 0);
        assert_eq!(alarm.spread_rings, 3); // Manhattan steps (2.10.57 spring)
        assert!(light.ring_delay_ms < alarm.ring_delay_ms);
        assert!(light.border_px < alarm.border_px);
        assert!(light.duration_ms < alarm.duration_ms);
        assert!(light.waves < alarm.waves);
        assert!(!light.alert_info && alarm.alert_info);
        // Even at maximum strength scaling the light
        // tier's peaks stay under the alarm tier's
        // minimum on both frame and fill alpha.
        let (light_b, light_f) = ripple_tier_peak(RippleTier::Light, 99.0);
        let (alarm_b, alarm_f) = ripple_tier_peak(RippleTier::Alarm, VIOLENT_RATIO);
        assert!(light_b < alarm_b, "{light_b} vs {alarm_b}");
        assert!(light_f < alarm_f, "{light_f} vs {alarm_f}");
        // Scaling is monotone inside a tier and capped.
        let (b0, f0) = ripple_tier_peak(RippleTier::Alarm, VIOLENT_RATIO);
        let (b1, f1) = ripple_tier_peak(RippleTier::Alarm, 3.0);
        let (b2, f2) = ripple_tier_peak(RippleTier::Alarm, 99.0);
        assert!(b0 < b1 && f0 < f1);
        assert_eq!((b1, f1), (b2, f2));
    }

    #[test]
    fn cell_wave_travels_outward_and_source_stays_strongest() {
        // Light tier: neighbours never light, at any age.
        for age in [0.0, 200.0, 450.0, 899.0] {
            assert_eq!(ripple_cell_intensity(RippleTier::Light, age, 1), 0.0);
            assert_eq!(ripple_cell_intensity(RippleTier::Light, age, 2), 0.0);
        }
        assert!(ripple_cell_intensity(RippleTier::Light, 250.0, 0) > 0.3);
        // Alarm (spring-adapted, 2.10.57): step 1 is
        // dark until 75ms, step 2 until 150ms, step 3
        // until 225ms -- the diamond wave travels.
        assert_eq!(ripple_cell_intensity(RippleTier::Alarm, 50.0, 1), 0.0);
        assert_eq!(ripple_cell_intensity(RippleTier::Alarm, 100.0, 2), 0.0);
        assert_eq!(ripple_cell_intensity(RippleTier::Alarm, 200.0, 3), 0.0);
        assert!(ripple_cell_intensity(RippleTier::Alarm, 300.0, 1) > 0.0);
        assert!(ripple_cell_intensity(RippleTier::Alarm, 400.0, 3) > 0.0);
        // Beyond the spread: never.
        assert_eq!(ripple_cell_intensity(RippleTier::Alarm, 700.0, 4), 0.0);
        // Peak intensity falls step by step (decay kept,
        // unlike the spring page's equal-strength grid).
        let peak = |d: usize| {
            (0..3600)
                .map(|ms| ripple_cell_intensity(RippleTier::Alarm, ms as f32, d))
                .fold(0.0f32, f32::max)
        };
        assert!(peak(0) > peak(1) && peak(1) > peak(2) && peak(2) > peak(3) && peak(3) > 0.0);
        // Envelope peaks at 35% of the source pulse
        // (1404ms): brighter at ~490ms than at 150ms or
        // 1100ms in wave one.
        let src = |ms: f32| ripple_cell_intensity(RippleTier::Alarm, ms, 0);
        assert!(src(490.0) > src(150.0) && src(490.0) > src(1100.0));
        // Source outlasts its neighbours in wave one:
        // at 1250ms step 1 (75+936) is done, source
        // (1404ms pulse) still lit.
        assert_eq!(ripple_cell_intensity(RippleTier::Alarm, 1250.0, 1), 0.0);
        assert!(ripple_cell_intensity(RippleTier::Alarm, 1250.0, 0) > 0.0);
        // Second wave exists but lands softer; all dark
        // at/after the duration and before the trigger.
        assert!(ripple_cell_intensity(RippleTier::Alarm, 2100.0, 0) > 0.0);
        assert!(peak(0) <= 1.0);
        assert_eq!(ripple_cell_intensity(RippleTier::Alarm, 3600.0, 0), 0.0);
        assert_eq!(ripple_cell_intensity(RippleTier::Alarm, -1.0, 0), 0.0);
        assert_eq!(ripple_cell_intensity(RippleTier::Light, 900.0, 0), 0.0);
    }

    #[test]
    fn wall_light_trigger_keeps_1m_violent_line() {
        // Anomaly (0.30%) glows only; violent (0.45%)
        // light-ripples -- the 2.10.52 lines unchanged.
        assert_eq!(wall_light_ripple(Some(0.30)), None);
        assert_eq!(wall_light_ripple(Some(0.44)), None);
        let (up, strength) = wall_light_ripple(Some(0.45)).expect("violent up");
        assert!(up && strength >= VIOLENT_RATIO - 1e-6);
        let (up, _) = wall_light_ripple(Some(-0.62)).expect("violent down");
        assert!(!up);
        // Missing signal never triggers.
        assert_eq!(wall_light_ripple(None), None);
        assert_eq!(wall_light_ripple(Some(0.0)), None);
    }

    #[test]
    fn wall_light_cooldown_dedups() {
        let mut gate = WallLightGate::new();
        assert!(gate.admit("BTC", true, 0));
        assert!(!gate.admit("BTC", true, WALL_LIGHT_COOLDOWN_MS - 1));
        assert!(gate.admit("BTC", true, WALL_LIGHT_COOLDOWN_MS));
        // Flip after the floor, not inside it.
        let mut gate = WallLightGate::new();
        assert!(gate.admit("ETH", true, 0));
        assert!(!gate.admit("ETH", false, WALL_LIGHT_FLIP_MIN_MS - 1));
        assert!(gate.admit("ETH", false, WALL_LIGHT_FLIP_MIN_MS));
        // Coins are independent.
        assert!(gate.admit("SOL", true, 1_000));
    }
}

// ---- 2.10.55: cell spark (1m x 1h) + hover minute detail ----
// Yip: "數據收在左邊 右邊出1m 圖 1h" -> "擺上面一列吧" ->
// "下面出1m圖" -> "懸浮顯示詳細 分鐘變動" -> "一列只出5m".
// Cell face: one data row on top (identity + price + the
// 5m change only), the last hour as a 1m chart below;
// 15m/1h/4h and the per-minute detail live in the hover
// card. Data honesty: the chart is DB 1m when the trunk
// holds it fresh, else DB 5m labelled 5m, else a skeleton
// -- never 5m dressed as 1m, never invented bars.

/// Which trunk series a cell chart is drawn from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RippleSparkKind {
    OneMin,
    FiveMin,
}

impl RippleSparkKind {
    pub fn bar_min(self) -> i64 {
        match self {
            RippleSparkKind::OneMin => 1,
            RippleSparkKind::FiveMin => 5,
        }
    }
    pub fn tf_label(self) -> &'static str {
        match self {
            RippleSparkKind::OneMin => "1m",
            RippleSparkKind::FiveMin => "5m",
        }
    }
}

/// Pick the chart series for one pool coin from the DB
/// trunk batches: fresh 1m (last 60 bars = last 1h) wins;
/// without it, fresh 5m (last 12 bars = last 1h) labelled
/// as 5m; with neither fresh, the newer of the two if it
/// has at least 2 bars (stale but real, kind labelled);
/// otherwise None and the cell draws a skeleton.
/// Fresh = enough bars to read a shape and the newest bar
/// inside a few bar-widths of now.
pub fn ripple_spark_choice(
    one_min: &[Candle],
    five_min: &[Candle],
    now_ms: i64,
) -> Option<(RippleSparkKind, Vec<Candle>)> {
    let tail = |cs: &[Candle], n: usize| -> Vec<Candle> {
        cs[cs.len().saturating_sub(n)..].to_vec()
    };
    let latest = |cs: &[Candle]| cs.last().map(|c| c.ts);
    let one_fresh = one_min.len() >= 8
        && latest(one_min).map(|t| now_ms - t <= 10 * 60_000).unwrap_or(false);
    if one_fresh {
        return Some((RippleSparkKind::OneMin, tail(one_min, 60)));
    }
    let five_fresh = five_min.len() >= 4
        && latest(five_min).map(|t| now_ms - t <= 25 * 60_000).unwrap_or(false);
    if five_fresh {
        return Some((RippleSparkKind::FiveMin, tail(five_min, 12)));
    }
    // Neither fresh: real-but-stale beats a skeleton, and
    // the kind label keeps it honest.
    match (latest(one_min), latest(five_min)) {
        (Some(a), Some(b)) if one_min.len() >= 2 && five_min.len() >= 2 => {
            if a >= b {
                Some((RippleSparkKind::OneMin, tail(one_min, 60)))
            } else {
                Some((RippleSparkKind::FiveMin, tail(five_min, 12)))
            }
        }
        (Some(_), _) if one_min.len() >= 2 => {
            Some((RippleSparkKind::OneMin, tail(one_min, 60)))
        }
        (_, Some(_)) if five_min.len() >= 2 => {
            Some((RippleSparkKind::FiveMin, tail(five_min, 12)))
        }
        _ => None,
    }
}

/// Chart caption stating the real basis: "1m·1h" for a
/// full hour of 1m bars, "5m·1h" for the 5m fallback, and
/// the true span ("1m·23m") when history is shorter --
/// a 23-minute chart never claims the hour.
pub fn ripple_spark_label(
    kind: RippleSparkKind,
    candles: &[Candle],
    now_ms: i64,
) -> String {
    let span_min = candles
        .first()
        .map(|c| ((now_ms - c.ts) / 60_000).clamp(0, 60))
        .unwrap_or(0);
    if span_min >= 55 {
        format!("{}·1h", kind.tf_label())
    } else {
        format!("{}·{}m", kind.tf_label(), span_min.max(kind.bar_min()))
    }
}

/// Overlay the live mark on the newest bar (real mark,
/// zero fetch) so the chart's right edge is current
/// between 60s pool reloads. Only when that bar is still
/// the current/recent bar -- a stale series is left
/// untouched rather than drawing a fake slope to now.
pub fn ripple_spark_with_live(
    candles: &[Candle],
    live: f64,
    now_ms: i64,
    kind: RippleSparkKind,
) -> Vec<Candle> {
    let mut out = candles.to_vec();
    if live > 0.0 {
        if let Some(last) = out.last_mut() {
            if now_ms - last.ts <= 2 * kind.bar_min() * 60_000 {
                last.close = live;
                last.high = last.high.max(live);
                last.low = last.low.min(live);
            }
        }
    }
    out
}

/// Hover-card horizon changes from the same spark trunk:
/// 1/3/5/10/15/30/60m on 1m bars, 5/15/30/60m on the 5m
/// fallback (a 1m change cannot be read off 5m bars and
/// is not invented). Live mark vs the close that many
/// minutes ago, same one-bar hole tolerance as the cell
/// horizons; missing history reads None (honest dash).
pub fn ripple_minute_changes(
    candles: &[Candle],
    kind: RippleSparkKind,
    live: f64,
    now_ms: i64,
) -> Vec<(i64, Option<f64>)> {
    let horizons: &[i64] = match kind {
        RippleSparkKind::OneMin => &[1, 3, 5, 10, 15, 30, 60],
        RippleSparkKind::FiveMin => &[5, 15, 30, 60],
    };
    let bars: Vec<(i64, f64)> = candles.iter().map(|c| (c.ts, c.close)).collect();
    horizons
        .iter()
        .map(|&h| {
            // The 60m reference sits just outside a 60-bar
            // window's first close; fall back to the first
            // bar's open so a full hour still reads ~1h.
            let reference = ripple_ref_from_candles(&bars, now_ms, h).or_else(|| {
                if h == 60 {
                    candles.first().and_then(|c| {
                        let age_min = (now_ms - c.ts) / 60_000;
                        if (55..=70).contains(&age_min) && c.open > 0.0 {
                            Some(c.open)
                        } else {
                            None
                        }
                    })
                } else {
                    None
                }
            });
            (h, ripple_change_pct(live, reference))
        })
        .collect()
}

/// Per-bar % changes for the hover detail strip: close vs
/// previous close, last `n` bars, oldest first. The first
/// bar of the window uses its own open. Real bars only.
pub fn ripple_per_bar_changes(candles: &[Candle], n: usize) -> Vec<f64> {
    let start = candles.len().saturating_sub(n);
    let mut out = Vec::with_capacity(candles.len() - start);
    for i in start..candles.len() {
        let prev = if i == 0 { candles[i].open } else { candles[i - 1].close };
        if prev > 0.0 {
            out.push((candles[i].close / prev - 1.0) * 100.0);
        } else {
            out.push(0.0);
        }
    }
    out
}

/// Top-row content tier by cell inner width (2.10.55:
/// one row, 5m only). Full adds 24h% + volatility score,
/// Compact keeps identity + price + 5m, Minimal sheds
/// the 5m rank and shrinks -- the 5m % itself never sheds
/// and nothing truncates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RippleTopTier {
    Full,
    Compact,
    Minimal,
}

pub fn ripple_top_tier(inner_w: f32) -> RippleTopTier {
    if inner_w >= 252.0 {
        RippleTopTier::Full
    } else if inner_w >= 168.0 {
        RippleTopTier::Compact
    } else {
        RippleTopTier::Minimal
    }
}

/// Cell geometry: one data row on top, chart below.
/// Returns (data_row_h, chart_h) inside the inner rect;
/// chart_h is 0 only when the cell is too short for any
/// chart (data row still paints, never overlaps).
pub fn ripple_cell_layout(inner_h: f32, scale: f32) -> (f32, f32) {
    let data_h = (24.0 * scale).min(inner_h.max(0.0));
    let gap = 4.0 * scale;
    let chart_h = (inner_h - data_h - gap).max(0.0);
    if chart_h < 18.0 {
        (inner_h.max(0.0), 0.0)
    } else {
        (data_h, chart_h)
    }
}

#[cfg(test)]
mod spark_tests {
    use super::*;

    fn bars(n: i64, bar_min: i64, now: i64, start_px: f64) -> Vec<Candle> {
        (0..n)
            .map(|i| {
                let px = start_px + i as f64;
                Candle {
                    ts: now - (n - i) * bar_min * 60_000,
                    open: px,
                    high: px + 0.5,
                    low: px - 0.5,
                    close: px + 0.25,
                    volume: 1.0,
                }
            })
            .collect()
    }

    #[test]
    fn spark_prefers_fresh_1m_then_labelled_5m_then_skeleton() {
        let now = 1_000_000_000_000i64;
        let one = bars(60, 1, now, 100.0);
        let five = bars(12, 5, now, 100.0);
        let (kind, cs) = ripple_spark_choice(&one, &five, now).unwrap();
        assert_eq!(kind, RippleSparkKind::OneMin);
        assert_eq!(cs.len(), 60);
        assert_eq!(ripple_spark_label(kind, &cs, now), "1m·1h");
        // No 1m trunk: 5m fallback, labelled 5m.
        let (kind, cs) = ripple_spark_choice(&[], &five, now).unwrap();
        assert_eq!(kind, RippleSparkKind::FiveMin);
        assert_eq!(cs.len(), 12);
        assert_eq!(ripple_spark_label(kind, &cs, now), "5m·1h");
        // Stale 1m, fresh 5m: fresh labelled 5m wins.
        let stale_one = bars(60, 1, now - 40 * 60_000, 100.0);
        let (kind, _) = ripple_spark_choice(&stale_one, &five, now).unwrap();
        assert_eq!(kind, RippleSparkKind::FiveMin);
        // Short history states its true span.
        let short = bars(23, 1, now, 100.0);
        let (kind, cs) = ripple_spark_choice(&short, &[], now).unwrap();
        assert_eq!(ripple_spark_label(kind, &cs, now), "1m·23m");
        // Nothing at all: skeleton.
        assert!(ripple_spark_choice(&[], &[], now).is_none());
        assert!(ripple_spark_choice(&bars(1, 1, now, 100.0), &[], now).is_none());
    }

    #[test]
    fn spark_live_overlay_only_on_recent_bar() {
        let now = 1_000_000_000_000i64;
        let one = bars(60, 1, now, 100.0);
        let out = ripple_spark_with_live(&one, 999.0, now, RippleSparkKind::OneMin);
        assert_eq!(out.last().unwrap().close, 999.0);
        assert!(out.last().unwrap().high >= 999.0);
        let stale = bars(60, 1, now - 40 * 60_000, 100.0);
        let out = ripple_spark_with_live(&stale, 999.0, now, RippleSparkKind::OneMin);
        assert_ne!(out.last().unwrap().close, 999.0);
    }

    #[test]
    fn minute_changes_horizons_and_honesty() {
        let now = 1_000_000_000_000i64;
        let one = bars(60, 1, now, 100.0);
        let live = one.last().unwrap().close;
        let ch = ripple_minute_changes(&one, RippleSparkKind::OneMin, live, now);
        let labels: Vec<i64> = ch.iter().map(|c| c.0).collect();
        assert_eq!(labels, vec![1, 3, 5, 10, 15, 30, 60]);
        // Rising series: every horizon positive, 60m biggest.
        assert!(ch.iter().all(|c| c.1.map(|v| v > 0.0).unwrap_or(false)));
        assert!(ch[6].1.unwrap() > ch[0].1.unwrap());
        // 5m fallback never invents 1m/3m/10m.
        let five = bars(12, 5, now, 100.0);
        let ch = ripple_minute_changes(
            &five,
            RippleSparkKind::FiveMin,
            five.last().unwrap().close,
            now,
        );
        let labels: Vec<i64> = ch.iter().map(|c| c.0).collect();
        assert_eq!(labels, vec![5, 15, 30, 60]);
        // Per-bar strip: last 30, all real.
        let per = ripple_per_bar_changes(&one, 30);
        assert_eq!(per.len(), 30);
        assert!(per.iter().all(|v| *v > 0.0));
    }

    #[test]
    fn cell_layout_top_row_then_chart_and_tiers() {
        // Typical 1440x900 cell inner ~184x109.
        let (data_h, chart_h) = ripple_cell_layout(109.0, 0.85);
        assert!(data_h > 0.0 && chart_h > 60.0);
        assert!(data_h + chart_h <= 109.0);
        // Short cell: chart sheds whole, data never overlaps.
        let (data_h, chart_h) = ripple_cell_layout(30.0, 0.62);
        assert_eq!(chart_h, 0.0);
        assert_eq!(data_h, 30.0);
        assert_eq!(ripple_top_tier(280.0), RippleTopTier::Full);
        assert_eq!(ripple_top_tier(184.0), RippleTopTier::Compact);
        assert_eq!(ripple_top_tier(140.0), RippleTopTier::Minimal);
    }
}

/// Three collapsed card blocks (2.10.61, Yip, with the
/// three floating cards on screen: "這些卡收起來 縮成
/// 三個block 在右上角 懸浮才出現"): the event card, the
/// hover detail card and the alarm card no longer float
/// over the grid by themselves. They shrink to three
/// blocks in one row (event / detail / alarm, alarm
/// nearest the right edge); 2.10.66 (Yip: "擺上去") the
/// row lives in the header's right side, off the grid;
/// hovering a block expands its full card below the
/// row, leaving collapses it. This returns the three
/// block rects (l, t, r, b) in that order inside the
/// given area, right edge on the area right edge, top
/// on the area top. On a narrow area they share width
/// instead of running off the left edge.
pub fn ripple_card_blocks(
    grid: (f32, f32, f32, f32),
    block_w: f32,
    block_h: f32,
    gap: f32,
) -> [(f32, f32, f32, f32); 3] {
    let (gl, gt, gr, _gb) = grid;
    let w = block_w.min(((gr - gl) - gap * 2.0).max(0.0) / 3.0);
    let total = w * 3.0 + gap * 2.0;
    let x0 = (gr - total).max(gl);
    [0usize, 1, 2].map(|i| {
        let x = x0 + i as f32 * (w + gap);
        (x, gt, x + w, gt + block_h)
    })
}

/// Event-block orb placement (2.10.63, Yip on the
/// 2.10.62 event-card shot: "1. 擺上去 2 / 2. 2 /
/// 是在框上面" -- put it up on the frame): the orb
/// rides the event block's TOP frame line like a
/// badge, centre exactly on the top edge, half out /
/// half in, so its state reads without expanding the
/// card. Fixed near the right end (centre 22px from
/// the right edge): the backing disc (radius + 2.5)
/// stays on the straight part of the top edge, clear
/// of the radius-8 corner, and vertically clear of
/// the block text (disc bottom is ~10.5px below the
/// top edge, text glyphs start lower), so it never
/// covers "事件 #rank coin" or the direction tail.
/// Fixed x, never measured off the coin name, so the
/// orb does not jump sideways on each 5s draw.
/// Clamped so the disc stays inside the block's
/// horizontal span even when narrow blocks share the
/// width; a degenerate block centres it.
pub fn ripple_event_orb_center(
    block: (f32, f32, f32, f32),
    radius: f32,
) -> (f32, f32) {
    let (l, t, r, _b) = block;
    let disc = radius + 2.5;
    let lo = l + disc + 2.0;
    let hi = r - disc - 2.0;
    let cx = if hi >= lo {
        (r - 22.0).clamp(lo, hi)
    } else {
        (l + r) / 2.0
    };
    (cx, t)
}

/// Expanded card placement (2.10.61; header blocks
/// 2.10.66): the full card hangs below the block row,
/// its right edge aligned to its own block's right
/// edge (clamped inside the bounds) so the pointer
/// travels straight down from the block onto the card
/// without crossing a neighbouring block and switching
/// cards mid-travel. Top is the block row bottom + 6
/// (the caller keeps that 6px as a hover bridge); the
/// bounds bottom is the screen above the status bar,
/// so on a short window the card shifts up only
/// enough to stay on screen, never over the header
/// buttons unless the window is shorter than the card.
pub fn ripple_expanded_card_place(
    grid: (f32, f32, f32, f32),
    anchor_right: f32,
    blocks_bottom: f32,
    size: (f32, f32),
) -> (f32, f32) {
    let (gl, gt, gr, gb) = grid;
    let (w, h) = size;
    let x = (anchor_right - w).clamp(gl, (gr - w).max(gl));
    let y = (blocks_bottom + 6.0).min((gb - h).max(gt));
    (x, y.max(gt))
}

/// Block hover dwell (2.10.62): a block must be hovered
/// this long before its card expands, so sweeping the
/// pointer across the row never flashes cards open.
/// Short enough that a deliberate hover still feels
/// instant; the hover frame itself reacts immediately.
pub const RIPPLE_BLOCK_DWELL_MS: u64 = 80;

/// Which card is expanded (2.10.62 dwell state machine,
/// pure): the hovered block wins once its dwell is
/// ready; while the dwell is still running the
/// previously expanded card stays open (sweeping across
/// a neighbouring block never collapses/reopens), and
/// resting on an unavailable block collapses after the
/// dwell. With no block hovered, the pointer travelling
/// on the expanded card (block -> bridge -> card) keeps
/// it open; anywhere else collapses instantly.
pub fn ripple_expand_decision(
    hover_block: Option<u8>,
    dwell_ready: bool,
    prev_expanded: Option<u8>,
    pointer_on_prev_card: bool,
    available: [bool; 3],
) -> Option<u8> {
    let avail = |k: u8| available.get(k as usize).copied().unwrap_or(false);
    match hover_block {
        Some(kind) if dwell_ready => {
            if avail(kind) { Some(kind) } else { None }
        }
        Some(_) => prev_expanded.filter(|k| avail(*k)),
        None => {
            if pointer_on_prev_card {
                prev_expanded.filter(|k| avail(*k))
            } else {
                None
            }
        }
    }
}

/// Event-block countdown bar (2.10.62): linear fraction
/// of the 5s raffle cycle elapsed -- width is time,
/// full means the next draw fires (same basis as the
/// event card's "every 5s" note; never eased).
pub fn ripple_raffle_progress(elapsed_secs: f32) -> f32 {
    (elapsed_secs / 5.0).clamp(0.0, 1.0)
}

/// Alarm-block arrival pulse (2.10.62): one soft hump
/// over the first 0.9s after a fresh alarm fires, then
/// exactly zero -- a single notice, never a sustained
/// blink, never an auto-expansion. The semantic frame
/// stays after the pulse ends.
pub fn ripple_alarm_pulse(age_secs: f32) -> f32 {
    if !(0.0..0.9).contains(&age_secs) {
        return 0.0;
    }
    (age_secs / 0.9 * std::f32::consts::PI).sin()
}

/// Event-card orb agitation (2.10.62): the thinking orb
/// moved from version Checking onto the expanded event
/// card. Its pace follows the drawn coin's volatility
/// score (the same number printed on the card): calm
/// coin slow, violent coin agitated. Decorative pace
/// only -- the printed score stays the data.
pub fn ripple_event_orb_agitation(volatility: Option<f64>) -> f32 {
    match volatility {
        Some(v) => ((v as f32) / 2.5).clamp(0.0, 1.0),
        None => 0.15,
    }
}

/// Volatility score at/above which the event orb reads
/// Violent (2.10.62): roughly the seeded alarm-class
/// movers (score ~2-4) vs quiet pool coins (~0.5).
/// Uncalibrated, same honesty basis as the card.
pub const RIPPLE_ORB_VIOLENT_VOL: f64 = 2.0;

/// Event-orb state (2.10.62, five states): no drawn
/// event yet (or its data is not ready) is Searching --
/// never dressed up as an event; a violent score wins
/// over direction (colour still follows direction at
/// the caller); Long/Short follow the card direction;
/// a neutral quiet coin is Calm.
pub fn ripple_event_orb_state(
    has_event: bool,
    direction: RippleDir,
    volatility: Option<f64>,
) -> OrbState {
    if !has_event {
        return OrbState::Searching;
    }
    if volatility.map(|v| v >= RIPPLE_ORB_VIOLENT_VOL).unwrap_or(false) {
        return OrbState::Violent;
    }
    match direction {
        RippleDir::Long => OrbState::Long,
        RippleDir::Short => OrbState::Short,
        RippleDir::Neutral => OrbState::Calm,
    }
}

#[cfg(test)]
mod card_block_tests {
    use super::*;

    // Grid of a 1440x900 window.
    const GRID: (f32, f32, f32, f32) = (220.0, 210.0, 1424.0, 820.0);

    #[test]
    fn three_blocks_hug_top_right_in_order() {
        let b = ripple_card_blocks(GRID, 168.0, 36.0, 8.0);
        // Alarm block nearest the corner, right edge on
        // the grid right edge, tops on the grid top.
        assert_eq!(b[2].2, GRID.2);
        assert!(b.iter().all(|r| r.1 == GRID.1 && r.3 == GRID.1 + 36.0));
        // Event, detail, alarm left to right, 8px gaps,
        // never overlapping.
        assert_eq!(b[1].0, b[0].2 + 8.0);
        assert_eq!(b[2].0, b[1].2 + 8.0);
        assert!(b[0].0 >= GRID.0);
    }

    #[test]
    fn narrow_grid_shares_width_never_off_page() {
        // 980px window grid: blocks shrink to fit.
        let narrow = (220.0, 210.0, 720.0, 560.0);
        let b = ripple_card_blocks(narrow, 168.0, 36.0, 8.0);
        assert_eq!(b[0].0, narrow.0);
        assert!((b[2].2 - narrow.2).abs() < 0.01);
        assert!(b.iter().all(|r| r.2 > r.0));
    }

    #[test]
    fn event_orb_rides_top_frame_line() {
        // Centre exactly on the event block's top edge,
        // disc (r 8 + 2.5) inside the block's span and
        // clear of the radius-8 corner arc.
        let b = ripple_card_blocks(GRID, 168.0, 36.0, 8.0);
        let (cx, cy) = ripple_event_orb_center(b[0], 8.0);
        assert_eq!(cy, b[0].1);
        assert_eq!(cx, b[0].2 - 22.0);
        assert!(cx - 10.5 >= b[0].0);
        assert!(cx + 10.5 <= b[0].2 - 8.0);
        // Half out / half in: disc straddles the frame.
        assert!(cy - 10.5 < b[0].1 && cy + 10.5 > b[0].1);
    }

    #[test]
    fn event_orb_narrow_window_never_off_block() {
        // 980x640: blocks share the width; the orb disc
        // still sits on the top line, inside the event
        // block, never over the detail block.
        let narrow = (220.0, 210.0, 720.0, 560.0);
        let b = ripple_card_blocks(narrow, 168.0, 36.0, 8.0);
        let (cx, cy) = ripple_event_orb_center(b[0], 8.0);
        assert_eq!(cy, b[0].1);
        assert!(cx - 10.5 >= b[0].0);
        assert!(cx + 10.5 <= b[0].2);
        assert!(cx + 10.5 < b[1].0);
        // Degenerate sliver block: centred, no panic.
        let (cx, cy) = ripple_event_orb_center((0.0, 10.0, 18.0, 46.0), 8.0);
        assert_eq!((cx, cy), (9.0, 10.0));
    }

    #[test]
    fn expanded_card_hangs_below_its_block() {
        let b = ripple_card_blocks(GRID, 168.0, 36.0, 8.0);
        // Event card (340x122) under the event block:
        // right edges aligned, 6px below the row, fully
        // inside the grid.
        let (x, y) =
            ripple_expanded_card_place(GRID, b[0].2, b[0].3, (340.0, 122.0));
        assert_eq!(x + 340.0, b[0].2);
        assert_eq!(y, b[0].3 + 6.0);
        assert!(x >= GRID.0 && y + 122.0 <= GRID.3);
        // Alarm card (300x270) right edge on the corner.
        let (x, y) =
            ripple_expanded_card_place(GRID, b[2].2, b[2].3, (300.0, 270.0));
        assert_eq!(x + 300.0, GRID.2);
        assert_eq!(y, b[2].3 + 6.0);
        // Short grid: card shifts up to stay inside.
        let short = (220.0, 210.0, 1424.0, 500.0);
        let (_, y) =
            ripple_expanded_card_place(short, b[2].2, b[2].3, (300.0, 270.0));
        assert_eq!(y + 270.0, short.3);
    }

    #[test]
    fn top_by_weight_is_draw_pool_head() {
        // Weights = 1 + volatility; ties keep pool rank.
        let w = [1.0, 4.0, 2.5, 4.0, 1.2, 3.0];
        assert_eq!(ripple_top_by_weight(&w, 5), vec![1, 3, 5, 2, 4]);
        assert_eq!(ripple_top_by_weight(&w, 0), Vec::<usize>::new());
        assert_eq!(ripple_top_by_weight(&[], 5), Vec::<usize>::new());
        assert_eq!(ripple_top_by_weight(&[1.0, 1.0], 5), vec![0, 1]);
    }

    #[test]
    fn header_blocks_and_card_stay_in_bounds() {
        // Header row-2 free right side of a 1440 window:
        // blocks right-aligned in it, 32 tall like the
        // header buttons, never over the grid.
        let area = (760.0, 120.0, 1424.0, 152.0);
        let b = ripple_card_blocks(area, 168.0, 32.0, 8.0);
        assert_eq!(b[2].2, area.2);
        assert!(b.iter().all(|r| r.1 == area.1 && r.3 == area.1 + 32.0));
        assert!(b[0].0 >= area.0);
        // Narrow header block row (980 window): share.
        let narrow = (220.0, 190.0, 960.0, 222.0);
        let b = ripple_card_blocks(narrow, 168.0, 32.0, 8.0);
        assert!(b[0].0 >= narrow.0 && (b[2].2 - narrow.2).abs() < 0.01 || b[2].2 == narrow.2);
        // Expanded card hangs below the header blocks,
        // inside screen bounds above the status bar.
        let bounds = (220.0, 0.0, 1424.0, 852.0);
        let (x, y) = ripple_expanded_card_place(bounds, b[2].2, 152.0, (340.0, 270.0));
        assert_eq!(y, 158.0);
        assert!(x >= bounds.0 && x + 340.0 <= bounds.2);
        assert!(y + 270.0 <= bounds.3);
    }

    #[test]
    fn dwell_decision_sweep_never_flashes() {
        let all = [true, true, true];
        // Sweeping across a block (dwell not ready) with
        // nothing open: nothing expands.
        assert_eq!(ripple_expand_decision(Some(0), false, None, false, all), None);
        // Deliberate hover past the dwell expands.
        assert_eq!(ripple_expand_decision(Some(0), true, None, false, all), Some(0));
        // Card open, pointer sweeps the neighbouring
        // block: old card holds during the dwell, then
        // switches once the dwell completes.
        assert_eq!(ripple_expand_decision(Some(1), false, Some(0), false, all), Some(0));
        assert_eq!(ripple_expand_decision(Some(1), true, Some(0), false, all), Some(1));
        // Resting on an unavailable block (no alarm)
        // collapses after the dwell; sweeping it holds.
        let no_alarm = [true, true, false];
        assert_eq!(ripple_expand_decision(Some(2), false, Some(0), false, no_alarm), Some(0));
        assert_eq!(ripple_expand_decision(Some(2), true, Some(0), false, no_alarm), None);
        // Travelling block -> bridge -> card keeps open;
        // leaving both collapses instantly.
        assert_eq!(ripple_expand_decision(None, false, Some(1), true, all), Some(1));
        assert_eq!(ripple_expand_decision(None, false, Some(1), false, all), None);
        // A card whose data vanished never stays open.
        assert_eq!(ripple_expand_decision(None, false, Some(2), true, no_alarm), None);
    }

    #[test]
    fn raffle_progress_linear_five_seconds() {
        assert_eq!(ripple_raffle_progress(0.0), 0.0);
        assert_eq!(ripple_raffle_progress(2.5), 0.5);
        assert_eq!(ripple_raffle_progress(5.0), 1.0);
        assert_eq!(ripple_raffle_progress(9.0), 1.0);
        assert_eq!(ripple_raffle_progress(-1.0), 0.0);
    }

    #[test]
    fn alarm_pulse_one_hump_then_zero() {
        assert_eq!(ripple_alarm_pulse(0.0), 0.0);
        assert!(ripple_alarm_pulse(0.45) > 0.99);
        assert_eq!(ripple_alarm_pulse(0.9), 0.0);
        assert_eq!(ripple_alarm_pulse(30.0), 0.0);
        // Single hump: rises then falls, never re-peaks.
        let mut prev = 0.0f32;
        let mut falling = false;
        for i in 0..=90 {
            let v = ripple_alarm_pulse(i as f32 / 100.0);
            if v < prev { falling = true; }
            assert!(!(falling && v > prev + 1e-6), "second hump at {i}");
            prev = v;
        }
    }

    #[test]
    fn event_orb_agitation_follows_volatility() {
        assert_eq!(ripple_event_orb_agitation(None), 0.15);
        assert_eq!(ripple_event_orb_agitation(Some(0.0)), 0.0);
        assert!(ripple_event_orb_agitation(Some(0.5)) < ripple_event_orb_agitation(Some(1.5)));
        assert_eq!(ripple_event_orb_agitation(Some(9.0)), 1.0);
    }

    #[test]
    fn event_orb_five_states() {
        use RippleDir::*;
        assert_eq!(ripple_event_orb_state(false, Long, Some(3.0)), OrbState::Searching);
        assert_eq!(ripple_event_orb_state(true, Long, Some(2.5)), OrbState::Violent);
        assert_eq!(ripple_event_orb_state(true, Short, Some(2.0)), OrbState::Violent);
        assert_eq!(ripple_event_orb_state(true, Long, Some(0.8)), OrbState::Long);
        assert_eq!(ripple_event_orb_state(true, Short, Some(0.8)), OrbState::Short);
        assert_eq!(ripple_event_orb_state(true, Neutral, Some(0.3)), OrbState::Calm);
        assert_eq!(ripple_event_orb_state(true, Neutral, None), OrbState::Calm);
    }
}
