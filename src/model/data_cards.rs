//! Data-page cards, CVD/OI/funding summaries and WS ctx parsing (split from model.rs in 2.10.42; behaviour unchanged).

use super::*;

/// to the default order, never to a broken strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataCard {
    Liq,
    Cvd,
    Oi,
    Trades,
    Screener,
    Funding,
}
impl DataCard {
    pub const ALL: [DataCard; 6] = [
        DataCard::Liq,
        DataCard::Cvd,
        DataCard::Oi,
        DataCard::Trades,
        DataCard::Screener,
        DataCard::Funding,
    ];
    pub fn index(self) -> usize {
        match self {
            DataCard::Liq => 0,
            DataCard::Cvd => 1,
            DataCard::Oi => 2,
            DataCard::Trades => 3,
            DataCard::Screener => 4,
            DataCard::Funding => 5,
        }
    }
    pub fn from_index(i: usize) -> DataCard {
        DataCard::ALL[i.min(5)]
    }
    pub fn key(self) -> &'static str {
        match self {
            DataCard::Liq => "liq",
            DataCard::Cvd => "cvd",
            DataCard::Oi => "oi",
            DataCard::Trades => "trades",
            DataCard::Screener => "screener",
            DataCard::Funding => "funding",
        }
    }
    pub fn from_key(s: &str) -> Option<DataCard> {
        match s.trim().to_ascii_lowercase().as_str() {
            "liq" | "liquidations" | "liquidation" => Some(DataCard::Liq),
            "cvd" => Some(DataCard::Cvd),
            "oi" => Some(DataCard::Oi),
            "trades" | "trade" => Some(DataCard::Trades),
            "screener" | "screen" => Some(DataCard::Screener),
            "funding" | "funding_arb" => Some(DataCard::Funding),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DataCardLayout {
    /// Strip order as card indices, always a
    /// permutation of 0..6 (parse enforces it).
    pub order: [usize; 6],
}
impl Default for DataCardLayout {
    fn default() -> Self {
        DataCardLayout { order: [0, 1, 2, 3, 4, 5] }
    }
}
impl DataCardLayout {
    /// Parse the persisted order. Strict: anything that
    /// is not a full permutation of the six cards
    /// (missing / duplicate / short / unknown -- e.g. a
    /// stale or hand-edited DB value) falls back to the
    /// default order.
    pub fn parse_order(s: Option<&str>) -> [usize; 6] {
        let default = [0, 1, 2, 3, 4, 5];
        let Some(s) = s else { return default };
        let mut order = [0usize; 6];
        let mut seen = [false; 6];
        let parts: Vec<&str> = s.split(',').collect();
        if parts.len() != 6 {
            return default;
        }
        for (i, part) in parts.iter().enumerate() {
            let idx = match DataCard::from_key(part) {
                Some(c) => c.index(),
                None => match part.trim().parse::<usize>() {
                    Ok(n) if n < 6 => n,
                    _ => return default,
                },
            };
            if seen[idx] {
                return default;
            }
            seen[idx] = true;
            order[i] = idx;
        }
        order
    }
    pub fn order_key(order: [usize; 6]) -> String {
        order
            .iter()
            .map(|i| DataCard::from_index(*i).key())
            .collect::<Vec<_>>()
            .join(",")
    }
    pub fn from_db(order: Option<&str>) -> Self {
        DataCardLayout { order: Self::parse_order(order) }
    }
    /// The six strip cards left to right, in the user's
    /// order. Always all six (2.10.32: no on/off mask).
    pub fn strip_cards(&self) -> [DataCard; 6] {
        self.order.map(DataCard::from_index)
    }
    /// Move a card one strip cell left/right (floating
    /// card-header chevrons): swap with the neighbouring
    /// cell, ends stop (no wrap). Returns true when the
    /// order changed (caller persists it).
    pub fn move_card(&mut self, card: DataCard, dir: i32) -> bool {
        let Some(pos) = self.order.iter().position(|i| *i == card.index()) else {
            return false;
        };
        let next = pos as i32 + dir.signum();
        if next < 0 || next as usize >= 6 {
            return false;
        }
        self.order.swap(pos, next as usize);
        true
    }
}

/// Bottom card strip geometry (2.10.32): six equal
/// cells across `strip` (x, y, w, h) with `gap` between
/// them. Pixel-derived: cell width is whatever remains
/// after the gaps, split six ways; the last cell's
/// right edge lands exactly on the strip's right edge.
pub fn card_strip_cells(strip: (f32, f32, f32, f32), gap: f32) -> [(f32, f32, f32, f32); 6] {
    let (x, y, w, h) = strip;
    let cell_w = ((w - gap * 5.0) / 6.0).max(0.0);
    let mut cells = [(0.0, 0.0, 0.0, 0.0); 6];
    for (i, cell) in cells.iter_mut().enumerate() {
        *cell = (x + i as f32 * (cell_w + gap), y, cell_w, h);
    }
    cells
}

/// Floating hover-card rect (2.10.32): sized to stay
/// readable (about the old in-layout card, never
/// full-screen), centred on the hovered strip `cell`,
/// clamped inside `bounds` (the Data-page area) so the
/// leftmost/rightmost cells never push it off-screen,
/// and sitting ABOVE the strip with `gap` clearance so
/// the strip itself stays hoverable underneath. It
/// overlays the trio's lower half by design (hover
/// means float); it never moves the layout.
pub fn card_float_rect(
    cell: (f32, f32, f32, f32),
    strip_top: f32,
    bounds: (f32, f32, f32, f32),
    gap: f32,
) -> (f32, f32, f32, f32) {
    let (bx, by, bw, bh) = bounds;
    let w = (bw * 0.38).clamp(400.0, 580.0).min((bw - 16.0).max(120.0));
    // Height: readable list/sparkline room, capped so
    // the card top never leaves the bounds.
    let max_h = (strip_top - gap - by).max(120.0);
    let h = (bh * 0.55).clamp(280.0, 400.0).min(max_h);
    let cell_cx = cell.0 + cell.2 / 2.0;
    let x = (cell_cx - w / 2.0).clamp(bx, (bx + bw - w).max(bx));
    let y = (strip_top - gap - h).max(by);
    (x, y, w, h)
}

/// Hover open/switch/close state for the card strip
/// (2.10.32). Pure state machine so the feel is unit
/// tested, not eyeballed:
/// - entering a cell opens its card after a short
///   dwell (90ms) so sweeping across the strip does
///   not flash cards, but never feels laggy;
/// - once open, moving to another cell switches
///   instantly (no second dwell);
/// - moving from the cell up into the floating card
///   itself (or the bridge gap between them) keeps it
///   open -- the caller reports that as `in_float`;
/// - leaving strip + float closes after a 150ms grace
///   so a slightly-off pointer path does not flicker;
/// - `blocked` (picker / header menu / cheatsheet /
///   dropdown / context menu open) closes immediately
///   and never opens: floating layers are mutually
///   exclusive, the strip must not pop cards under a
///   menu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardHover {
    pub open: Option<DataCard>,
    candidate: Option<DataCard>,
    candidate_since: f64,
    last_inside: f64,
}
impl Default for CardHover {
    fn default() -> Self {
        CardHover { open: None, candidate: None, candidate_since: 0.0, last_inside: 0.0 }
    }
}
pub const CARD_HOVER_DWELL_SECS: f64 = 0.09;
pub const CARD_HOVER_CLOSE_GRACE_SECS: f64 = 0.15;
impl CardHover {
    /// Advance the state machine. `cell` = card whose
    /// strip cell the pointer is in (None = not on the
    /// strip); `in_float` = pointer inside the open
    /// card or the bridge between card and strip;
    /// `now` = egui input time (seconds). Returns the
    /// card to show this frame.
    pub fn update(
        &mut self,
        cell: Option<DataCard>,
        in_float: bool,
        blocked: bool,
        now: f64,
    ) -> Option<DataCard> {
        if blocked {
            self.open = None;
            self.candidate = None;
            return None;
        }
        if let Some(card) = cell {
            self.last_inside = now;
            if self.open.is_some() {
                // Already open: switch instantly.
                self.open = Some(card);
                self.candidate = None;
            } else if self.candidate == Some(card) {
                if now - self.candidate_since >= CARD_HOVER_DWELL_SECS {
                    self.open = Some(card);
                    self.candidate = None;
                }
            } else {
                self.candidate = Some(card);
                self.candidate_since = now;
            }
            return self.open;
        }
        // Pointer off the strip.
        self.candidate = None;
        if self.open.is_some() {
            if in_float {
                self.last_inside = now;
            } else if now - self.last_inside > CARD_HOVER_CLOSE_GRACE_SECS {
                self.open = None;
            }
        }
        self.open
    }
    /// Seconds until the next state change needs a
    /// repaint (dwell completing / grace expiring), so
    /// the UI can schedule exactly one wake-up instead
    /// of spinning. None = no pending transition.
    pub fn pending_in(&self, now: f64) -> Option<f64> {
        if self.open.is_none() && self.candidate.is_some() {
            return Some((self.candidate_since + CARD_HOVER_DWELL_SECS - now).max(0.0));
        }
        if self.open.is_some() {
            // Grace may be running; wake once to close
            // if the pointer really left. Harmless if
            // the pointer is still inside (update keeps
            // last_inside fresh and this just re-arms).
            return Some((self.last_inside + CARD_HOVER_CLOSE_GRACE_SECS - now).max(0.0));
        }
        None
    }
    pub fn close(&mut self) {
        self.open = None;
        self.candidate = None;
    }
}

/// CVD (cumulative volume delta) over merged trades:
/// signed notional summed in time order, bucketed for
/// the sparkline. Positive = taker buys dominate.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CvdSummary {
    pub cum: f64,
    pub buy_notional: f64,
    pub sell_notional: f64,
    pub n: usize,
}
pub fn cvd_summary(trades: &[TradePrint]) -> CvdSummary {
    let mut s = CvdSummary::default();
    for t in trades {
        if t.px <= 0.0 || t.sz <= 0.0 {
            continue;
        }
        let notional = t.px * t.sz;
        if t.buy {
            s.buy_notional += notional;
            s.cum += notional;
        } else {
            s.sell_notional += notional;
            s.cum -= notional;
        }
        s.n += 1;
    }
    s
}
/// Bucketed cumulative-delta line: (bucket start ms,
/// cum at bucket end), starting from a 0 point at the
/// first bucket so the line's origin is honest.
pub fn cvd_series(trades: &[TradePrint], bucket_ms: i64) -> Vec<(i64, f64)> {
    let mut sorted: Vec<&TradePrint> = trades
        .iter()
        .filter(|t| t.px > 0.0 && t.sz > 0.0)
        .collect();
    if sorted.is_empty() || bucket_ms <= 0 {
        return Vec::new();
    }
    sorted.sort_by_key(|t| t.ts);
    let first_bucket = sorted[0].ts.div_euclid(bucket_ms) * bucket_ms;
    let mut out = vec![(first_bucket, 0.0)];
    let mut cum = 0.0;
    let mut cur_bucket = first_bucket;
    for t in sorted {
        let b = t.ts.div_euclid(bucket_ms) * bucket_ms;
        if b != cur_bucket {
            out.push((cur_bucket, cum));
            cur_bucket = b;
        }
        let notional = t.px * t.sz;
        cum += if t.buy { notional } else { -notional };
    }
    out.push((cur_bucket, cum));
    out
}

/// Open-interest notional and session change.
pub fn oi_notional(open_interest: f64, price: f64) -> f64 {
    if open_interest > 0.0 && price > 0.0 {
        open_interest * price
    } else {
        0.0
    }
}
pub fn oi_change_pct(first: f64, last: f64) -> Option<f64> {
    if first > 0.0 && last > 0.0 {
        Some((last / first - 1.0) * 100.0)
    } else {
        None
    }
}

/// Funding equivalents from the HL hourly rate:
/// (1h, 8h equivalent, APR), all as fractions.
/// Positive funding: longs pay shorts.
pub fn funding_rates(hourly: f64) -> (f64, f64, f64) {
    (hourly, hourly * 8.0, hourly * 24.0 * 365.0)
}

/// Largest prints by notional + the median print and
/// the big-print threshold (8x median, same rule as
/// the footprint purple blocks; uncalibrated).
pub fn big_trades(trades: &[TradePrint], n: usize) -> (Vec<TradePrint>, f64, f64) {
    let mut notionals: Vec<f64> = trades
        .iter()
        .filter(|t| t.px > 0.0 && t.sz > 0.0)
        .map(|t| t.px * t.sz)
        .collect();
    if notionals.is_empty() {
        return (Vec::new(), 0.0, f64::INFINITY);
    }
    notionals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = notionals[notionals.len() / 2];
    let threshold = if notionals.len() >= 8 && median > 0.0 {
        median * 8.0
    } else {
        f64::INFINITY
    };
    let mut top: Vec<TradePrint> = trades
        .iter()
        .copied()
        .filter(|t| t.px > 0.0 && t.sz > 0.0)
        .collect();
    top.sort_by(|a, b| {
        (b.px * b.sz)
            .partial_cmp(&(a.px * a.sz))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(b.ts.cmp(&a.ts))
    });
    top.truncate(n);
    (top, median, threshold)
}

/// Screener row: composite anomaly score from
/// percentile ranks of |24h%| (50%), 24h volume (30%)
/// and |funding| (20%) across the supplied universe.
/// Percentiles keep the three unlike units honest;
/// the weights are a stated, uncalibrated choice.
#[derive(Clone, Debug, PartialEq)]
pub struct ScreenerRow {
    pub coin: String,
    pub chg24_pct: f64,
    pub day_volume: f64,
    pub funding: f64,
    pub score: f64,
}
pub fn screener_rank(markets: &[Market], n: usize) -> Vec<ScreenerRow> {
    let valid: Vec<&Market> = markets
        .iter()
        .filter(|m| m.price > 0.0 && m.prev_day_px > 0.0 && m.day_volume > 0.0)
        .collect();
    if valid.is_empty() {
        return Vec::new();
    }
    let pct_rank = |vals: &[f64], v: f64| -> f64 {
        if vals.len() <= 1 {
            return 1.0;
        }
        let below = vals.iter().filter(|x| **x < v).count() as f64;
        below / (vals.len() - 1) as f64
    };
    let chgs: Vec<f64> = valid.iter().map(|m| m.change_24h_pct().abs()).collect();
    let vols: Vec<f64> = valid.iter().map(|m| m.day_volume.ln()).collect();
    let funds: Vec<f64> = valid.iter().map(|m| m.funding.abs()).collect();
    let mut rows: Vec<ScreenerRow> = valid
        .iter()
        .map(|m| {
            let score = 0.5 * pct_rank(&chgs, m.change_24h_pct().abs())
                + 0.3 * pct_rank(&vols, m.day_volume.ln())
                + 0.2 * pct_rank(&funds, m.funding.abs());
            ScreenerRow {
                coin: m.coin.clone(),
                chg24_pct: m.change_24h_pct(),
                day_volume: m.day_volume,
                funding: m.funding,
                score,
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(
                b.day_volume
                    .partial_cmp(&a.day_volume)
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
            .then(a.coin.cmp(&b.coin))
    });
    rows.truncate(n);
    rows
}

/// Funding extremes across the universe, |funding|
/// descending (candidates only; HL funding only --
/// no cross-venue rate is invented).
pub fn funding_extremes(markets: &[Market], n: usize) -> Vec<(String, f64)> {
    let mut rows: Vec<(String, f64)> = markets
        .iter()
        .filter(|m| m.price > 0.0 && m.funding != 0.0)
        .map(|m| (m.coin.clone(), m.funding))
        .collect();
    rows.sort_by(|a, b| {
        b.1.abs()
            .partial_cmp(&a.1.abs())
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.0.cmp(&b.0))
    });
    rows.truncate(n);
    rows
}

/// Funding "where to send money to earn the fee"
/// suggestions (2.10.43, Yip with the extremes screenshot
/// MEME -0.189% / xyz:KORU -0.184% / xyz:CXMT +0.119%):
/// ranked by |hourly funding| -- the earn rate per
/// settlement -- with the side that RECEIVES it spelled
/// out: positive funding, shorts receive (longs pay);
/// negative funding, longs receive (shorts pay).
/// `earn_per_10k` is the fee on $10k notional held over
/// one settlement at the current rate. This is a ranking
/// of the current rate only: the rate can move before
/// settlement, and price move / fees / slippage are not
/// in the number -- the card says so, and day volume
/// rides along so thin markets are visible, not hidden.
#[derive(Clone, Debug, PartialEq)]
pub struct FundingSuggestion {
    pub coin: String,
    pub funding: f64,
    /// true = go long to receive; false = go short.
    pub long_receives: bool,
    pub earn_per_10k: f64,
    pub day_volume: f64,
}
pub fn funding_suggestions(markets: &[Market], n: usize) -> Vec<FundingSuggestion> {
    let mut rows: Vec<FundingSuggestion> = markets
        .iter()
        .filter(|m| m.price > 0.0 && m.funding != 0.0 && m.day_volume > 0.0)
        .map(|m| FundingSuggestion {
            coin: m.coin.clone(),
            funding: m.funding,
            long_receives: m.funding < 0.0,
            earn_per_10k: m.funding.abs() * 10_000.0,
            day_volume: m.day_volume,
        })
        .collect();
    rows.sort_by(|a, b| {
        b.funding
            .abs()
            .partial_cmp(&a.funding.abs())
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(
                b.day_volume
                    .partial_cmp(&a.day_volume)
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
            .then(a.coin.cmp(&b.coin))
    });
    rows.truncate(n);
    rows
}

/// The suggestion list only appears inside the last
/// 30 minutes before the hourly settlement (Yip:
/// "結算前半小時開始列出") -- earlier than that the
/// rate has too long to flip for a "send money here"
/// list to mean anything, so the card shows the
/// countdown to the window instead.
pub const FUNDING_SUGGEST_WINDOW_SECS: i64 = 30 * 60;
pub fn funding_suggest_window(secs_to_settlement: i64) -> bool {
    secs_to_settlement > 0 && secs_to_settlement <= FUNDING_SUGGEST_WINDOW_SECS
}

/// One real liquidation print (Binance forceOrder).
/// `long_liquidated`: the forced order was a SELL
/// closing a long; BUY = a short was liquidated.
/// Ordinary trades are never dressed up as these.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiqPrint {
    pub ts: i64,
    pub px: f64,
    pub sz: f64,
    pub long_liquidated: bool,
}
impl LiqPrint {
    pub fn notional(&self) -> f64 {
        self.px * self.sz
    }
}
pub fn bn_force_order_path(coin: &str) -> String {
    format!("/market/stream?streams={}@forceOrder", bn_symbol(coin))
}
/// Parse a Binance forceOrder message (combined-stream
/// wrapper or bare). Fields: e="forceOrder", o={s,S,
/// q,p,ap,T,...}; average price `ap` wins over `p`.
pub fn parse_bn_force_order(text: &str) -> Option<LiqPrint> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let d = v.get("data").unwrap_or(&v);
    if d.get("e").and_then(|e| e.as_str()) != Some("forceOrder") {
        return None;
    }
    let o = d.get("o")?;
    let side = o.get("S").and_then(|s| s.as_str())?;
    let sz = o.get("q").and_then(json_f64)?;
    let ap = o.get("ap").and_then(json_f64).unwrap_or(0.0);
    let px = if ap > 0.0 {
        ap
    } else {
        o.get("p").and_then(json_f64)?
    };
    if px <= 0.0 || sz <= 0.0 {
        return None;
    }
    let ts = o
        .get("T")
        .and_then(json_i64)
        .or_else(|| d.get("E").and_then(json_i64))
        .unwrap_or(0);
    Some(LiqPrint {
        ts,
        px,
        sz,
        long_liquidated: side.eq_ignore_ascii_case("SELL"),
    })
}
/// (long-liquidated $, short-liquidated $, count)
/// inside the trailing window.
pub fn liq_summary(prints: &[LiqPrint], now_ms: i64, window_ms: i64) -> (f64, f64, usize) {
    let mut long_usd = 0.0;
    let mut short_usd = 0.0;
    let mut n = 0usize;
    for p in prints {
        if p.ts > 0 && now_ms - p.ts > window_ms {
            continue;
        }
        if p.long_liquidated {
            long_usd += p.notional();
        } else {
            short_usd += p.notional();
        }
        n += 1;
    }
    (long_usd, short_usd, n)
}

/// Click intent for Wall cells / List + picker rows
/// (2.10.31, Yip: single click selects, double click
/// opens the K-line). Single click applies immediately
/// (no double-click wait, so selection never feels
/// laggy); the second click of a double also reports
/// clicked, and double wins. 0 none, 1 select, 2 open.
pub fn click_intent(clicked: bool, double_clicked: bool) -> u8 {
    if double_clicked {
        2
    } else if clicked {
        1
    } else {
        0
    }
}

/// 1m-anomaly threshold: |1m move| at or above this
/// percent shows the 1m% text and the glowing warning
/// frame on Wall cells and ticker capsules. Warning
/// signal only -- the 90m anomaly count / flame heat
/// statistics stay deleted (2.10.37); the rank bubble
/// that returned in 2.10.40 is rank-only.
pub const ANOMALY_MOVE_PCT: f32 = 0.30;

/// WS trunk ticks (2.10.35, Yip: "web socket 即時更新
/// 渲染面數據 後續存db"): ONE Hyperliquid connection
/// feeds every render surface -- allMids (mid price for
/// every coin, ~5s) plus activeAssetCtx for the Wall
/// Top-24 coins (~1s each: mark, prev-day, 24h volume,
/// funding, OI). Ticks are coalesced in the WS thread
/// (latest per coin, flushed at most every 100ms) so the
/// render thread applies at most 10 batches/s however
/// fast the exchange pushes; DB writes follow behind
/// (batched, off the render path). REST meta (default
/// 20s) still owns the full ranking universe, ticker
/// Top-48 lists and candle history -- HL has no single
/// WS channel carrying day volume for every coin, and
/// allMids is price-only.
#[derive(Clone, Debug, PartialEq)]
pub struct CtxTick {
    pub coin: String,
    pub mark: f64,
    pub prev_day: f64,
    pub day_vol: f64,
    pub funding: f64,
    pub open_interest: f64,
}

/// Parse an allMids frame: {"channel":"allMids","data":
/// {"mids":{"BTC":"123.4",...}}}. Spot "@index" keys and
/// non-positive prices are dropped.
pub fn parse_all_mids(text: &str) -> Option<Vec<(String, f64)>> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    if v.get("channel")?.as_str()? != "allMids" {
        return None;
    }
    let mids = v.get("data")?.get("mids")?.as_object()?;
    let mut out: Vec<(String, f64)> = mids
        .iter()
        .filter(|(coin, _)| !coin.starts_with('@'))
        .filter_map(|(coin, px)| {
            let px = px.as_str()?.parse::<f64>().ok()?;
            (px > 0.0).then(|| (coin.clone(), px))
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Some(out)
}

/// Parse an activeAssetCtx frame: {"channel":
/// "activeAssetCtx","data":{"coin":"BTC","ctx":
/// {"markPx":..,"prevDayPx":..,"dayNtlVlm":..,
/// "funding":..,"openInterest":..}}}.
pub fn parse_active_ctx(text: &str) -> Option<CtxTick> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    if v.get("channel")?.as_str()? != "activeAssetCtx" {
        return None;
    }
    let d = v.get("data")?;
    let coin = d.get("coin")?.as_str()?.to_string();
    let ctx = d.get("ctx")?;
    let f = |k: &str| {
        ctx.get(k)
            .and_then(|x| x.as_str())
            .and_then(|x| x.parse::<f64>().ok())
            .unwrap_or(0.0)
    };
    let mark = f("markPx");
    if mark <= 0.0 {
        return None;
    }
    Some(CtxTick {
        coin,
        mark,
        prev_day: f("prevDayPx"),
        day_vol: f("dayNtlVlm"),
        funding: f("funding"),
        open_interest: f("openInterest"),
    })
}

/// Coalesce a burst of ctx ticks to the latest per coin
/// (render only ever needs the newest value), sorted by
/// coin for stable application order.
pub fn coalesce_ctx(ticks: Vec<CtxTick>) -> Vec<CtxTick> {
    let mut map: std::collections::HashMap<String, CtxTick> =
        std::collections::HashMap::new();
    for t in ticks {
        map.insert(t.coin.clone(), t);
    }
    let mut out: Vec<CtxTick> = map.into_values().collect();
    out.sort_by(|a, b| a.coin.cmp(&b.coin));
    out
}

/// Apply one ctx tick onto a market row in place.
/// Zero/absent fields never overwrite known values.
pub fn apply_ctx_tick(m: &mut Market, t: &CtxTick) {
    if t.mark > 0.0 {
        m.price = t.mark;
    }
    if t.prev_day > 0.0 {
        m.prev_day_px = t.prev_day;
    }
    if t.day_vol > 0.0 {
        m.day_volume = t.day_vol;
    }
    m.funding = t.funding;
    if t.open_interest > 0.0 {
        m.open_interest = t.open_interest;
    }
}

/// Live rank order (indices into `markets`) by 24h
/// volume, descending; ties keep the current order.
pub fn live_rank_order(markets: &[Market]) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..markets.len()).collect();
    idx.sort_by(|&a, &b| {
        markets[b]
            .day_volume
            .partial_cmp(&markets[a].day_volume)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.cmp(&b))
    });
    idx
}

/// 1m price move % from a (ts_ms, price) ring: the
/// oldest sample at or before 55s ago vs `price`.
/// None until the ring covers ~1m (no fake signal).
pub fn move_1m_pct(
    hist: &std::collections::VecDeque<(i64, f64)>,
    now_ms: i64,
    price: f64,
) -> Option<f32> {
    let (_, old) = hist.iter().find(|(ts, _)| now_ms - ts >= 55_000)?;
    if *old <= 0.0 || price <= 0.0 {
        return None;
    }
    Some(((price / old - 1.0) * 100.0) as f32)
}

/// WS reconnect backoff: 1,2,4,8,16,30,30... seconds.
pub fn ws_backoff_secs(attempt: u32) -> u64 {
    (1u64 << attempt.min(5)).min(30)
}

/// Trunk data is stale when nothing arrived for 15s
/// (allMids pushes ~5s, ctx ~1s, so 15s of silence is a
/// dead feed, never dressed up as live).
pub fn ws_data_stale(last_ms: Option<i64>, now_ms: i64) -> bool {
    match last_ms {
        Some(t) => now_ms - t > 15_000,
        None => true,
    }
}

/// DB batch gate (render-first): flush accumulated WS
/// candle updates to the DB writer at most every
/// `interval_ms`, and only when something is dirty.
pub fn ws_db_flush_due(last_flush_ms: i64, now_ms: i64, dirty: bool, interval_ms: i64) -> bool {
    dirty && now_ms - last_flush_ms >= interval_ms
}



#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    #[test]
    fn ws_trunk_parse_coalesce_and_apply() {
        // allMids: spot @keys and bad prices dropped.
        let mids = parse_all_mids(
            r#"{"channel":"allMids","data":{"mids":{"BTC":"100.5","ETH":"10","@107":"1","SOL":"0"}}}"#,
        )
        .unwrap();
        assert_eq!(mids, vec![("BTC".to_string(), 100.5), ("ETH".to_string(), 10.0)]);
        assert_eq!(parse_all_mids(r#"{"channel":"candle","data":{}}"#), None);
        // activeAssetCtx: full ctx fields.
        let tick = parse_active_ctx(
            r#"{"channel":"activeAssetCtx","data":{"coin":"xyz:TSLA","ctx":{"markPx":"250.5","prevDayPx":"240","dayNtlVlm":"1234567","funding":"0.0001","openInterest":"999"}}}"#,
        )
        .unwrap();
        assert_eq!(tick.coin, "xyz:TSLA");
        assert_eq!(tick.mark, 250.5);
        assert_eq!(tick.day_vol, 1234567.0);
        assert_eq!(parse_active_ctx(r#"{"channel":"allMids","data":{}}"#), None);
        // Coalesce: latest per coin wins, sorted.
        let mk = |coin: &str, mark: f64| CtxTick {
            coin: coin.into(), mark, prev_day: 0.0, day_vol: 0.0,
            funding: 0.0, open_interest: 0.0,
        };
        let out = coalesce_ctx(vec![mk("ETH", 1.0), mk("BTC", 2.0), mk("ETH", 3.0)]);
        assert_eq!(out.len(), 2);
        assert_eq!((out[0].coin.as_str(), out[0].mark), ("BTC", 2.0));
        assert_eq!((out[1].coin.as_str(), out[1].mark), ("ETH", 3.0));
        // Apply: zero fields never overwrite known values.
        let mut m = Market {
            coin: "BTC".into(), price: 100.0, prev_day_px: 90.0,
            day_volume: 5.0, funding: 0.0, open_interest: 7.0,
            day_high: 0.0, day_low: 0.0,
        };
        apply_ctx_tick(&mut m, &mk("BTC", 101.0));
        assert_eq!(m.price, 101.0);
        assert_eq!(m.prev_day_px, 90.0);
        assert_eq!(m.day_volume, 5.0);
        assert_eq!(m.open_interest, 7.0);
        // Live rank order by volume, ties stable.
        let mk_m = |coin: &str, vol: f64| Market {
            coin: coin.into(), price: 1.0, prev_day_px: 1.0,
            day_volume: vol, funding: 0.0, open_interest: 0.0,
            day_high: 0.0, day_low: 0.0,
        };
        let markets = vec![mk_m("A", 10.0), mk_m("B", 30.0), mk_m("C", 30.0)];
        assert_eq!(live_rank_order(&markets), vec![1, 2, 0]);
    }

    #[test]
    fn ws_trunk_move_backoff_stale_and_db_batch() {
        // 1m move needs ~55s of ring coverage.
        let mut hist = std::collections::VecDeque::new();
        hist.push_back((0i64, 100.0f64));
        assert_eq!(move_1m_pct(&hist, 30_000, 101.0), None);
        let mv = move_1m_pct(&hist, 60_000, 100.42).unwrap();
        assert!((mv - 0.42).abs() < 0.001);
        // Backoff doubles to the 30s cap.
        assert_eq!(
            (0..8).map(ws_backoff_secs).collect::<Vec<_>>(),
            vec![1, 2, 4, 8, 16, 30, 30, 30]
        );
        // Stale after 15s of silence; never-live is stale.
        assert!(ws_data_stale(None, 100_000));
        assert!(!ws_data_stale(Some(90_000), 100_000));
        assert!(ws_data_stale(Some(80_000), 100_000));
        // DB batch: dirty + interval elapsed, render first.
        assert!(!ws_db_flush_due(0, 4_999, true, 5_000));
        assert!(ws_db_flush_due(0, 5_000, true, 5_000));
        assert!(!ws_db_flush_due(0, 60_000, false, 5_000));
    }

    #[test]
    fn data_card_layout_order_move_and_migration() {
        // Default order; strip always shows all six
        // (2.10.32: no mask can hide a cell).
        let d = DataCardLayout::default();
        assert_eq!(d.order, [0, 1, 2, 3, 4, 5]);
        assert_eq!(d.strip_cards(), DataCard::ALL);
        // Order parse: valid permutation kept, bad DB
        // values (dup / short / unknown / empty) fall
        // back to the default order -- a stale 2.10.31
        // row or hand-edited value never breaks the
        // strip. (The old data_cards / data_card_density
        // keys are not read at all any more.)
        assert_eq!(
            DataCardLayout::parse_order(Some("funding,liq,cvd,oi,trades,screener")),
            [5, 0, 1, 2, 3, 4]
        );
        assert_eq!(DataCardLayout::parse_order(Some("liq,liq,cvd,oi,trades,screener")), [0, 1, 2, 3, 4, 5]);
        assert_eq!(DataCardLayout::parse_order(Some("liq,cvd")), [0, 1, 2, 3, 4, 5]);
        assert_eq!(DataCardLayout::parse_order(Some("x,y,z,a,b,c")), [0, 1, 2, 3, 4, 5]);
        assert_eq!(DataCardLayout::parse_order(Some("")), [0, 1, 2, 3, 4, 5]);
        assert_eq!(DataCardLayout::parse_order(Some("none")), [0, 1, 2, 3, 4, 5]);
        assert_eq!(DataCardLayout::parse_order(None), [0, 1, 2, 3, 4, 5]);
        assert_eq!(
            DataCardLayout::order_key([5, 0, 1, 2, 3, 4]),
            "funding,liq,cvd,oi,trades,screener"
        );
        // Round trip: order -> key -> parse is identity
        // (what save_data_cards writes is what startup
        // reads back).
        let mut l = DataCardLayout::from_db(Some("funding,liq,cvd,oi,trades,screener"));
        assert_eq!(
            l.strip_cards(),
            [
                DataCard::Funding,
                DataCard::Liq,
                DataCard::Cvd,
                DataCard::Oi,
                DataCard::Trades,
                DataCard::Screener
            ]
        );
        assert_eq!(
            DataCardLayout::parse_order(Some(&DataCardLayout::order_key(l.order))),
            l.order
        );
        // Chevron move: swap with neighbour, ends stop,
        // no wrap; persisted order reflects the swap.
        assert!(l.move_card(DataCard::Liq, -1));
        assert_eq!(l.order, [0, 5, 1, 2, 3, 4]);
        assert!(!l.move_card(DataCard::Liq, -1), "left end stops");
        assert!(l.move_card(DataCard::Screener, -1));
        assert_eq!(l.order, [0, 5, 1, 2, 4, 3]);
        assert!(!l.move_card(DataCard::Trades, 1), "right end stops");
        assert_eq!(
            DataCardLayout::order_key(l.order),
            "liq,funding,cvd,oi,screener,trades"
        );
    }

    #[test]
    fn data_card_strip_cells_equal_split() {
        // Six equal cells, gaps accounted, last cell
        // flush with the strip's right edge.
        let strip = (100.0, 800.0, 1200.0, 46.0);
        let cells = card_strip_cells(strip, 8.0);
        let w = cells[0].2;
        for (i, c) in cells.iter().enumerate() {
            assert_eq!(c.2, w, "cell {i} same width");
            assert_eq!(c.1, 800.0);
            assert_eq!(c.3, 46.0);
            if i > 0 {
                let prev = cells[i - 1];
                assert!((c.0 - (prev.0 + prev.2) - 8.0).abs() < 0.001, "gap {i}");
            }
        }
        assert!((cells[0].0 - 100.0).abs() < 0.001);
        assert!((cells[5].0 + cells[5].2 - 1300.0).abs() < 0.001, "flush right");
        // Narrow strip still splits evenly, never negative.
        let narrow = card_strip_cells((0.0, 0.0, 600.0, 46.0), 8.0);
        assert!(narrow.iter().all(|c| c.2 > 90.0));
        assert!((narrow[5].0 + narrow[5].2 - 600.0).abs() < 0.001);
    }

    #[test]
    fn data_card_float_rect_clamps_and_clears_strip() {
        // Data area 1200x700 at (100,100), strip top at
        // y=754 (46px strip at the bottom), gap 8.
        let bounds = (100.0, 100.0, 1200.0, 700.0);
        let strip = (100.0, 754.0, 1200.0, 46.0);
        let cells = card_strip_cells(strip, 8.0);
        let left = card_float_rect(cells[0], strip.1, bounds, 8.0);
        let mid = card_float_rect(cells[2], strip.1, bounds, 8.0);
        let right = card_float_rect(cells[5], strip.1, bounds, 8.0);
        for (name, r) in [("left", left), ("mid", mid), ("right", right)] {
            // Inside bounds horizontally, never off-screen.
            assert!(r.0 >= bounds.0, "{name} left inside");
            assert!(r.0 + r.2 <= bounds.0 + bounds.2 + 0.001, "{name} right inside");
            // Above the strip: bottom clears strip top
            // by the gap, strip stays hoverable.
            assert!((r.1 + r.3 - (strip.1 - 8.0)).abs() < 0.001, "{name} above strip");
            assert!(r.1 >= bounds.1, "{name} top inside");
            // Readable size, not full-screen.
            assert!(r.2 >= 400.0 && r.2 <= 580.0, "{name} width {}", r.2);
            assert!(r.3 >= 280.0 && r.3 <= 400.0, "{name} height {}", r.3);
            assert!(r.2 < bounds.2 && r.3 < bounds.3, "{name} not fullscreen");
        }
        // Edge cells clamp to the bounds edges; the
        // middle cell centres on its cell.
        assert!((left.0 - bounds.0).abs() < 0.001, "left clamped to edge");
        assert!((right.0 + right.2 - (bounds.0 + bounds.2)).abs() < 0.001, "right clamped");
        let mid_cx = cells[2].0 + cells[2].2 / 2.0;
        assert!(((mid.0 + mid.2 / 2.0) - mid_cx).abs() < 0.001, "mid centred on cell");
        // Short window: height shrinks to fit above the
        // strip instead of running off the top.
        let short_bounds = (0.0, 0.0, 900.0, 420.0);
        let short_strip = (0.0, 374.0, 900.0, 46.0);
        let short_cells = card_strip_cells(short_strip, 8.0);
        let r = card_float_rect(short_cells[0], short_strip.1, short_bounds, 8.0);
        assert!(r.1 >= 0.0 && r.1 + r.3 <= short_strip.1 - 8.0 + 0.001);
    }

    #[test]
    fn data_card_hover_dwell_switch_keep_close_blocked() {
        let mut h = CardHover::default();
        // Sweeping across: candidate only, no flash
        // before the dwell elapses.
        assert_eq!(h.update(Some(DataCard::Cvd), false, false, 10.0), None);
        assert_eq!(h.update(Some(DataCard::Oi), false, false, 10.05), None);
        assert!(h.pending_in(10.05).is_some());
        // Dwell on one cell opens it.
        assert_eq!(h.update(Some(DataCard::Oi), false, false, 10.15), Some(DataCard::Oi));
        // Moving to another cell switches instantly.
        assert_eq!(
            h.update(Some(DataCard::Funding), false, false, 10.16),
            Some(DataCard::Funding)
        );
        // Pointer up into the floating card: stays open
        // indefinitely.
        assert_eq!(h.update(None, true, false, 11.0), Some(DataCard::Funding));
        assert_eq!(h.update(None, true, false, 12.0), Some(DataCard::Funding));
        // Leaving strip + float: grace, then close.
        assert_eq!(h.update(None, false, false, 12.10), Some(DataCard::Funding));
        assert_eq!(h.update(None, false, false, 12.30), None);
        // Re-enter during grace keeps it open (no flicker).
        assert_eq!(h.update(Some(DataCard::Liq), false, false, 13.0), None);
        assert_eq!(h.update(Some(DataCard::Liq), false, false, 13.10), Some(DataCard::Liq));
        assert_eq!(h.update(None, false, false, 13.15), Some(DataCard::Liq));
        assert_eq!(h.update(Some(DataCard::Liq), false, false, 13.20), Some(DataCard::Liq));
        assert_eq!(h.update(None, false, false, 13.60), None);
        // Blocked (menu/picker/context open): closes at
        // once and never opens under the layer.
        assert_eq!(h.update(Some(DataCard::Cvd), false, false, 14.0), None);
        assert_eq!(h.update(Some(DataCard::Cvd), false, false, 14.10), Some(DataCard::Cvd));
        assert_eq!(h.update(Some(DataCard::Cvd), false, true, 14.11), None);
        assert_eq!(h.update(Some(DataCard::Cvd), false, true, 14.30), None);
        // After unblock the dwell starts fresh.
        assert_eq!(h.update(Some(DataCard::Cvd), false, false, 14.31), None);
        assert_eq!(h.update(Some(DataCard::Cvd), false, false, 14.41), Some(DataCard::Cvd));
        h.close();
        assert_eq!(h.open, None);
        assert_eq!(h.pending_in(14.41), None);
    }

    fn tp(ts: i64, px: f64, sz: f64, buy: bool) -> TradePrint {
        TradePrint { ts, px, sz, buy, src: 3 }
    }

    #[test]
    fn cvd_series_and_summary() {
        let trades = vec![
            tp(0, 100.0, 2.0, true),       // +200
            tp(30_000, 100.0, 1.0, false), // -100
            tp(61_000, 100.0, 3.0, true),  // +300
            tp(62_000, 0.0, 5.0, true),    // invalid, skipped
        ];
        let s = cvd_summary(&trades);
        assert_eq!(s.cum, 400.0);
        assert_eq!(s.buy_notional, 500.0);
        assert_eq!(s.sell_notional, 100.0);
        assert_eq!(s.n, 3);
        let series = cvd_series(&trades, 60_000);
        assert_eq!(series, vec![(0, 0.0), (0, 100.0), (60_000, 400.0)]);
        assert!(cvd_series(&[], 60_000).is_empty());
        assert!(cvd_series(&trades, 0).is_empty());
    }

    #[test]
    fn oi_and_funding_math() {
        assert_eq!(oi_notional(10.0, 100.0), 1000.0);
        assert_eq!(oi_notional(0.0, 100.0), 0.0);
        assert_eq!(oi_change_pct(1000.0, 1100.0), Some(10.000000000000009));
        assert_eq!(oi_change_pct(0.0, 1100.0), None);
        let (h1, h8, apr) = funding_rates(0.0001);
        assert!((h1 - 0.0001).abs() < 1e-12);
        assert!((h8 - 0.0008).abs() < 1e-12);
        assert!((apr - 0.876).abs() < 1e-9);
        let (n1, _, napr) = funding_rates(-0.0002);
        assert!(n1 < 0.0 && napr < 0.0);
    }

    #[test]
    fn big_trades_top_and_threshold() {
        let mut trades: Vec<TradePrint> = (0..10)
            .map(|i| tp(i * 1000, 100.0, 1.0, i % 2 == 0))
            .collect();
        trades.push(tp(99_000, 100.0, 50.0, true)); // 5000
        trades.push(tp(98_000, 100.0, 20.0, false)); // 2000
        let (top, median, threshold) = big_trades(&trades, 3);
        assert_eq!(top.len(), 3);
        assert_eq!(top[0].px * top[0].sz, 5000.0);
        assert_eq!(top[1].px * top[1].sz, 2000.0);
        assert_eq!(median, 100.0);
        assert_eq!(threshold, 800.0);
        // Too few prints: no threshold judgement.
        let (_, _, th) = big_trades(&trades[..3], 3);
        assert!(th.is_infinite());
        assert!(big_trades(&[], 3).0.is_empty());
    }

    fn mkt(coin: &str, price: f64, prev: f64, vol: f64, funding: f64) -> Market {
        Market {
            coin: coin.to_string(),
            price,
            prev_day_px: prev,
            day_volume: vol,
            funding,
            open_interest: 0.0,
            day_high: 0.0,
            day_low: 0.0,
        }
    }

    #[test]
    fn screener_and_funding_extremes_rank() {
        let markets = vec![
            mkt("AAA", 110.0, 100.0, 3_000_000.0, 0.0001), // +10%
            mkt("BBB", 99.0, 100.0, 50_000_000.0, -0.001), // -1%, huge vol, extreme funding
            mkt("CCC", 101.0, 100.0, 2_000_000.0, 0.0002),
            mkt("DDD", 0.0, 100.0, 9_000_000.0, 0.01), // invalid price, excluded
        ];
        let rows = screener_rank(&markets, 3);
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|r| r.coin != "DDD"));
        // Scores are ordered and bounded.
        assert!(rows[0].score >= rows[1].score && rows[1].score >= rows[2].score);
        assert!(rows.iter().all(|r| (0.0..=1.0).contains(&r.score)));
        // AAA has the top |24h%| percentile (50% weight).
        assert_eq!(rows[0].coin, "AAA");
        assert!((rows[0].chg24_pct - 10.0).abs() < 1e-9);
        assert!(screener_rank(&[], 5).is_empty());
        let ex = funding_extremes(&markets, 2);
        assert_eq!(ex[0], ("BBB".to_string(), -0.001));
        assert_eq!(ex[1], ("CCC".to_string(), 0.0002));
    }

    #[test]
    fn funding_suggestions_direction_earn_and_window() {
        // Yip's screenshot values (hourly fractions).
        let markets = vec![
            mkt("MEME", 1.0, 1.0, 5_000_000.0, -0.00189),
            mkt("xyz:KORU", 10.0, 10.0, 800_000.0, -0.00184),
            mkt("xyz:CXMT", 20.0, 20.0, 300_000.0, 0.00119),
            mkt("BTC", 50_000.0, 50_000.0, 3_000_000_000.0, 0.0001),
            mkt("ZERO", 1.0, 1.0, 1_000_000.0, 0.0), // no fee, excluded
            mkt("NOVOL", 1.0, 1.0, 0.0, -0.01), // no volume, excluded
        ];
        let rows = funding_suggestions(&markets, 10);
        assert_eq!(rows.len(), 4);
        // Ranked by earn rate; negative funding = long receives.
        assert_eq!(rows[0].coin, "MEME");
        assert!(rows[0].long_receives);
        assert!((rows[0].earn_per_10k - 18.9).abs() < 1e-9);
        assert_eq!(rows[1].coin, "xyz:KORU");
        assert!(rows[1].long_receives);
        // Positive funding = short receives.
        assert_eq!(rows[2].coin, "xyz:CXMT");
        assert!(!rows[2].long_receives);
        assert!((rows[2].earn_per_10k - 11.9).abs() < 1e-9);
        assert_eq!(rows[3].coin, "BTC");
        assert!(funding_suggestions(&[], 5).is_empty());
        // Window: last 30 minutes before settlement only.
        assert!(funding_suggest_window(1800));
        assert!(funding_suggest_window(1));
        assert!(!funding_suggest_window(1801));
        assert!(!funding_suggest_window(3600));
        assert!(!funding_suggest_window(0));
    }

}
