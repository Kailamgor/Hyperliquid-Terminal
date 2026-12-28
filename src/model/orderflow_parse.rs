//! Orderflow maths and BN/OKX/Lighter/HL parsers (split from model.rs in 2.10.42; behaviour unchanged).

use super::*;

/// taker sold (side "A"). Notional = px*sz (USD).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TradePrint {
    pub ts: i64,
    pub px: f64,
    pub sz: f64,
    pub buy: bool,
    /// Source index (2.10.28): 0 BN, 1 OKX, 2 LIT, 3 HYPE.
    /// Heatmap bubbles edge-colour by source; footprint
    /// mixing sums notionals regardless of source.
    pub src: u8,
}

/// One aggregated order-book level (HL l2Book, ~20/side).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BookLevel {
    pub px: f64,
    pub sz: f64,
    pub n: u32,
}

/// Nice 1/2.5/5/10 bucket width near `raw` (footprint rows,
/// heatmap rows). BTC 1m range ~$400/18 rows -> $25.
pub fn nice_bucket(raw: f64) -> f64 {
    if !(raw > 0.0) || !raw.is_finite() {
        return 1.0;
    }
    let mag = 10f64.powf(raw.log10().floor());
    let r = raw / mag;
    let step = if r < 1.5 {
        1.0
    } else if r < 3.5 {
        2.5
    } else if r < 7.5 {
        5.0
    } else {
        10.0
    };
    step * mag
}

pub fn bucket_idx(px: f64, bucket: f64) -> i64 {
    if bucket <= 0.0 {
        return 0;
    }
    (px / bucket).floor() as i64
}

/// Footprint aggregation: (candle_open_ts, bucket) ->
/// (buy_notional, sell_notional). Candle open is floored
/// from trade time by tf; trades outside [from,to) dropped.
pub fn aggregate_footprint(
    trades: &[TradePrint],
    tf_ms: i64,
    bucket: f64,
    from_ts: i64,
    to_ts: i64,
) -> std::collections::BTreeMap<(i64, i64), (f64, f64)> {
    let mut out: std::collections::BTreeMap<(i64, i64), (f64, f64)> =
        std::collections::BTreeMap::new();
    if tf_ms <= 0 || bucket <= 0.0 {
        return out;
    }
    for t in trades {
        if t.ts < from_ts || t.ts >= to_ts || t.px <= 0.0 || t.sz <= 0.0 {
            continue;
        }
        let candle = t.ts - t.ts.rem_euclid(tf_ms);
        let e = out.entry((candle, bucket_idx(t.px, bucket))).or_insert((0.0, 0.0));
        if t.buy {
            e.0 += t.px * t.sz;
        } else {
            e.1 += t.px * t.sz;
        }
    }
    out
}

/// Signed notional label, cryexc style: +1.2M / -478K / +900.
pub fn fmt_delta(v: f64) -> String {
    let sign = if v < 0.0 { "-" } else { "+" };
    let a = v.abs();
    if a >= 1_000_000.0 {
        format!("{sign}{:.1}M", a / 1_000_000.0)
    } else if a >= 1_000.0 {
        format!("{sign}{:.0}K", a / 1_000.0)
    } else {
        format!("{sign}{:.0}", a)
    }
}

/// Log intensity 0..=1 for a cell/book quantity vs window max.
pub fn log_intensity(v: f64, max: f64) -> f32 {
    if v <= 0.0 || max <= 0.0 {
        return 0.0;
    }
    ((1.0 + v).ln() / (1.0 + max).ln()).clamp(0.0, 1.0) as f32
}

/// Footprint grid geometry (2.10.29): the single source
/// of truth for cell placement. Every cell rect is
/// derived from (column, absolute bucket index) only --
/// never from the data -- so cells cannot overlap, empty
/// buckets keep their row, and a price-range change
/// cannot shift a bucket to a different row identity:
/// bucket `idx` always means prices
/// `[idx*bucket, (idx+1)*bucket)`. Fixed gaps: 2px
/// horizontally (1px inset each side), 1px vertically.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FpGrid {
    pub left: f32,
    pub top: f32,
    pub col_w: f32,
    pub row_h: f32,
    pub top_idx: i64,
    pub bot_idx: i64,
    pub bucket: f64,
}
impl FpGrid {
    pub fn rows(&self) -> i64 {
        (self.top_idx - self.bot_idx + 1).max(1)
    }
    /// Cell rect (x, y, w, h) for column `col` and
    /// absolute bucket `idx`; None when outside the grid.
    pub fn cell_rect(&self, col: usize, idx: i64) -> Option<(f32, f32, f32, f32)> {
        if idx > self.top_idx || idx < self.bot_idx || self.col_w <= 2.0 || self.row_h <= 1.0 {
            return None;
        }
        let x = self.left + col as f32 * self.col_w + 1.0;
        let y = self.top + (self.top_idx - idx) as f32 * self.row_h + 0.5;
        Some((x, y, self.col_w - 2.0, self.row_h - 1.0))
    }
    /// Column centre x: stats rows and the wick spine
    /// share this, so they always align with the cells.
    pub fn col_center(&self, col: usize) -> f32 {
        self.left + col as f32 * self.col_w + self.col_w / 2.0
    }
    /// Column under pointer x (clamped to `cols`).
    pub fn col_at_x(&self, x: f32, cols: usize) -> Option<usize> {
        if cols == 0 || self.col_w <= 0.0 || x < self.left {
            return None;
        }
        let i = ((x - self.left) / self.col_w).floor() as usize;
        (i < cols).then_some(i)
    }
    /// Absolute bucket index under pointer y.
    pub fn bucket_at_y(&self, y: f32) -> Option<i64> {
        if self.row_h <= 0.0 || y < self.top {
            return None;
        }
        let r = ((y - self.top) / self.row_h).floor() as i64;
        let idx = self.top_idx - r;
        (idx >= self.bot_idx).then_some(idx)
    }
    /// Price range [lo, hi) a bucket index stands for;
    /// the axis label and hover readout both use this.
    pub fn bucket_range(&self, idx: i64) -> (f64, f64) {
        (idx as f64 * self.bucket, (idx + 1) as f64 * self.bucket)
    }
    /// Y of a price inside its bucket row, proportional
    /// within the row (wick endpoints); clamped to grid.
    pub fn y_of_price(&self, px: f64) -> f32 {
        let idx = bucket_idx(px, self.bucket).clamp(self.bot_idx, self.top_idx);
        let (lo, _hi) = self.bucket_range(idx);
        let frac = if self.bucket > 0.0 {
            ((px - lo) / self.bucket).clamp(0.0, 1.0) as f32
        } else {
            0.5
        };
        self.top + (self.top_idx - idx) as f32 * self.row_h + (1.0 - frac) * self.row_h
    }
}

/// Purple big-block threshold (2.10.29): a footprint
/// cell whose total traded notional (buy+sell) reaches
/// 8x the median non-empty cell total in the visible
/// window is drawn as a purple block labelled with its
/// notional. Adaptive (no absolute dollar floor, so it
/// scales across coins); UNCALIBRATED heuristic -- it
/// marks large traded clusters only, never spoofing or
/// iceberg intent. Returns f64::INFINITY when there are
/// too few cells to judge (<8), so nothing is marked.
pub fn big_block_threshold(cell_totals: &[f64]) -> f64 {
    let mut v: Vec<f64> = cell_totals.iter().copied().filter(|t| *t > 0.0).collect();
    if v.len() < 8 {
        return f64::INFINITY;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = v[v.len() / 2];
    if median <= 0.0 {
        return f64::INFINITY;
    }
    median * 8.0
}

pub fn is_big_block(cell_total: f64, threshold: f64) -> bool {
    cell_total > 0.0 && cell_total >= threshold
}

/// Unsigned notional label for purple blocks: 11M / 478K.
pub fn fmt_notional(v: f64) -> String {
    let a = v.abs();
    if a >= 1_000_000.0 {
        let m = a / 1_000_000.0;
        if m >= 100.0 {
            format!("{m:.0}M")
        } else {
            format!("{m:.1}M")
        }
    } else if a >= 1_000.0 {
        format!("{:.0}K", a / 1_000.0)
    } else {
        format!("{a:.0}")
    }
}

/// Heatmap cell alpha (2.10.29): log intensity with a
/// hard cap so dense book columns stay a translucent
/// narrow band on the dark ground instead of fusing
/// into a solid red/green wall (2.10.28 screenshot).
/// User opacity still scales it via of_alpha.
/// Heatmap intensity (2.10.29): sqrt of the value/max
/// ratio. Log intensity saturates near 0.9 for ordinary
/// book buckets (ln(50k)/ln(130k)), which fused the
/// whole band into a solid wall; sqrt keeps mid-book
/// buckets visibly fainter than the largest wall.
pub fn heat_intensity(v: f64, max: f64) -> f32 {
    if v <= 0.0 || max <= 0.0 {
        return 0.0;
    }
    ((v / max).sqrt()).clamp(0.0, 1.0) as f32
}

pub fn heat_alpha(inten: f32, pct: u8) -> u8 {
    let i = inten.clamp(0.0, 1.0);
    // Cubic falloff: only near-max buckets approach
    // the cap; the dense mid-book stays faint so the
    // band reads narrow on black, not a solid wall.
    of_alpha((10.0 + 118.0 * i * i * i).min(128.0) as u8, pct)
}

/// Footprint cell alpha (2.10.29): strong but never
/// fully opaque, so the grid ground/gaps stay visible
/// between cells at any user opacity.
pub fn fp_cell_alpha(inten: f32, pct: u8) -> u8 {
    let i = inten.clamp(0.0, 1.0);
    of_alpha((52.0 + 183.0 * i).min(235.0) as u8, pct)
}

/// Bid share of top-N book notional, 0..=1 (DOM imbalance).
pub fn book_imbalance(bids: &[BookLevel], asks: &[BookLevel]) -> f64 {
    let b: f64 = bids.iter().map(|l| l.px * l.sz).sum();
    let a: f64 = asks.iter().map(|l| l.px * l.sz).sum();
    if b + a <= 0.0 {
        0.5
    } else {
        b / (b + a)
    }
}

/// Multi-source orderflow (2.10.28, Data page): the user
/// picks any mix of BN (Binance Futures) / OKX / LIT
/// (Lighter) / HYPE (Hyperliquid), default HYPE only, at
/// least one always on. Mixing rule (Sigma): footprint
/// delta sums trade notionals across enabled sources into
/// the same candle/bucket cells; DOM merges books by
/// price bucket (quantities add, each venue's own prices,
/// no basis correction); heatmap samples the merged book
/// and shows every enabled source's bubbles. A single
/// enabled source behaves exactly like 2.10.27.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfSource {
    Bn,
    Okx,
    Lit,
    Hype,
}
impl OfSource {
    pub const ALL: [OfSource; 4] = [OfSource::Bn, OfSource::Okx, OfSource::Lit, OfSource::Hype];
    pub fn index(self) -> usize {
        match self {
            OfSource::Bn => 0,
            OfSource::Okx => 1,
            OfSource::Lit => 2,
            OfSource::Hype => 3,
        }
    }
    pub fn from_index(i: usize) -> OfSource {
        OfSource::ALL[i.min(3)]
    }
    pub fn label(self) -> &'static str {
        match self {
            OfSource::Bn => "BN",
            OfSource::Okx => "OKX",
            OfSource::Lit => "LIT",
            OfSource::Hype => "HYPE",
        }
    }
    /// Honest depth coverage per venue, shown on panels.
    /// Short depth form for multi-source panel titles.
    pub fn depth_label_compact(self, zh: bool) -> &'static str {
        match (self, zh) {
            (OfSource::Bn, _) => "BN20",
            (OfSource::Okx, _) => "OKX5",
            (OfSource::Lit, true) => "LIT全",
            (OfSource::Lit, false) => "LIT-full",
            (OfSource::Hype, _) => "HL~20",
        }
    }

    pub fn depth_label(self, zh: bool) -> &'static str {
        match (self, zh) {
            (OfSource::Bn, true) => "BN20檔",
            (OfSource::Bn, false) => "BN20",
            (OfSource::Okx, true) => "OKX5檔",
            (OfSource::Okx, false) => "OKX5",
            (OfSource::Lit, true) => "LIT全簿",
            (OfSource::Lit, false) => "LIT-full",
            (OfSource::Hype, true) => "HL~20檔",
            (OfSource::Hype, false) => "HL~20",
        }
    }
}

/// Toggle one source in the enabled mask. Returns None
/// when the toggle would switch the last enabled source
/// off (at-least-one rule; the UI shows a notice instead).
pub fn toggle_of_source(mask: [bool; 4], idx: usize) -> Option<[bool; 4]> {
    if idx >= 4 {
        return None;
    }
    let mut next = mask;
    next[idx] = !next[idx];
    if next.iter().all(|on| !*on) {
        None
    } else {
        Some(next)
    }
}

/// Panel title source combination: "HYPE" alone, or
/// "Σ BN+HYPE" for a mix (chip order BN/OKX/LIT/HYPE).
pub fn of_source_combo_label(mask: [bool; 4]) -> String {
    let on: Vec<&str> = OfSource::ALL
        .iter()
        .filter(|s| mask[s.index()])
        .map(|s| s.label())
        .collect();
    match on.len() {
        0 => "—".to_string(),
        1 => on[0].to_string(),
        _ => format!("Σ {}", on.join("+")),
    }
}

/// Red/green opacity (2.10.28): user slider 20..=100%,
/// default 85 (denser than 2.10.27's baked alphas).
pub fn clamp_of_alpha_pct(pct: i64) -> u8 {
    pct.clamp(20, 100) as u8
}

/// Scale a baked panel alpha by the user opacity percent.
/// Text never goes through here (stays readable).
pub fn of_alpha(base: u8, pct: u8) -> u8 {
    let pct = clamp_of_alpha_pct(pct as i64) as u32;
    ((base as u32 * pct + 50) / 100).min(255) as u8
}

/// Base symbol for external venues: strip the dex prefix
/// ("xyz:NVDA" -> "NVDA"), uppercase, alphanumerics only.
pub fn of_base_symbol(coin: &str) -> String {
    let tail = coin.rsplit(':').next().unwrap_or(coin);
    tail.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_uppercase()
}

/// Binance Futures stream symbol: lowercase + "usdt".
pub fn bn_symbol(coin: &str) -> String {
    format!("{}usdt", of_base_symbol(coin).to_ascii_lowercase())
}

/// Binance USD-M routed stream paths (2026 routing
/// upgrade, 2.10.30 fix): aggTrade lives on /market,
/// depth20 on /public. The legacy combined /stream
/// path only delivers /public data since 2026-04-23 --
/// connected, depth flowing, trades silently never
/// arriving (chip live, trade count stuck at 0).
/// Mixed streams need two connections; ws.rs runs one
/// thread per route and aggregates the chip status.
/// Returns (market_path, public_path).
pub fn bn_stream_paths(coin: &str) -> (String, String) {
    let sym = bn_symbol(coin);
    (
        format!("/market/stream?streams={sym}@aggTrade"),
        format!("/public/stream?streams={sym}@depth20@100ms"),
    )
}

/// Parse an HTTPS_PROXY value for the WS CONNECT tunnel
/// (2.10.30: REST already honoured the proxy, WS did
/// not, so on proxied networks every source chip was
/// down while the wall loaded). Returns
/// (proxy_host_port, Option<user:pass>); credentials are
/// only ever sent to the proxy, never logged.
pub fn parse_proxy_url(url: &str) -> Option<(String, Option<String>)> {
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))?;
    let rest = rest.trim_end_matches('/');
    if rest.is_empty() {
        return None;
    }
    let (auth, host_port) = match rest.rsplit_once('@') {
        Some((a, h)) => (Some(a.to_string()), h),
        None => (None, rest),
    };
    if host_port.is_empty() || host_port.contains('/') {
        return None;
    }
    let host_port = if host_port.contains(':') {
        host_port.to_string()
    } else {
        format!("{host_port}:8080")
    };
    Some((host_port, auth))
}

/// Short down-reason category for a source chip face
/// the full note stays in the tooltip, the chip shows
/// the category so "down" is never unexplained.
pub fn of_down_reason(note: &str, zh: bool) -> String {
    let n = note.to_ascii_lowercase();
    let pick = |z: &str, e: &str| if zh { z.to_string() } else { e.to_string() };
    if n.contains("451") || n.contains("restricted") {
        pick("地區封鎖", "geo-block")
    } else if n.contains("no such market") {
        pick("無此市場", "no market")
    } else if n.contains("nonce") {
        pick("重同步", "resync")
    } else if n.contains("403") {
        pick("被拒403", "403")
    } else if n.contains("timed out") || n.contains("timeout") || n.contains("idle") {
        pick("逾時", "timeout")
    } else if n.contains("handshake") {
        pick("握手失敗", "handshake")
    } else if n.is_empty() {
        pick("斷線", "down")
    } else {
        pick("斷線重連", "retrying")
    }
}

/// OKX swap instrument id: "<SYM>-USDT-SWAP".
pub fn okx_inst_id(coin: &str) -> String {
    format!("{}-USDT-SWAP", of_base_symbol(coin))
}

/// OKX contract value (coin per contract) for the common
/// symbols. OKX trade/book `sz` counts contracts, so
/// notional = px * sz * ctVal. Unknown symbols use 1 --
/// an approximation, labelled as such in the plan/README,
/// never presented as exact.
pub fn okx_ct_val(coin: &str) -> f64 {
    match of_base_symbol(coin).as_str() {
        "BTC" => 0.01,
        "ETH" => 0.1,
        "SOL" => 1.0,
        _ => 1.0,
    }
}

/// Merge several venues' books into price buckets:
/// quantities (and order counts) add inside a bucket,
/// bucket price = bucket floor. Bids sorted descending,
/// asks ascending. Single-source DOM skips this so it
/// stays byte-identical to 2.10.27.
pub fn merge_books_bucket(
    books: &[(&[BookLevel], &[BookLevel])],
    bucket: f64,
) -> (Vec<BookLevel>, Vec<BookLevel>) {
    let mut bids: std::collections::BTreeMap<i64, (f64, u32)> = std::collections::BTreeMap::new();
    let mut asks: std::collections::BTreeMap<i64, (f64, u32)> = std::collections::BTreeMap::new();
    if bucket <= 0.0 {
        return (Vec::new(), Vec::new());
    }
    for (b, a) in books {
        for l in *b {
            if l.px > 0.0 && l.sz > 0.0 {
                let e = bids.entry(bucket_idx(l.px, bucket)).or_default();
                e.0 += l.sz;
                e.1 += l.n;
            }
        }
        for l in *a {
            if l.px > 0.0 && l.sz > 0.0 {
                let e = asks.entry(bucket_idx(l.px, bucket)).or_default();
                e.0 += l.sz;
                e.1 += l.n;
            }
        }
    }
    let to_levels = |m: std::collections::BTreeMap<i64, (f64, u32)>, desc: bool| {
        let mut v: Vec<BookLevel> = m
            .into_iter()
            .map(|(idx, (sz, n))| BookLevel { px: idx as f64 * bucket, sz, n })
            .collect();
        v.sort_by(|x, y| {
            if desc {
                y.px.partial_cmp(&x.px).unwrap_or(std::cmp::Ordering::Equal)
            } else {
                x.px.partial_cmp(&y.px).unwrap_or(std::cmp::Ordering::Equal)
            }
        });
        v
    };
    (to_levels(bids, true), to_levels(asks, false))
}

/// One parsed external-venue event.
#[derive(Clone, Debug, PartialEq)]
pub enum OfEvent {
    Book { bids: Vec<BookLevel>, asks: Vec<BookLevel>, ts: i64 },
    Trades(Vec<TradePrint>),
}

pub(crate) fn json_f64(v: &serde_json::Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))
}
pub(crate) fn json_i64(v: &serde_json::Value) -> Option<i64> {
    v.as_i64()
        .or_else(|| v.as_f64().map(|f| f as i64))
        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
}

/// Binance Futures combined-stream message:
/// aggTrade (m=true means the buyer was maker, so the
/// taker sold) and depth20 partial book. `now_ms` stamps
/// depth (the payload carries no event time we trust).
pub fn parse_bn_message(text: &str, now_ms: i64) -> Option<OfEvent> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let d = v.get("data").unwrap_or(&v);
    match d.get("e").and_then(|e| e.as_str()) {
        Some("aggTrade") => {
            let px = json_f64(d.get("p")?)?;
            let sz = json_f64(d.get("q")?)?;
            let ts = d.get("T").and_then(json_i64).unwrap_or(now_ms);
            let maker_buy = d.get("m").and_then(|m| m.as_bool()).unwrap_or(false);
            if px <= 0.0 || sz <= 0.0 {
                return None;
            }
            Some(OfEvent::Trades(vec![TradePrint {
                ts,
                px,
                sz,
                buy: !maker_buy,
                src: OfSource::Bn.index() as u8,
            }]))
        }
        _ => {
            // depth20: {"lastUpdateId":..,"bids":[[px,qty]..],"asks":[..]}
            let side = |k: &str| -> Vec<BookLevel> {
                d.get(k)
                    .and_then(|a| a.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|l| {
                                let pair = l.as_array()?;
                                Some(BookLevel {
                                    px: json_f64(pair.first()?)?,
                                    sz: json_f64(pair.get(1)?)?,
                                    n: 0,
                                })
                            })
                            .filter(|l| l.px > 0.0 && l.sz > 0.0)
                            .collect()
                    })
                    .unwrap_or_default()
            };
            let (bids, asks) = (side("bids"), side("asks"));
            if bids.is_empty() || asks.is_empty() {
                None
            } else {
                Some(OfEvent::Book { bids, asks, ts: now_ms })
            }
        }
    }
}

/// OKX public WS message: books5 (5 levels/side, rows
/// [px, szContracts, _, orderCount]) and trades
/// (side buy/sell, sz in contracts -> coin via ctVal).
pub fn parse_okx_message(text: &str, coin: &str) -> Option<OfEvent> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let channel = v.get("arg")?.get("channel")?.as_str()?;
    let data = v.get("data")?.as_array()?;
    let ct = okx_ct_val(coin);
    match channel {
        "books5" | "books" => {
            let d = data.first()?;
            let ts = d.get("ts").and_then(json_i64).unwrap_or(0);
            let side = |k: &str| -> Vec<BookLevel> {
                d.get(k)
                    .and_then(|a| a.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|l| {
                                let row = l.as_array()?;
                                Some(BookLevel {
                                    px: json_f64(row.first()?)?,
                                    sz: json_f64(row.get(1)?)? * ct,
                                    n: row
                                        .get(3)
                                        .and_then(json_i64)
                                        .unwrap_or(0)
                                        .max(0) as u32,
                                })
                            })
                            .filter(|l| l.px > 0.0 && l.sz > 0.0)
                            .collect()
                    })
                    .unwrap_or_default()
            };
            let (bids, asks) = (side("bids"), side("asks"));
            if bids.is_empty() || asks.is_empty() {
                None
            } else {
                Some(OfEvent::Book { bids, asks, ts })
            }
        }
        "trades" => {
            let trades: Vec<TradePrint> = data
                .iter()
                .filter_map(|t| {
                    let px = json_f64(t.get("px")?)?;
                    let sz = json_f64(t.get("sz")?)? * ct;
                    if px <= 0.0 || sz <= 0.0 {
                        return None;
                    }
                    Some(TradePrint {
                        ts: t.get("ts").and_then(json_i64).unwrap_or(0),
                        px,
                        sz,
                        buy: t.get("side").and_then(|s| s.as_str()) == Some("buy"),
                        src: OfSource::Okx.index() as u8,
                    })
                })
                .collect();
            if trades.is_empty() {
                None
            } else {
                Some(OfEvent::Trades(trades))
            }
        }
        _ => None,
    }
}

/// Lighter market lookup from GET /api/v1/orderBooks:
/// tolerant to wrapper shape (bare array, or an object
/// holding the array under order_books/data/markets) and
/// to field names (symbol/name, market_id/marketId/id).
/// Unknown shapes return None -- the UI then says the
/// market was not found instead of guessing an id.
pub fn lit_market_id(body: &str, coin: &str) -> Option<i64> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let want = of_base_symbol(coin);
    // {"BTC": 1, ...} map shape.
    if let Some(obj) = v.as_object() {
        for (k, val) in obj {
            if of_base_symbol(k) == want {
                if let Some(id) = json_i64(val) {
                    return Some(id);
                }
            }
        }
    }
    let arr: &Vec<serde_json::Value> = match v.as_array() {
        Some(a) => a,
        None => ["order_books", "orderBooks", "data", "markets", "result"]
            .iter()
            .find_map(|k| v.get(k).and_then(|x| x.as_array()))?,
    };
    for entry in arr {
        let sym = ["symbol", "name", "market", "ticker"]
            .iter()
            .find_map(|k| entry.get(k).and_then(|x| x.as_str()));
        if let Some(sym) = sym {
            if of_base_symbol(sym) == want {
                return ["market_id", "marketId", "id"]
                    .iter()
                    .find_map(|k| entry.get(k).and_then(json_i64));
            }
        }
    }
    None
}

/// Lighter book message, tolerant parse: snapshot on
/// subscribe, deltas after (size 0 removes a level).
/// Returns (is_snapshot, bids, asks, nonce, begin_nonce);
/// levels keep zero-size rows so delta removal works.
pub fn parse_lit_book(
    text: &str,
) -> Option<(bool, Vec<BookLevel>, Vec<BookLevel>, Option<i64>, Option<i64>)> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let channel = v.get("channel").and_then(|c| c.as_str()).unwrap_or("");
    let typ = v.get("type").and_then(|t| t.as_str()).unwrap_or("");
    if !channel.starts_with("order_book") && !typ.contains("order_book") {
        return None;
    }
    // Book object: top level, or nested order_book/data.
    let book = [Some(&v), v.get("order_book"), v.get("data")]
        .into_iter()
        .flatten()
        .find(|o| o.get("bids").is_some() && o.get("asks").is_some())?;
    let side = |k: &str| -> Vec<BookLevel> {
        book.get(k)
            .and_then(|a| a.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|l| {
                        if let Some(row) = l.as_array() {
                            Some(BookLevel {
                                px: json_f64(row.first()?)?,
                                sz: json_f64(row.get(1)?)?,
                                n: 0,
                            })
                        } else {
                            Some(BookLevel {
                                px: json_f64(l.get("price").or_else(|| l.get("px"))?)?,
                                sz: json_f64(l.get("size").or_else(|| l.get("sz"))?)?,
                                n: 0,
                            })
                        }
                    })
                    .filter(|l| l.px > 0.0 && l.sz >= 0.0)
                    .collect()
            })
            .unwrap_or_default()
    };
    let nonce = book
        .get("nonce")
        .and_then(json_i64)
        .or_else(|| v.get("nonce").and_then(json_i64));
    let begin = book
        .get("begin_nonce")
        .and_then(json_i64)
        .or_else(|| v.get("begin_nonce").and_then(json_i64));
    let snapshot = typ.contains("subscribed") || begin.is_none();
    Some((snapshot, side("bids"), side("asks"), nonce, begin))
}

/// Lighter trade message, tolerant parse. Taker side:
/// is_maker_ask=true means the maker was the ask, so the
/// taker bought. A plain side field wins when present.
/// Timestamps may be seconds or milliseconds.
pub fn parse_lit_trades(text: &str, now_ms: i64) -> Option<Vec<TradePrint>> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let channel = v.get("channel").and_then(|c| c.as_str()).unwrap_or("");
    let typ = v.get("type").and_then(|t| t.as_str()).unwrap_or("");
    if !channel.starts_with("trade") && !typ.contains("trade") {
        return None;
    }
    let arr = ["trades", "trade", "data"]
        .iter()
        .find_map(|k| v.get(k).and_then(|x| x.as_array()))?;
    let trades: Vec<TradePrint> = arr
        .iter()
        .filter_map(|t| {
            let px = json_f64(t.get("price").or_else(|| t.get("px"))?)?;
            let sz = json_f64(
                t.get("size")
                    .or_else(|| t.get("sz"))
                    .or_else(|| t.get("amount"))?,
            )?;
            if px <= 0.0 || sz <= 0.0 {
                return None;
            }
            let raw_ts = ["timestamp", "time", "ts", "created_at"]
                .iter()
                .find_map(|k| t.get(k).and_then(json_i64))
                .unwrap_or(now_ms);
            let ts = if raw_ts > 0 && raw_ts < 10_000_000_000 {
                raw_ts * 1000
            } else {
                raw_ts
            };
            let buy = if let Some(side) = t.get("side").and_then(|s| s.as_str()) {
                side.eq_ignore_ascii_case("buy") || side == "B"
            } else if let Some(maker_ask) = ["is_maker_ask", "maker_is_ask", "is_ask_maker"]
                .iter()
                .find_map(|k| t.get(k).and_then(|x| x.as_bool()))
            {
                maker_ask
            } else {
                return None; // no side info: skip, never guess
            };
            Some(TradePrint { ts, px, sz, buy, src: OfSource::Lit.index() as u8 })
        })
        .collect();
    if trades.is_empty() {
        None
    } else {
        Some(trades)
    }
}

/// Stateful Lighter book: snapshot replaces, deltas apply
/// (size 0 removes). A begin_nonce gap means we missed a
/// delta -- caller reconnects for a fresh snapshot rather
/// than showing a silently wrong book.
#[derive(Clone, Debug, Default)]
pub struct LitBook {
    pub bids: std::collections::BTreeMap<u64, (f64, f64)>,
    pub asks: std::collections::BTreeMap<u64, (f64, f64)>,
    pub nonce: Option<i64>,
}
impl LitBook {
    pub fn apply_snapshot(&mut self, bids: &[BookLevel], asks: &[BookLevel], nonce: Option<i64>) {
        self.bids.clear();
        self.asks.clear();
        for l in bids {
            if l.sz > 0.0 {
                self.bids.insert(l.px.to_bits(), (l.px, l.sz));
            }
        }
        for l in asks {
            if l.sz > 0.0 {
                self.asks.insert(l.px.to_bits(), (l.px, l.sz));
            }
        }
        self.nonce = nonce;
    }
    /// False = nonce gap, resync needed.
    pub fn apply_delta(
        &mut self,
        bids: &[BookLevel],
        asks: &[BookLevel],
        nonce: Option<i64>,
        begin_nonce: Option<i64>,
    ) -> bool {
        if let (Some(have), Some(begin)) = (self.nonce, begin_nonce) {
            if begin != have {
                return false;
            }
        }
        for l in bids {
            if l.sz > 0.0 {
                self.bids.insert(l.px.to_bits(), (l.px, l.sz));
            } else {
                self.bids.remove(&l.px.to_bits());
            }
        }
        for l in asks {
            if l.sz > 0.0 {
                self.asks.insert(l.px.to_bits(), (l.px, l.sz));
            } else {
                self.asks.remove(&l.px.to_bits());
            }
        }
        if nonce.is_some() {
            self.nonce = nonce;
        }
        true
    }
    /// Top `n` levels per side, best first.
    pub fn levels(&self, n: usize) -> (Vec<BookLevel>, Vec<BookLevel>) {
        let mut bids: Vec<BookLevel> = self
            .bids
            .values()
            .map(|(px, sz)| BookLevel { px: *px, sz: *sz, n: 0 })
            .collect();
        bids.sort_by(|a, b| b.px.partial_cmp(&a.px).unwrap_or(std::cmp::Ordering::Equal));
        bids.truncate(n);
        let mut asks: Vec<BookLevel> = self
            .asks
            .values()
            .map(|(px, sz)| BookLevel { px: *px, sz: *sz, n: 0 })
            .collect();
        asks.sort_by(|a, b| a.px.partial_cmp(&b.px).unwrap_or(std::cmp::Ordering::Equal));
        asks.truncate(n);
        (bids, asks)
    }
}

/// Data-page card modules (2.10.31 six cards; 2.10.32
/// hover strip). The trio (Footprint / Heatmap / DOM)
/// always owns the full Data-page height: the six cards
/// no longer sit in the layout or shrink the trio. They
/// live in a bottom strip split into six equal cells
/// (Yip: "卡片類 懸浮 把空間讓出來 給 三件套" +
/// "下面6個 分6格 鼠標懸浮show"); hovering a cell
/// floats that card above the strip as an overlay.
/// All six cards are always present -- there is no
/// on/off mask, no trio preset and no density any more
/// (2.10.31 controls removed, not kept as dead code).
/// The only customisation left is the cell order
/// (card-header chevrons swap neighbours, ends stop),
/// persisted as data_card_order. The old 2.10.31 DB
/// keys data_cards / data_card_density are simply not
/// read any more: stale values can neither hide a cell
/// nor break the strip. A bad order value falls back


#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    #[test]
    fn orderflow_bucket_and_delta_labels() {
        assert_eq!(nice_bucket(22.0), 25.0);
        assert_eq!(nice_bucket(8.0), 10.0);
        assert_eq!(nice_bucket(0.04), 0.05);
        assert_eq!(nice_bucket(0.0), 1.0);
        assert_eq!(bucket_idx(49_371.0, 25.0), 1974);
        assert_eq!(fmt_delta(1_240_000.0), "+1.2M");
        assert_eq!(fmt_delta(-478_000.0), "-478K");
        assert_eq!(fmt_delta(900.0), "+900");
        assert_eq!(log_intensity(0.0, 100.0), 0.0);
        assert!((log_intensity(100.0, 100.0) - 1.0).abs() < 1e-6);
        assert!(log_intensity(10.0, 100.0) > 0.3);
    }
    #[test]
    fn orderflow_footprint_aggregates_by_candle_and_bucket() {
        let trades = vec![
            TradePrint { ts: 60_500, px: 100.0, sz: 2.0, buy: true, src: 3 },
            TradePrint { ts: 61_000, px: 101.0, sz: 1.0, buy: false, src: 0 },
            TradePrint { ts: 119_000, px: 110.0, sz: 1.0, buy: true, src: 3 },
            TradePrint { ts: 10_000, px: 100.0, sz: 9.0, buy: true, src: 3 },
        ];
        let fp = aggregate_footprint(&trades, 60_000, 25.0, 60_000, 180_000);
        assert_eq!(fp.len(), 1);
        let cell = fp[&(60_000, 4)];
        assert!((cell.0 - 310.0).abs() < 1e-9);
        assert!((cell.1 - 101.0).abs() < 1e-9);
        let bids = [BookLevel { px: 100.0, sz: 3.0, n: 2 }];
        let asks = [BookLevel { px: 101.0, sz: 1.0, n: 1 }];
        assert!(book_imbalance(&bids, &asks) > 0.7);
        assert_eq!(book_imbalance(&[], &[]), 0.5);
    }
    #[test]
    fn of_source_toggle_at_least_one_and_combo_label() {
        // Default HYPE only; turning HYPE off alone refused.
        let mask = [false, false, false, true];
        assert_eq!(toggle_of_source(mask, 3), None);
        let mask = toggle_of_source(mask, 0).unwrap();
        assert_eq!(mask, [true, false, false, true]);
        assert_eq!(of_source_combo_label(mask), "Σ BN+HYPE");
        assert_eq!(of_source_combo_label([false, false, false, true]), "HYPE");
        assert_eq!(of_source_combo_label([true, true, true, true]), "Σ BN+OKX+LIT+HYPE");
        let mask = toggle_of_source(mask, 3).unwrap();
        assert_eq!(toggle_of_source(mask, 0), None);
        assert_eq!(toggle_of_source(mask, 9), None);
    }
    #[test]
    fn of_alpha_scales_and_clamps() {
        assert_eq!(clamp_of_alpha_pct(5), 20);
        assert_eq!(clamp_of_alpha_pct(85), 85);
        assert_eq!(clamp_of_alpha_pct(500), 100);
        assert_eq!(of_alpha(200, 100), 200);
        assert_eq!(of_alpha(200, 50), 100);
        assert_eq!(of_alpha(200, 20), 40);
        assert!(of_alpha(226, 85) > of_alpha(226, 50));
        assert_eq!(of_alpha(255, 100), 255);
    }
    #[test]
    fn fp_grid_cells_never_overlap_and_align() {
        // 2.10.29: every cell rect derives from
        // (column, absolute bucket) with fixed gaps.
        let g = FpGrid {
            left: 100.0, top: 50.0, col_w: 68.0, row_h: 22.0,
            top_idx: 1999, bot_idx: 1982, bucket: 25.0,
        };
        assert_eq!(g.rows(), 18);
        let mut rects = Vec::new();
        for col in 0..11usize {
            for idx in g.bot_idx..=g.top_idx {
                rects.push(g.cell_rect(col, idx).unwrap());
            }
        }
        for a in 0..rects.len() {
            for b in a + 1..rects.len() {
                let (x1, y1, w1, h1) = rects[a];
                let (x2, y2, w2, h2) = rects[b];
                let overlap = x1 < x2 + w2 && x2 < x1 + w1 && y1 < y2 + h2 && y2 < y1 + h1;
                assert!(!overlap, "cells {a} {b} overlap");
            }
        }
        // Adjacent columns keep a 2px gap, rows a 1px gap.
        let c0 = g.cell_rect(0, 1990).unwrap();
        let c1 = g.cell_rect(1, 1990).unwrap();
        assert!((c1.0 - (c0.0 + c0.2) - 2.0).abs() < 1e-4);
        let r0 = g.cell_rect(0, 1990).unwrap();
        let r1 = g.cell_rect(0, 1989).unwrap();
        assert!((r1.1 - (r0.1 + r0.3) - 1.0).abs() < 1e-4);
        // Column centre = cell centre (stats/wick align).
        for col in 0..11usize {
            let r = g.cell_rect(col, 1990).unwrap();
            assert!((g.col_center(col) - (r.0 + r.2 / 2.0)).abs() < 1e-4);
        }
        // Outside the grid: no rect, no bucket, no column.
        assert!(g.cell_rect(0, 2000).is_none());
        assert!(g.cell_rect(0, 1981).is_none());
        assert_eq!(g.col_at_x(99.0, 11), None);
        assert_eq!(g.col_at_x(100.0, 11), Some(0));
        assert_eq!(g.col_at_x(100.0 + 68.0 * 10.5, 11), Some(10));
        assert_eq!(g.col_at_x(100.0 + 68.0 * 11.0, 11), None);
    }
    #[test]
    fn fp_grid_bucket_identity_is_absolute() {
        // Bucket idx <-> price range is absolute: the
        // same idx means the same prices whatever the
        // visible range is, and pointer y round-trips.
        let g = FpGrid {
            left: 0.0, top: 0.0, col_w: 60.0, row_h: 20.0,
            top_idx: 1999, bot_idx: 1982, bucket: 25.0,
        };
        assert_eq!(g.bucket_range(1974), (49_350.0, 49_375.0));
        assert_eq!(bucket_idx(49_371.0, 25.0), 1974);
        assert_eq!(bucket_idx(49_375.0, 25.0), 1975);
        for idx in g.bot_idx..=g.top_idx {
            let r = g.cell_rect(3, idx).unwrap();
            assert_eq!(g.bucket_at_y(r.1 + r.3 / 2.0), Some(idx));
            let (lo, hi) = g.bucket_range(idx);
            // Wick y for a price stays inside its row.
            let y = g.y_of_price((lo + hi) / 2.0);
            assert!(y >= r.1 - 0.5 && y <= r.1 + r.3 + 0.5);
        }
        // Range change does not move a bucket's identity:
        // a taller grid with a higher top keeps idx->price.
        let g2 = FpGrid { top_idx: 2010, ..g };
        assert_eq!(g2.bucket_range(1990), g.bucket_range(1990));
        assert_eq!(g.bucket_at_y(-1.0), None);
        assert_eq!(g.bucket_at_y(20.0 * 18.0 + 1.0), None);
    }
    #[test]
    fn big_block_threshold_adaptive_and_uncalibrated() {
        // Too few cells: nothing is ever marked.
        assert_eq!(big_block_threshold(&[1e6, 2e6]), f64::INFINITY);
        assert!(!is_big_block(1e9, big_block_threshold(&[])));
        // Median 100K -> threshold 800K (8x).
        let totals = [50_000.0, 80_000.0, 100_000.0, 100_000.0, 120_000.0,
                      90_000.0, 110_000.0, 100_000.0, 11_000_000.0];
        let th = big_block_threshold(&totals);
        assert!((th - 800_000.0).abs() < 1.0, "th={th}");
        assert!(is_big_block(11_000_000.0, th));
        assert!(!is_big_block(500_000.0, th));
        assert_eq!(fmt_notional(11_000_000.0), "11.0M");
        assert_eq!(fmt_notional(478_000.0), "478K");
        assert_eq!(fmt_notional(123_000_000.0), "123M");
    }
    #[test]
    fn heat_and_fp_alpha_capped() {
        // Heatmap can never fuse into a solid wall:
        // even max intensity at 100% opacity caps at 128.
        assert!(heat_alpha(1.0, 100) <= 128);
        assert!(heat_alpha(0.5, 100) < heat_alpha(1.0, 100));
        assert!(heat_alpha(1.0, 20) < heat_alpha(1.0, 100));
        assert!(fp_cell_alpha(1.0, 100) <= 235);
        // Sqrt intensity does not saturate like log:
        // a 38%-of-max bucket stays mid-faint.
        assert!(heat_intensity(50_000.0, 130_000.0) < 0.65);
        assert_eq!(heat_intensity(0.0, 130_000.0), 0.0);
        assert!((heat_intensity(130_000.0, 130_000.0) - 1.0).abs() < 1e-6);
        assert!(fp_cell_alpha(0.0, 85) < fp_cell_alpha(1.0, 85));
    }
    #[test]
    fn of_symbol_mapping_bn_okx() {
        assert_eq!(bn_symbol("BTC"), "btcusdt");
        assert_eq!(bn_symbol("xyz:NVDA"), "nvdausdt");
        assert_eq!(okx_inst_id("ETH"), "ETH-USDT-SWAP");
        assert_eq!(okx_inst_id("xyz:TSLA"), "TSLA-USDT-SWAP");
        assert_eq!(okx_ct_val("BTC"), 0.01);
        assert_eq!(okx_ct_val("ETH"), 0.1);
        assert_eq!(okx_ct_val("SOL"), 1.0);
        assert_eq!(okx_ct_val("DOGE"), 1.0);
        // 2.10.30 BN routed paths: trades /market, depth /public.
        let (market, public) = bn_stream_paths("BTC");
        assert_eq!(market, "/market/stream?streams=btcusdt@aggTrade");
        assert_eq!(public, "/public/stream?streams=btcusdt@depth20@100ms");
        // Down-reason categories for the chip face.
        assert_eq!(of_down_reason("handshake HTTP/1.1 451", true), "地區封鎖");
        assert_eq!(of_down_reason("no such market on Lighter", false), "no market");
        assert_eq!(of_down_reason("ws idle 45s, reconnect", true), "逾時");
        assert_eq!(of_down_reason("", false), "down");
        // Proxy URL parse for the WS CONNECT tunnel.
        assert_eq!(
            parse_proxy_url("http://127.0.0.1:3128"),
            Some(("127.0.0.1:3128".into(), None))
        );
        assert_eq!(
            parse_proxy_url("http://user:pass@proxy.example:8080/"),
            Some(("proxy.example:8080".into(), Some("user:pass".into())))
        );
        assert_eq!(
            parse_proxy_url("http://proxy.example"),
            Some(("proxy.example:8080".into(), None))
        );
        assert_eq!(parse_proxy_url("socks5://127.0.0.1:1080"), None);
        assert_eq!(parse_proxy_url(""), None);
    }
    #[test]
    fn of_mixed_footprint_and_book_merge() {
        // Sigma: BN sell + HYPE buy in same candle/bucket sum.
        let trades = vec![
            TradePrint { ts: 60_500, px: 100.0, sz: 2.0, buy: true, src: 3 },
            TradePrint { ts: 61_000, px: 101.0, sz: 1.0, buy: false, src: 0 },
            TradePrint { ts: 62_000, px: 100.0, sz: 1.0, buy: true, src: 1 },
        ];
        let fp = aggregate_footprint(&trades, 60_000, 25.0, 60_000, 120_000);
        let cell = fp[&(60_000, 4)];
        assert!((cell.0 - 300.0).abs() < 1e-9);
        assert!((cell.1 - 101.0).abs() < 1e-9);
        // DOM bucket merge: quantities + counts add.
        let b1 = [BookLevel { px: 100.0, sz: 1.0, n: 2 }];
        let a1 = [BookLevel { px: 126.0, sz: 1.0, n: 1 }];
        let b2 = [BookLevel { px: 110.0, sz: 3.0, n: 4 }, BookLevel { px: 80.0, sz: 1.0, n: 1 }];
        let a2 = [BookLevel { px: 130.0, sz: 2.0, n: 3 }];
        let (bids, asks) = merge_books_bucket(&[(&b1, &a1), (&b2, &a2)], 25.0);
        assert_eq!(bids.len(), 2);
        assert_eq!(bids[0].px, 100.0);
        assert!((bids[0].sz - 4.0).abs() < 1e-9);
        assert_eq!(bids[0].n, 6);
        assert_eq!(asks.len(), 1);
        assert!((asks[0].sz - 3.0).abs() < 1e-9);
    }
    #[test]
    fn of_bn_okx_parsers() {
        let bn = parse_bn_message(
            r#"{"stream":"btcusdt@aggTrade","data":{"e":"aggTrade","p":"100.5","q":"2","T":123,"m":true}}"#,
            999,
        );
        match bn {
            Some(OfEvent::Trades(t)) => {
                assert_eq!(t.len(), 1);
                assert!(!t[0].buy); // m=true: taker sold
                assert_eq!(t[0].src, 0);
            }
            other => panic!("bn aggTrade: {other:?}"),
        }
        let bn_book = parse_bn_message(
            r#"{"stream":"btcusdt@depth20@100ms","data":{"lastUpdateId":1,"bids":[["100","1.5"]],"asks":[["101","2"]]}}"#,
            999,
        );
        match bn_book {
            Some(OfEvent::Book { bids, asks, ts }) => {
                assert_eq!(ts, 999);
                assert_eq!(bids[0].sz, 1.5);
                assert_eq!(asks[0].px, 101.0);
            }
            other => panic!("bn depth: {other:?}"),
        }
        let okx = parse_okx_message(
            r#"{"arg":{"channel":"trades","instId":"BTC-USDT-SWAP"},"data":[{"px":"100","sz":"10","side":"buy","ts":"555"}]}"#,
            "BTC",
        );
        match okx {
            Some(OfEvent::Trades(t)) => {
                assert!(t[0].buy);
                assert!((t[0].sz - 0.1).abs() < 1e-9); // 10 contracts x 0.01
            }
            other => panic!("okx trades: {other:?}"),
        }
        let okx_book = parse_okx_message(
            r#"{"arg":{"channel":"books5","instId":"ETH-USDT-SWAP"},"data":[{"bids":[["100","10","0","3"]],"asks":[["101","20","0","4"]],"ts":"777"}]}"#,
            "ETH",
        );
        match okx_book {
            Some(OfEvent::Book { bids, asks, ts }) => {
                assert_eq!(ts, 777);
                assert!((bids[0].sz - 1.0).abs() < 1e-9); // 10 x 0.1
                assert_eq!(asks[0].n, 4);
            }
            other => panic!("okx book: {other:?}"),
        }
        assert_eq!(parse_okx_message(r#"{"event":"subscribe"}"#, "BTC"), None);
    }
    #[test]
    fn of_lit_market_and_book_delta() {
        assert_eq!(
            lit_market_id(r#"[{"symbol":"ETH","market_id":0},{"symbol":"BTC","market_id":1}]"#, "BTC"),
            Some(1)
        );
        assert_eq!(
            lit_market_id(r#"{"order_books":[{"symbol":"ETH","market_id":0}]}"#, "xyz:ETH"),
            Some(0)
        );
        assert_eq!(lit_market_id(r#"[{"symbol":"ETH","market_id":0}]"#, "DOGE"), None);
        assert_eq!(lit_market_id("not json", "BTC"), None);
        let (snap, bids, asks, nonce, _) = parse_lit_book(
            r#"{"type":"subscribed/order_book","channel":"order_book:1","order_book":{"bids":[{"price":"100","size":"1"}],"asks":[{"price":"101","size":"2"}],"nonce":10}}"#,
        )
        .unwrap();
        assert!(snap);
        let mut book = LitBook::default();
        book.apply_snapshot(&bids, &asks, nonce);
        let (snap2, db, da, n2, begin) = parse_lit_book(
            r#"{"type":"update/order_book","channel":"order_book:1","order_book":{"bids":[{"price":"100","size":"0"},{"price":"99","size":"3"}],"asks":[],"nonce":11,"begin_nonce":10}}"#,
        )
        .unwrap();
        assert!(!snap2);
        assert!(book.apply_delta(&db, &da, n2, begin));
        let (b, a) = book.levels(20);
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].px, 99.0);
        assert_eq!(a[0].px, 101.0);
        // Gap: begin_nonce != held nonce -> resync signal.
        assert!(!book.apply_delta(&[], &[], Some(13), Some(12)));
        let trades = parse_lit_trades(
            r#"{"type":"update/trade","channel":"trade:1","trades":[{"price":"100","size":"0.5","is_maker_ask":true,"timestamp":1700000000}]}"#,
            0,
        )
        .unwrap();
        assert!(trades[0].buy);
        assert_eq!(trades[0].ts, 1_700_000_000_000);
        // No side info: skipped, never guessed.
        assert_eq!(
            parse_lit_trades(
                r#"{"channel":"trade:1","trades":[{"price":"100","size":"1","timestamp":1}]}"#,
                0
            ),
            None
        );
    }

    #[test]
    fn bn_force_order_parse_and_summary() {
        // Combined-stream wrapper, SELL = long liquidated,
        // average price wins over order price.
        let p = parse_bn_force_order(
            r#"{"stream":"btcusdt@forceOrder","data":{"e":"forceOrder","E":1700000000000,"o":{"s":"BTCUSDT","S":"SELL","o":"LIMIT","f":"IOC","q":"0.500","p":"97000","ap":"96950.5","X":"FILLED","l":"0.500","z":"0.500","T":1700000000123}}}"#,
        )
        .unwrap();
        assert!(p.long_liquidated);
        assert_eq!(p.px, 96950.5);
        assert_eq!(p.sz, 0.5);
        assert_eq!(p.ts, 1700000000123);
        // BUY = short liquidated; ap absent falls back to p.
        let p2 = parse_bn_force_order(
            r#"{"e":"forceOrder","o":{"S":"BUY","q":"2","p":"100","T":5}}"#,
        )
        .unwrap();
        assert!(!p2.long_liquidated);
        assert_eq!(p2.notional(), 200.0);
        // Ordinary trades / junk never parse as liquidations.
        assert!(parse_bn_force_order(r#"{"e":"aggTrade","p":"1","q":"1"}"#).is_none());
        assert!(parse_bn_force_order("not json").is_none());
        assert_eq!(bn_force_order_path("BTC"), "/market/stream?streams=btcusdt@forceOrder");
        assert_eq!(bn_force_order_path("xyz:NVDA"), "/market/stream?streams=nvdausdt@forceOrder");
        let prints = vec![
            LiqPrint { ts: 1_000, px: 100.0, sz: 2.0, long_liquidated: true },
            LiqPrint { ts: 2_000, px: 100.0, sz: 1.0, long_liquidated: false },
            LiqPrint { ts: 10, px: 100.0, sz: 9.0, long_liquidated: true },
        ];
        // 1.5s window at t=2000 keeps the first two only.
        assert_eq!(liq_summary(&prints, 2_000, 1_500), (200.0, 100.0, 2));
    }
    #[test]
    fn click_intent_single_selects_double_opens() {
        assert_eq!(click_intent(false, false), 0);
        assert_eq!(click_intent(true, false), 1);
        // Second click of a double reports both; open wins.
        assert_eq!(click_intent(true, true), 2);
        assert_eq!(click_intent(false, true), 2);
    }

}
