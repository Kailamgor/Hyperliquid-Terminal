//! Public WebSocket push, no key (2.10.12 candle;
//! 2.10.28 multi-source Data page).
//!
//! Why others are fast: they do not poll REST -- the
//! exchange pushes every trade/book update over one
//! persistent WebSocket. Sources:
//! - HYPE: Hyperliquid candle (+ l2Book/trades on the
//!   Data page when HYPE is enabled; Single stays
//!   candle-only like 2.10.26).
//! - BN: Binance Futures aggTrade + depth20@100ms.
//!   Region blocks surface as a down status with the
//!   handshake line, never as fake live data.
//! - OKX: trades + books5 (5 levels, labelled as such).
//! - LIT: Lighter order_book/trade after a REST
//!   orderBooks market lookup; snapshot + nonce deltas.
//! Each source runs its own thread with its own
//! reconnect backoff; bumping its generation (coin /
//! source toggle / leaving Data) stops it within the
//! 1s read timeout.
//!
//! Minimal RFC6455 client over native-tls (already a
//! dependency): HTTP upgrade, masked client frames,
//! ping->pong, fragmentation reassembly. No new crate.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::{now_ms, Candle, Msg};
use hyperliquid_terminal::model::{
    bn_symbol, lit_market_id, okx_inst_id, parse_bn_message, parse_lit_book, parse_lit_trades,
    parse_okx_message, BookLevel, LitBook, OfEvent, OfSource, TradePrint,
};

fn b64(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in data.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        out.push(T[(b[0] >> 2) as usize] as char);
        out.push(T[(((b[0] & 3) << 4) | (b[1] >> 6)) as usize] as char);
        out.push(if c.len() > 1 { T[(((b[1] & 15) << 2) | (b[2] >> 6)) as usize] as char } else { '=' });
        out.push(if c.len() > 2 { T[(b[2] & 63) as usize] as char } else { '=' });
    }
    out
}

fn send_frame<S: Write>(s: &mut S, opcode: u8, payload: &[u8]) -> std::io::Result<()> {
    // Client frames must be masked (RFC6455 5.3).
    let mask = [0x5au8, 0xa5, 0x3c, 0xc3];
    let mut hdr = vec![0x80 | opcode];
    match payload.len() {
        n if n < 126 => hdr.push(0x80 | n as u8),
        n if n <= 0xffff => {
            hdr.push(0x80 | 126);
            hdr.extend_from_slice(&(n as u16).to_be_bytes());
        }
        n => {
            hdr.push(0x80 | 127);
            hdr.extend_from_slice(&(n as u64).to_be_bytes());
        }
    }
    hdr.extend_from_slice(&mask);
    s.write_all(&hdr)?;
    let masked: Vec<u8> = payload.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]).collect();
    s.write_all(&masked)?;
    s.flush()
}

type Tls = native_tls::TlsStream<TcpStream>;

/// TLS + HTTP upgrade. A non-101 status (e.g. Binance
/// region block) is an error carrying the status line
/// for the source chip.
fn ws_connect(
    host_port: &str,
    host: &str,
    path: &str,
    gen: &Arc<AtomicU64>,
    my_gen: u64,
) -> Result<(Tls, Vec<u8>), String> {
    let tcp = TcpStream::connect(host_port).map_err(|e| e.to_string())?;
    tcp.set_read_timeout(Some(Duration::from_secs(1))).ok();
    tcp.set_nodelay(true).ok();
    let connector = native_tls::TlsConnector::new().map_err(|e| e.to_string())?;
    let mut tls = connector.connect(host, tcp).map_err(|e| e.to_string())?;
    let key = b64(&[7u8; 16]);
    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
    );
    tls.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut buf: Vec<u8> = Vec::new();
    let mut tmp = [0u8; 4096];
    let header_end = loop {
        if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break p + 4;
        }
        match tls.read(&mut tmp) {
            Ok(0) => return Err("ws handshake eof".into()),
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                if gen.load(Ordering::Relaxed) != my_gen {
                    return Err("generation moved on".into());
                }
            }
            Err(e) => return Err(e.to_string()),
        }
        if buf.len() > 16384 {
            return Err("ws handshake too big".into());
        }
    };
    let head = String::from_utf8_lossy(&buf[..header_end]).to_string();
    if !head.contains(" 101") {
        let line = head.lines().next().unwrap_or("rejected").trim().to_string();
        return Err(format!("handshake {line}"));
    }
    let pending: Vec<u8> = buf.split_off(header_end);
    Ok((tls, pending))
}

/// Frame loop shared by every source. `ping` is an
/// application-level keepalive (OKX "ping", Lighter
/// {"type":"ping"}); protocol pings always get pongs.
/// Ok(()) = generation moved on; Err = reconnect.
fn ws_loop(
    tls: &mut Tls,
    mut pending: Vec<u8>,
    gen: &Arc<AtomicU64>,
    my_gen: u64,
    ping: Option<(Duration, String)>,
    on_text: &mut dyn FnMut(&str) -> Result<(), String>,
) -> Result<(), String> {
    let mut tmp = [0u8; 16384];
    let mut frag: Vec<u8> = Vec::new();
    let mut last_ping = Instant::now();
    loop {
        if gen.load(Ordering::Relaxed) != my_gen {
            let _ = send_frame(tls, 8, &[]);
            return Ok(());
        }
        if let Some((every, payload)) = &ping {
            if last_ping.elapsed() >= *every {
                send_frame(tls, 1, payload.as_bytes()).map_err(|e| e.to_string())?;
                last_ping = Instant::now();
            }
        }
        let frame = loop {
            if pending.len() >= 2 {
                let fin = pending[0] & 0x80 != 0;
                let opcode = pending[0] & 0x0f;
                let masked = pending[1] & 0x80 != 0;
                let mut len = (pending[1] & 0x7f) as usize;
                let mut off = 2usize;
                let mut header_ready = true;
                if len == 126 {
                    if pending.len() < off + 2 {
                        header_ready = false;
                    } else {
                        len = u16::from_be_bytes([pending[off], pending[off + 1]]) as usize;
                        off += 2;
                    }
                } else if len == 127 {
                    if pending.len() < off + 8 {
                        header_ready = false;
                    } else {
                        len = u64::from_be_bytes(pending[off..off + 8].try_into().unwrap()) as usize;
                        off += 8;
                    }
                }
                let mask_len = if masked { 4 } else { 0 };
                if header_ready && pending.len() >= off + mask_len + len {
                    let mut payload = pending[off + mask_len..off + mask_len + len].to_vec();
                    if masked {
                        let m = [pending[off], pending[off + 1], pending[off + 2], pending[off + 3]];
                        for (i, b) in payload.iter_mut().enumerate() {
                            *b ^= m[i % 4];
                        }
                    }
                    pending.drain(..off + mask_len + len);
                    break Some((fin, opcode, payload));
                }
                if len > 16 * 1024 * 1024 {
                    return Err("ws frame too big".into());
                }
            }
            match tls.read(&mut tmp) {
                Ok(0) => return Err("ws eof".into()),
                Ok(n) => pending.extend_from_slice(&tmp[..n]),
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut =>
                {
                    break None;
                }
                Err(e) => return Err(e.to_string()),
            }
        };
        let Some((fin, opcode, payload)) = frame else { continue };
        match opcode {
            9 => {
                let _ = send_frame(tls, 10, &payload);
            }
            8 => return Err("ws closed by server".into()),
            1 | 2 | 0 => {
                frag.extend_from_slice(&payload);
                if fin {
                    let text = String::from_utf8_lossy(&frag).to_string();
                    frag.clear();
                    on_text(&text)?;
                }
            }
            _ => {}
        }
    }
}

fn sleep_gen(gen: &Arc<AtomicU64>, my_gen: u64, secs: u64) {
    let mut left = secs * 5;
    while left > 0 && gen.load(Ordering::Relaxed) == my_gen {
        std::thread::sleep(Duration::from_millis(200));
        left -= 1;
    }
}

fn send_status(tx: &Sender<Msg>, src: u8, coin: &str, status: u8, note: &str) {
    let _ = tx.send(Msg::OfStatus {
        src,
        coin: coin.to_string(),
        status,
        note: note.chars().take(90).collect(),
    });
}

fn send_event(tx: &Sender<Msg>, src: u8, coin: &str, ev: OfEvent) {
    match ev {
        OfEvent::Book { bids, asks, ts } => {
            let _ = tx.send(Msg::WsBook { src, coin: coin.to_string(), bids, asks, ts });
        }
        OfEvent::Trades(trades) => {
            if !trades.is_empty() {
                let _ = tx.send(Msg::WsTrades { src, coin: coin.to_string(), trades });
            }
        }
    }
}

/// Hyperliquid thread: candle always; l2Book+trades only
/// when `want_of` (Data page + HYPE enabled).
pub(crate) fn spawn_candle(
    coin: String,
    tf: String,
    want_of: bool,
    tx: Sender<Msg>,
    gen: Arc<AtomicU64>,
    my_gen: u64,
) {
    std::thread::spawn(move || {
        let mut backoff = 1u64;
        while gen.load(Ordering::Relaxed) == my_gen {
            if want_of {
                send_status(&tx, 3, &coin, 0, "");
            }
            match run_hl(&coin, &tf, want_of, &tx, &gen, my_gen) {
                Ok(()) => return,
                Err(e) => {
                    if gen.load(Ordering::Relaxed) != my_gen {
                        return;
                    }
                    if want_of {
                        send_status(&tx, 3, &coin, 2, &e);
                    }
                    sleep_gen(&gen, my_gen, backoff);
                    backoff = (backoff * 2).min(30);
                }
            }
        }
    });
}

fn run_hl(
    coin: &str,
    tf: &str,
    want_of: bool,
    tx: &Sender<Msg>,
    gen: &Arc<AtomicU64>,
    my_gen: u64,
) -> Result<(), String> {
    let (mut tls, pending) =
        ws_connect("api.hyperliquid.xyz:443", "api.hyperliquid.xyz", "/ws", gen, my_gen)?;
    let mut subs = vec![format!(
        "{{\"method\":\"subscribe\",\"subscription\":{{\"type\":\"candle\",\"coin\":\"{coin}\",\"interval\":\"{tf}\"}}}}"
    )];
    if want_of {
        subs.push(format!(
            "{{\"method\":\"subscribe\",\"subscription\":{{\"type\":\"l2Book\",\"coin\":\"{coin}\"}}}}"
        ));
        subs.push(format!(
            "{{\"method\":\"subscribe\",\"subscription\":{{\"type\":\"trades\",\"coin\":\"{coin}\"}}}}"
        ));
    }
    for sub in subs {
        send_frame(&mut tls, 1, sub.as_bytes()).map_err(|e| e.to_string())?;
    }
    let mut live_sent = false;
    ws_loop(&mut tls, pending, gen, my_gen, None, &mut |text| {
        if let Some(c) = parse_candle(text) {
            let _ = tx.send(Msg::WsCandle { coin: coin.to_string(), tf: tf.to_string(), candle: c });
        } else if want_of {
            if let Some((bids, asks, ts)) = parse_book(text) {
                if !live_sent {
                    live_sent = true;
                    send_status(tx, 3, coin, 1, "");
                }
                send_event(tx, 3, coin, OfEvent::Book { bids, asks, ts });
            } else if let Some(trades) = parse_trades(text) {
                if !trades.is_empty() && !live_sent {
                    live_sent = true;
                    send_status(tx, 3, coin, 1, "");
                }
                send_event(tx, 3, coin, OfEvent::Trades(trades));
            }
        }
        Ok(())
    })
}

/// External source thread (BN=0, OKX=1, LIT=2).
pub(crate) fn spawn_source(src: u8, coin: String, tx: Sender<Msg>, gen: Arc<AtomicU64>, my_gen: u64) {
    std::thread::spawn(move || {
        let mut backoff = 1u64;
        while gen.load(Ordering::Relaxed) == my_gen {
            send_status(&tx, src, &coin, 0, "");
            match run_source(src, &coin, &tx, &gen, my_gen) {
                // Ok = generation moved on, or terminal
                // (Lighter has no such market).
                Ok(()) => return,
                Err(e) => {
                    if gen.load(Ordering::Relaxed) != my_gen {
                        return;
                    }
                    send_status(&tx, src, &coin, 2, &e);
                    sleep_gen(&gen, my_gen, backoff);
                    backoff = (backoff * 2).min(30);
                }
            }
        }
    });
}

fn run_source(
    src: u8,
    coin: &str,
    tx: &Sender<Msg>,
    gen: &Arc<AtomicU64>,
    my_gen: u64,
) -> Result<(), String> {
    match OfSource::from_index(src as usize) {
        OfSource::Bn => {
            let sym = bn_symbol(coin);
            let path = format!("/stream?streams={sym}@aggTrade/{sym}@depth20@100ms");
            let (mut tls, pending) =
                ws_connect("fstream.binance.com:443", "fstream.binance.com", &path, gen, my_gen)?;
            let mut live_sent = false;
            ws_loop(&mut tls, pending, gen, my_gen, None, &mut |text| {
                if let Some(ev) = parse_bn_message(text, now_ms()) {
                    if !live_sent {
                        live_sent = true;
                        send_status(tx, src, coin, 1, "");
                    }
                    send_event(tx, src, coin, ev);
                }
                Ok(())
            })
        }
        OfSource::Okx => {
            let inst = okx_inst_id(coin);
            let (mut tls, pending) =
                ws_connect("ws.okx.com:8443", "ws.okx.com", "/ws/v5/public", gen, my_gen)?;
            for channel in ["trades", "books5"] {
                let sub = format!(
                    "{{\"op\":\"subscribe\",\"args\":[{{\"channel\":\"{channel}\",\"instId\":\"{inst}\"}}]}}"
                );
                send_frame(&mut tls, 1, sub.as_bytes()).map_err(|e| e.to_string())?;
            }
            let mut live_sent = false;
            ws_loop(
                &mut tls,
                pending,
                gen,
                my_gen,
                Some((Duration::from_secs(20), "ping".to_string())),
                &mut |text| {
                    if text == "pong" {
                        return Ok(());
                    }
                    if text.contains("\"event\":\"error\"") {
                        return Err(format!(
                            "OKX error: {}",
                            text.chars().take(80).collect::<String>()
                        ));
                    }
                    if let Some(ev) = parse_okx_message(text, coin) {
                        if !live_sent {
                            live_sent = true;
                            send_status(tx, src, coin, 1, "");
                        }
                        send_event(tx, src, coin, ev);
                    }
                    Ok(())
                },
            )
        }
        OfSource::Lit => {
            let body = lit_order_books()?;
            let Some(id) = lit_market_id(&body, coin) else {
                send_status(tx, src, coin, 2, "no such market on Lighter");
                return Ok(());
            };
            let (mut tls, pending) = ws_connect(
                "mainnet.zklighter.elliot.ai:443",
                "mainnet.zklighter.elliot.ai",
                "/stream?readonly=true",
                gen,
                my_gen,
            )?;
            for channel in [format!("order_book/{id}"), format!("trade/{id}")] {
                let sub = format!("{{\"type\":\"subscribe\",\"channel\":\"{channel}\"}}");
                send_frame(&mut tls, 1, sub.as_bytes()).map_err(|e| e.to_string())?;
            }
            let mut book = LitBook::default();
            let mut have_snapshot = false;
            let mut live_sent = false;
            ws_loop(
                &mut tls,
                pending,
                gen,
                my_gen,
                Some((Duration::from_secs(60), "{\"type\":\"ping\"}".to_string())),
                &mut |text| {
                    if let Some((snapshot, bids, asks, nonce, begin)) = parse_lit_book(text) {
                        if snapshot || !have_snapshot {
                            book.apply_snapshot(&bids, &asks, nonce);
                            have_snapshot = true;
                        } else if !book.apply_delta(&bids, &asks, nonce, begin) {
                            return Err("Lighter nonce gap, resync".into());
                        }
                        let (b, a) = book.levels(50);
                        if !b.is_empty() && !a.is_empty() {
                            if !live_sent {
                                live_sent = true;
                                send_status(tx, src, coin, 1, "");
                            }
                            send_event(tx, src, coin, OfEvent::Book { bids: b, asks: a, ts: now_ms() });
                        }
                    } else if let Some(trades) = parse_lit_trades(text, now_ms()) {
                        if !live_sent {
                            live_sent = true;
                            send_status(tx, src, coin, 1, "");
                        }
                        send_event(tx, src, coin, OfEvent::Trades(trades));
                    }
                    Ok(())
                },
            )
        }
        OfSource::Hype => Err("HYPE uses spawn_candle".into()),
    }
}

fn lit_order_books() -> Result<String, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(15))
        .user_agent("HyperliquidTerminal/2.10")
        .build();
    agent
        .get("https://mainnet.zklighter.elliot.ai/api/v1/orderBooks")
        .call()
        .map_err(|e| format!("Lighter orderBooks: {e}"))?
        .into_string()
        .map_err(|e| format!("Lighter orderBooks body: {e}"))
}

fn parse_candle(text: &str) -> Option<Candle> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    if v.get("channel")?.as_str()? != "candle" {
        return None;
    }
    let d = v.get("data")?;
    let f = |k: &str| d.get(k)?.as_str()?.parse::<f64>().ok();
    Some(Candle {
        ts: d.get("t")?.as_i64()?,
        open: f("o")?,
        high: f("h")?,
        low: f("l")?,
        close: f("c")?,
        volume: f("v")?,
    })
}

fn parse_book(text: &str) -> Option<(Vec<BookLevel>, Vec<BookLevel>, i64)> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    if v.get("channel")?.as_str()? != "l2Book" {
        return None;
    }
    let d = v.get("data")?;
    let levels = d.get("levels")?.as_array()?;
    let side = |i: usize| -> Vec<BookLevel> {
        levels
            .get(i)
            .and_then(|a| a.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|l| {
                        Some(BookLevel {
                            px: l.get("px")?.as_str()?.parse().ok()?,
                            sz: l.get("sz")?.as_str()?.parse().ok()?,
                            n: l.get("n")?.as_u64()? as u32,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    Some((side(0), side(1), d.get("time")?.as_i64()?))
}

/// side "B" = taker bought, "A" = taker sold.
fn parse_trades(text: &str) -> Option<Vec<TradePrint>> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    if v.get("channel")?.as_str()? != "trades" {
        return None;
    }
    let arr = v.get("data")?.as_array()?;
    Some(
        arr.iter()
            .filter_map(|t| {
                Some(TradePrint {
                    ts: t.get("time")?.as_i64()?,
                    px: t.get("px")?.as_str()?.parse().ok()?,
                    sz: t.get("sz")?.as_str()?.parse().ok()?,
                    buy: t.get("side")?.as_str()? == "B",
                    src: 3,
                })
            })
            .collect(),
    )
}
