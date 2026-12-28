//! Smart-money address tracking (2.10.42).
//!
//! The user pastes public Hyperliquid addresses to watch; the
//! app polls the public, keyless info endpoints (`userFills`,
//! `clearinghouseState`) and notifies on new fills. Addresses
//! are user-supplied and identity is NOT verified -- anyone can
//! watch any address, and a label is just the user's own note.
//! No private key is ever asked for, accepted or stored; this
//! module only parses public read-only responses. Data is
//! polled (see `smart_poll_gap_secs`), so notifications lag the
//! chain by up to one poll cycle. Not investment advice.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Notional (USD) at/above which a fill is flagged large.
pub const SMART_LARGE_NOTIONAL: f64 = 50_000.0;
/// Target per-address refresh period when few addresses are
/// tracked; the gap between requests grows with the list so
/// total request rate stays bounded (weight budget / 429).
pub const SMART_POLL_PERIOD_SECS: u64 = 20;
/// Minimum seconds between two smart-money requests.
pub const SMART_POLL_MIN_GAP_SECS: u64 = 3;
/// Hard cap on tracked addresses (poll budget honesty).
pub const SMART_MAX_ADDRESSES: usize = 20;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmartAddress {
    /// Lowercase `0x` + 40 hex.
    pub address: String,
    /// User's own label; may be empty. Not an identity claim.
    #[serde(default)]
    pub label: String,
}

impl SmartAddress {
    pub fn display_name(&self) -> String {
        if self.label.trim().is_empty() {
            short_address(&self.address)
        } else {
            self.label.trim().to_string()
        }
    }
}

/// Validate + normalise an EVM-style address. Returns the
/// lowercase form, or None for anything that is not exactly
/// `0x` followed by 40 hex digits.
pub fn validate_address(raw: &str) -> Option<String> {
    let s = raw.trim();
    let hex = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X"))?;
    if hex.len() == 40 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(format!("0x{}", hex.to_ascii_lowercase()))
    } else {
        None
    }
}

pub fn short_address(address: &str) -> String {
    if address.len() > 13 {
        format!("{}…{}", &address[..6], &address[address.len() - 4..])
    } else {
        address.to_string()
    }
}

/// Seconds to wait between polling successive addresses.
/// One address: every 20s. Many: requests are staggered at
/// least 3s apart, so each address refreshes every
/// `gap * n` seconds (20 addresses -> ~60s each).
pub fn smart_poll_gap_secs(n_addresses: usize) -> u64 {
    if n_addresses == 0 {
        return SMART_POLL_PERIOD_SECS;
    }
    let gap = SMART_POLL_PERIOD_SECS.div_ceil(n_addresses as u64);
    gap.max(SMART_POLL_MIN_GAP_SECS)
}

/// Smart-money recommendations (2.10.43, Yip: "聰明錢
/// 智能推薦"): addresses screened from the official
/// Hyperliquid leaderboard snapshot of 2026-12-28
/// (48,868 accounts -> 84 by account size / month PnL+ROI
/// caps / week>0 / all-time history / turnover / bp edge,
/// then deep-checked fills: win rate, profit factor,
/// episode win rate, median hold, maker share, drawdown).
/// Core (perp) and xyz (HIP-3) are separate groups and
/// must not be mixed: xyz liquidity/hours/oracle differ,
/// and the three xyz names are one crowded Korean-stock
/// short, not three independent signals. This is a dated
/// snapshot, not a live ranking: past performance does
/// not guarantee future results, survivorship bias is
/// inherent, identity is unverified, and the intended use
/// is watch/notify + paper-follow first -- never
/// auto-copy, never chase an existing position. Nothing
/// is auto-added; the user taps Track per address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmartRecGroup {
    Core,
    Xyz,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SmartRecommendation {
    pub address: &'static str,
    pub group: SmartRecGroup,
    pub label_zh: &'static str,
    pub label_en: &'static str,
    /// 30d closing-fill win rate, percent.
    pub win_rate_pct: f64,
    pub profit_factor: f64,
    pub month_roi_pct: f64,
    /// Month peak-to-trough drawdown, % of account value.
    pub drawdown_pct: f64,
    pub median_hold_h: f64,
    pub maker_pct: f64,
    pub note_zh: &'static str,
    pub note_en: &'static str,
}

pub const SMART_RECOMMENDATION_SNAPSHOT: &str = "2026-12-28";

pub const SMART_RECOMMENDATIONS: &[SmartRecommendation] = &[
    SmartRecommendation {
        address: "0x838d8e13ec1010e7851b3dc333699db885f2520c",
        group: SmartRecGroup::Core,
        label_zh: "推薦1·最可複製",
        label_en: "Rec 1 most replicable",
        win_rate_pct: 66.5, profit_factor: 1.52, month_roi_pct: 22.3,
        drawdown_pct: 20.0, median_hold_h: 1.1, maker_pct: 0.0,
        note_zh: "純taker、133輪、core為主；PF唔高",
        note_en: "Pure taker, 133 episodes, core; modest PF",
    },
    SmartRecommendation {
        address: "0x9c3c0be3f3c5f56458f51fa7fbb4bacf2084e56f",
        group: SmartRecGroup::Core,
        label_zh: "推薦2·勝率PF平衡",
        label_en: "Rec 2 balanced",
        win_rate_pct: 68.4, profit_factor: 4.23, month_roi_pct: 72.1,
        drawdown_pct: 13.0, median_hold_h: 0.6, maker_pct: 14.0,
        note_zh: "分散BTC/HYPE/SOL/ETH；持倉短、ROI偏高唔好預期延續",
        note_en: "Diversified; short holds, ROI unlikely to persist",
    },
    SmartRecommendation {
        address: "0x86d2161a18a6eb5be550d5253496e5a161cdf731",
        group: SmartRecGroup::Core,
        label_zh: "推薦3·回撤最細",
        label_en: "Rec 3 lowest drawdown",
        win_rate_pct: 69.0, profit_factor: 6.78, month_roi_pct: 23.7,
        drawdown_pct: 4.0, median_hold_h: 1.5, maker_pct: 34.0,
        note_zh: "BTC+ZEC集中，留意ZEC流動性",
        note_en: "Concentrated BTC+ZEC; watch ZEC liquidity",
    },
    SmartRecommendation {
        address: "0x9eb42f017e793512e4734f8785de605c4cb3a24e",
        group: SmartRecGroup::Core,
        label_zh: "推薦4·勝率高樣本細",
        label_en: "Rec 4 high win, thin sample",
        win_rate_pct: 80.4, profit_factor: 3.06, month_roi_pct: 52.3,
        drawdown_pct: 22.0, median_hold_h: 0.9, maker_pct: 22.0,
        note_zh: "30日只活躍9日；有倉唔好追入",
        note_en: "Active only 9 of 30 days; do not chase open positions",
    },
    SmartRecommendation {
        address: "0xaeb0791ac2f5fa62891babf69d1445ef094fc176",
        group: SmartRecGroup::Core,
        label_zh: "推薦5·波段型",
        label_en: "Rec 5 swing",
        win_rate_pct: 67.6, profit_factor: 1.41, month_roi_pct: 40.2,
        drawdown_pct: 23.0, median_hold_h: 11.4, maker_pct: 7.0,
        note_zh: "持倉長跟得切；episode少、波動大",
        note_en: "Long holds, delay-friendly; few episodes, volatile",
    },
    SmartRecommendation {
        address: "0x6da3738e1fc7325765facb5eae488e2e16b10512",
        group: SmartRecGroup::Core,
        label_zh: "推薦6·maker高",
        label_en: "Rec 6 maker-heavy",
        win_rate_pct: 77.0, profit_factor: 2.99, month_roi_pct: 43.3,
        drawdown_pct: 28.0, median_hold_h: 14.0, maker_pct: 77.0,
        note_zh: "maker77%食spread，跟單預期打折",
        note_en: "77% maker; copy fills will be worse",
    },
    SmartRecommendation {
        address: "0xad227f63d34e7251c1d0ab65e64eeea07aee4e44",
        group: SmartRecGroup::Core,
        label_zh: "推薦7·高勝率存疑",
        label_en: "Rec 7 verify first",
        win_rate_pct: 88.9, profit_factor: 11.88, month_roi_pct: 48.9,
        drawdown_pct: 16.0, median_hold_h: 22.3, maker_pct: 14.0,
        note_zh: "勝率好到唔真實，可能唔斬輸家；只觀察",
        note_en: "Suspiciously high win rate; observe only",
    },
    SmartRecommendation {
        address: "0xa55a9a19f5f5e18cbb6b5892d1659956663a1f35",
        group: SmartRecGroup::Core,
        label_zh: "推薦8·樣本最薄",
        label_en: "Rec 8 thinnest sample",
        win_rate_pct: 91.7, profit_factor: 4.38, month_roi_pct: 20.2,
        drawdown_pct: 12.0, median_hold_h: 26.9, maker_pct: 37.0,
        note_zh: "只12次平倉7輪，勝率統計意義弱",
        note_en: "Only 12 closes / 7 episodes; weak statistics",
    },
    SmartRecommendation {
        address: "0x62f87be0f6c6145e809b852b1f7d3ab84975e7ac",
        group: SmartRecGroup::Xyz,
        label_zh: "xyz推薦1·韓股",
        label_en: "xyz Rec 1 Korean stocks",
        win_rate_pct: 73.8, profit_factor: 2.86, month_roi_pct: 26.8,
        drawdown_pct: 19.0, median_hold_h: 10.4, maker_pct: 22.0,
        note_zh: "xyz:SKHX為主；同下面兩個係同一注擁擠交易",
        note_en: "xyz:SKHX-led; same crowded trade as below",
    },
    SmartRecommendation {
        address: "0x2eaca7c0b93064c8f5c9c67cd2415cf68724bcef",
        group: SmartRecGroup::Xyz,
        label_zh: "xyz推薦2·韓股",
        label_en: "xyz Rec 2 Korean stocks",
        win_rate_pct: 56.3, profit_factor: 1.45, month_roi_pct: 21.3,
        drawdown_pct: 19.0, median_hold_h: 2.0, maker_pct: 0.0,
        note_zh: "純taker；韓股假期/跳空風險",
        note_en: "Pure taker; Korean holiday/gap risk",
    },
    SmartRecommendation {
        address: "0x8230cf5bc3de7f18889fabdb8e649b3c45ff3650",
        group: SmartRecGroup::Xyz,
        label_zh: "xyz推薦3·韓股",
        label_en: "xyz Rec 3 Korean stocks",
        win_rate_pct: 54.9, profit_factor: 1.57, month_roi_pct: 30.1,
        drawdown_pct: 17.0, median_hold_h: 7.4, maker_pct: 6.0,
        note_zh: "xyz:SKHX 89%集中",
        note_en: "89% concentrated in xyz:SKHX",
    },
];

#[derive(Clone, Debug, PartialEq)]
pub struct SmartFill {
    pub coin: String,
    pub px: f64,
    pub sz: f64,
    /// "B" buy / "A" sell (HL convention).
    pub side: String,
    pub time_ms: i64,
    pub start_position: f64,
    /// HL direction string, e.g. "Open Long", "Close Short".
    pub dir: String,
    pub closed_pnl: f64,
    pub hash: String,
    pub oid: i64,
    pub tid: i64,
    pub crossed: bool,
    pub fee: f64,
}

impl SmartFill {
    pub fn notional(&self) -> f64 {
        self.px * self.sz
    }
    pub fn is_large(&self) -> bool {
        self.notional() >= SMART_LARGE_NOTIONAL
    }
    pub fn is_open(&self) -> bool {
        self.dir.starts_with("Open")
    }
    pub fn is_close(&self) -> bool {
        self.dir.starts_with("Close")
    }
    /// Stable dedup key across polls.
    pub fn key(&self) -> String {
        format!("{}:{}:{}:{}:{}", self.hash, self.tid, self.oid, self.time_ms, self.coin)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SmartPosition {
    pub coin: String,
    /// Signed size: positive long, negative short.
    pub szi: f64,
    pub entry_px: f64,
    pub position_value: f64,
    pub unrealized_pnl: f64,
    pub liquidation_px: Option<f64>,
    pub leverage: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SmartAccount {
    pub account_value: f64,
    pub withdrawable: f64,
    pub positions: Vec<SmartPosition>,
}

fn jf(v: &serde_json::Value) -> f64 {
    v.as_str()
        .and_then(|s| s.parse::<f64>().ok())
        .or_else(|| v.as_f64())
        .unwrap_or(0.0)
}

fn ji(v: &serde_json::Value) -> i64 {
    v.as_i64()
        .or_else(|| v.as_str().and_then(|s| s.parse::<i64>().ok()))
        .unwrap_or(0)
}

/// Parse a `userFills` response (array of fill objects).
/// Malformed rows are dropped, never invented.
pub fn parse_user_fills(v: &serde_json::Value) -> Vec<SmartFill> {
    let Some(rows) = v.as_array() else { return Vec::new() };
    rows.iter()
        .filter_map(|r| {
            let coin = r.get("coin")?.as_str()?.to_string();
            if coin.is_empty() {
                return None;
            }
            Some(SmartFill {
                coin,
                px: jf(&r["px"]),
                sz: jf(&r["sz"]),
                side: r.get("side").and_then(|s| s.as_str()).unwrap_or("").to_string(),
                time_ms: ji(&r["time"]),
                start_position: jf(&r["startPosition"]),
                dir: r.get("dir").and_then(|s| s.as_str()).unwrap_or("").to_string(),
                closed_pnl: jf(&r["closedPnl"]),
                hash: r.get("hash").and_then(|s| s.as_str()).unwrap_or("").to_string(),
                oid: ji(&r["oid"]),
                tid: ji(&r["tid"]),
                crossed: r.get("crossed").and_then(|c| c.as_bool()).unwrap_or(false),
                fee: jf(&r["fee"]),
            })
        })
        .collect()
}

/// Parse a `clearinghouseState` response.
pub fn parse_clearinghouse_state(v: &serde_json::Value) -> SmartAccount {
    let mut out = SmartAccount {
        account_value: jf(&v["marginSummary"]["accountValue"]),
        withdrawable: jf(&v["withdrawable"]),
        positions: Vec::new(),
    };
    if let Some(rows) = v.get("assetPositions").and_then(|a| a.as_array()) {
        for row in rows {
            let p = &row["position"];
            let Some(coin) = p.get("coin").and_then(|c| c.as_str()) else { continue };
            let szi = jf(&p["szi"]);
            if szi == 0.0 {
                continue;
            }
            out.positions.push(SmartPosition {
                coin: coin.to_string(),
                szi,
                entry_px: jf(&p["entryPx"]),
                position_value: jf(&p["positionValue"]),
                unrealized_pnl: jf(&p["unrealizedPnl"]),
                liquidation_px: {
                    let x = jf(&p["liquidationPx"]);
                    if x > 0.0 { Some(x) } else { None }
                },
                leverage: jf(&p["leverage"]["value"]),
            });
        }
    }
    out.positions.sort_by(|a, b| {
        b.position_value
            .abs()
            .partial_cmp(&a.position_value.abs())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

/// Fills in `fills` whose key is not in `seen`, oldest first
/// (notification order). Does not mutate `seen`.
pub fn new_fills(seen: &HashSet<String>, fills: &[SmartFill]) -> Vec<SmartFill> {
    let mut out: Vec<SmartFill> = fills
        .iter()
        .filter(|f| !seen.contains(&f.key()))
        .cloned()
        .collect();
    out.sort_by_key(|f| f.time_ms);
    out
}

/// One-line notification text for a fill. Honest wording: it
/// names the watched address label and the action; it never
/// claims who the address belongs to.
pub fn fill_notification(zh: bool, who: &str, fill: &SmartFill) -> String {
    let large = if fill.is_large() {
        if zh { "【大額】" } else { "[large] " }
    } else {
        ""
    };
    let dir = if fill.dir.is_empty() {
        if fill.side == "B" { "Buy" } else { "Sell" }
    } else {
        &fill.dir
    };
    if zh {
        format!(
            "{large}聰明錢 {who}：{dir} {} {} @ {}（約 ${:.0}）",
            fill.coin,
            trim_num(fill.sz),
            trim_num(fill.px),
            fill.notional()
        )
    } else {
        format!(
            "{large}Smart money {who}: {dir} {} {} @ {} (~${:.0})",
            fill.coin,
            trim_num(fill.sz),
            trim_num(fill.px),
            fill.notional()
        )
    }
}

fn trim_num(v: f64) -> String {
    if v == v.trunc() && v.abs() < 1e15 {
        format!("{v:.0}")
    } else if v.abs() >= 100.0 {
        format!("{v:.2}")
    } else if v.abs() >= 1.0 {
        format!("{v:.4}")
    } else {
        format!("{v:.6}")
    }
}

/// Serialise the tracked list for the settings DB row.
pub fn smart_addresses_to_json(list: &[SmartAddress]) -> String {
    serde_json::to_string(list).unwrap_or_else(|_| "[]".to_string())
}

/// Parse the stored list, dropping invalid/duplicate rows.
pub fn smart_addresses_from_json(json: &str) -> Vec<SmartAddress> {
    let parsed: Vec<SmartAddress> = serde_json::from_str(json).unwrap_or_default();
    let mut out: Vec<SmartAddress> = Vec::new();
    for a in parsed {
        if let Some(addr) = validate_address(&a.address) {
            if !out.iter().any(|x: &SmartAddress| x.address == addr) {
                out.push(SmartAddress { address: addr, label: a.label });
            }
        }
        if out.len() >= SMART_MAX_ADDRESSES {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn address_validation_and_shortening() {
        let a = "0xAbC000000000000000000000000000000000dEaD";
        assert_eq!(
            validate_address(a).as_deref(),
            Some("0xabc000000000000000000000000000000000dead")
        );
        assert_eq!(
            validate_address(" 0x0000000000000000000000000000000000000001 ").as_deref(),
            Some("0x0000000000000000000000000000000000000001")
        );
        assert_eq!(validate_address("0x123"), None);
        assert_eq!(validate_address("not an address"), None);
        assert_eq!(validate_address(""), None);
        assert_eq!(short_address("0xabc000000000000000000000000000000000dead"), "0xabc0…dead");
    }

    #[test]
    fn poll_gap_staggers_and_bounds_rate() {
        assert_eq!(smart_poll_gap_secs(0), 20);
        assert_eq!(smart_poll_gap_secs(1), 20);
        assert_eq!(smart_poll_gap_secs(2), 10);
        assert_eq!(smart_poll_gap_secs(4), 5);
        assert_eq!(smart_poll_gap_secs(20), 3); // 60s per address
    }

    #[test]
    fn fills_and_state_parse_and_dedup() {
        let fills = parse_user_fills(&json!([
            {"coin":"BTC","px":"100000","sz":"0.5","side":"B","time":2000,
             "startPosition":"0","dir":"Open Long","closedPnl":"0",
             "hash":"0xaaa","oid":11,"tid":21,"crossed":true,"fee":"1.5"},
            {"coin":"ETH","px":"3000","sz":"2","side":"A","time":1000,
             "startPosition":"2","dir":"Close Long","closedPnl":"120",
             "hash":"0xbbb","oid":12,"tid":22,"crossed":false,"fee":"0.5"},
            {"coin":"","px":"1","sz":"1","side":"B","time":3000}
        ]));
        assert_eq!(fills.len(), 2);
        assert!(fills[0].is_open() && fills[0].is_large()); // $50k exactly
        assert!(fills[1].is_close() && !fills[1].is_large());
        let seen: HashSet<String> = [fills[0].key()].into_iter().collect();
        let fresh = new_fills(&seen, &fills);
        assert_eq!(fresh.len(), 1);
        assert_eq!(fresh[0].coin, "ETH");
        let note = fill_notification(true, "whale-1", &fills[0]);
        assert!(note.contains("【大額】") && note.contains("Open Long BTC"));
        let acct = parse_clearinghouse_state(&json!({
            "marginSummary": {"accountValue": "123456.7"},
            "withdrawable": "1000",
            "assetPositions": [
                {"position": {"coin":"BTC","szi":"0.5","entryPx":"99000",
                    "positionValue":"50000","unrealizedPnl":"500",
                    "liquidationPx":"80000","leverage":{"type":"cross","value":5}}},
                {"position": {"coin":"SOL","szi":"0","entryPx":"0",
                    "positionValue":"0","unrealizedPnl":"0"}}
            ]
        }));
        assert_eq!(acct.account_value, 123456.7);
        assert_eq!(acct.positions.len(), 1);
        assert_eq!(acct.positions[0].leverage, 5.0);
        assert_eq!(acct.positions[0].liquidation_px, Some(80000.0));
    }

    #[test]
    fn stored_list_roundtrip_drops_junk() {
        let list = vec![SmartAddress {
            address: "0x0000000000000000000000000000000000000001".into(),
            label: "mine".into(),
        }];
        let back = smart_addresses_from_json(&smart_addresses_to_json(&list));
        assert_eq!(back, list);
        let junk = smart_addresses_from_json(
            r#"[{"address":"bad","label":"x"},{"address":"0x0000000000000000000000000000000000000001","label":"a"},{"address":"0X0000000000000000000000000000000000000001","label":"dup"}]"#,
        );
        assert_eq!(junk.len(), 1);
        assert_eq!(smart_addresses_from_json("not json").len(), 0);
    }

    #[test]
    fn smart_recommendations_snapshot_is_valid() {
        // 8 core + 3 xyz, every address valid and unique,
        // metrics in sane ranges (2026-12-28 snapshot).
        assert_eq!(SMART_RECOMMENDATIONS.len(), 11);
        assert_eq!(
            SMART_RECOMMENDATIONS
                .iter()
                .filter(|r| r.group == SmartRecGroup::Core)
                .count(),
            8
        );
        assert_eq!(
            SMART_RECOMMENDATIONS
                .iter()
                .filter(|r| r.group == SmartRecGroup::Xyz)
                .count(),
            3
        );
        let mut seen = std::collections::HashSet::new();
        for r in SMART_RECOMMENDATIONS {
            assert_eq!(validate_address(r.address).as_deref(), Some(r.address));
            assert!(seen.insert(r.address), "duplicate {}", r.address);
            assert!((0.0..=100.0).contains(&r.win_rate_pct));
            assert!(r.profit_factor > 1.0);
            assert!(r.median_hold_h >= 0.5, "replicable holds only");
            assert!(!r.note_zh.is_empty() && !r.note_en.is_empty());
        }
        assert_eq!(SMART_RECOMMENDATION_SNAPSHOT, "2026-12-28");
    }
}
