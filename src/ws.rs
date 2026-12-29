//! Public WebSocket push, no key: Hyperliquid candle
//! (Single focus + Wall trunk), allMids and
//! activeAssetCtx on the one trunk connection. (The
//! multi-source Data page feeds -- BN/OKX/LIT book and
//! trades, liquidation stream -- were removed with
//! the Data page in 2.10.50.)
//! Each thread has its own reconnect backoff; bumping
//! its generation stops it within the 1s read timeout.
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

use crate::{Candle, Msg};
use hyperliquid_terminal::model::{
    coalesce_ctx, parse_active_ctx, parse_all_mids, parse_proxy_url, ws_backoff_secs, CtxTick,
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

/// Fresh unpredictable mask per frame (2.10.42; was a fixed
/// constant). No new crate: `RandomState` is OS-seeded per
/// instance, so hashing a monotonic counter through a fresh
/// hasher yields unpredictable bytes each call.
fn random_bytes<const N: usize>() -> [u8; N] {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut out = [0u8; N];
    let mut filled = 0;
    while filled < N {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let mut h = RandomState::new().build_hasher();
        h.write_u64(n);
        h.write_u64(std::process::id() as u64);
        if let Ok(d) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
            h.write_u128(d.as_nanos());
        }
        let bytes = h.finish().to_be_bytes();
        let take = (N - filled).min(8);
        out[filled..filled + take].copy_from_slice(&bytes[..take]);
        filled += take;
    }
    out
}

fn send_frame<S: Write>(s: &mut S, opcode: u8, payload: &[u8]) -> std::io::Result<()> {
    // Client frames must be masked (RFC6455 5.3) with a fresh
    // unpredictable mask per frame (2.10.42).
    let mask = random_bytes::<4>();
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
/// TCP connect, via HTTPS_PROXY CONNECT tunnel when the
/// env proxy is set (same env REST honours); direct
/// otherwise. Proxy credentials go only to the proxy.
fn tcp_connect(host_port: &str, host: &str) -> Result<TcpStream, String> {
    let proxy = std::env::var("HTTPS_PROXY")
        .or_else(|_| std::env::var("https_proxy"))
        .ok()
        .and_then(|u| parse_proxy_url(&u));
    let (target, label) = match &proxy {
        Some((hp, _)) => (hp.as_str(), "proxy"),
        None => (host_port, host),
    };
    let addr = std::net::ToSocketAddrs::to_socket_addrs(&target)
        .map_err(|e| format!("dns {label}: {e}"))?
        .next()
        .ok_or_else(|| format!("dns {label}: no address"))?;
    let mut tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(10))
        .map_err(|e| format!("connect {label}: {e}"))?;
    if let Some((_, auth)) = &proxy {
        tcp.set_read_timeout(Some(Duration::from_secs(10))).ok();
        let mut req = format!(
            "CONNECT {host_port} HTTP/1.1\r\nHost: {host_port}\r\nProxy-Connection: keep-alive\r\n"
        );
        if let Some(a) = auth {
            req.push_str(&format!(
                "Proxy-Authorization: Basic {}\r\n",
                b64(a.as_bytes())
            ));
        }
        req.push_str("\r\n");
        tcp.write_all(req.as_bytes())
            .map_err(|e| format!("proxy connect {host}: {e}"))?;
        let mut buf: Vec<u8> = Vec::new();
        let mut tmp = [0u8; 1024];
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if buf.windows(4).any(|w| w == b"\r\n\r\n") {
                break;
            }
            if Instant::now() > deadline {
                return Err(format!("proxy connect timeout {host}"));
            }
            match tcp.read(&mut tmp) {
                Ok(0) => return Err(format!("proxy connect eof {host}")),
                Ok(n) => buf.extend_from_slice(&tmp[..n]),
                Err(e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut =>
                {
                    continue
                }
                Err(e) => return Err(format!("proxy connect {host}: {e}")),
            }
        }
        let head = String::from_utf8_lossy(&buf);
        let status = head.lines().next().unwrap_or("");
        if !status.contains(" 200") {
            return Err(format!("proxy connect {host}: {status}"));
        }
    }
    Ok(tcp)
}

fn ws_connect(
    host_port: &str,
    host: &str,
    path: &str,
    gen: &Arc<AtomicU64>,
    my_gen: u64,
) -> Result<(Tls, Vec<u8>), String> {
    // Connect with a timeout (2.10.30): a firewalled /
    // geo-blocked route used to hang the thread in
    // connect() forever, chip stuck on "connecting"
    // and generation changes unable to stop it.
    let tcp = tcp_connect(host_port, host)?;
    // 10s read timeout bounds the TLS handshake too; the
    // frame loop tightens it to 1s after the upgrade.
    tcp.set_read_timeout(Some(Duration::from_secs(10))).ok();
    tcp.set_nodelay(true).ok();
    let connector = native_tls::TlsConnector::new().map_err(|e| e.to_string())?;
    let mut tls = connector
        .connect(host, tcp)
        .map_err(|e| format!("tls {host}: {e}"))?;
    tls.get_mut()
        .set_read_timeout(Some(Duration::from_secs(1)))
        .ok();
    let key = b64(&random_bytes::<16>());
    // User-Agent: some venues' edge (Cloudflare in front
    // of OKX/Lighter) rejects bare upgrade requests.
    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\nUser-Agent: HyperliquidTerminal/2.10\r\nAccept: */*\r\n\r\n"
    );
    tls.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut buf: Vec<u8> = Vec::new();
    let mut tmp = [0u8; 4096];
    // Handshake deadline (2.10.30): a route that accepts
    // TLS then never answers must fail, not hang.
    let deadline = Instant::now() + Duration::from_secs(15);
    let header_end = loop {
        if Instant::now() > deadline {
            return Err(format!("handshake timeout {host}"));
        }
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
    let status_line = head.lines().next().unwrap_or("rejected").trim().to_string();
    let code: u32 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    if code != 101 {
        // e.g. Binance 451 restricted location: the code
        // rides in the note so the chip can name it.
        return Err(format!("handshake {status_line}"));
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
    pending: Vec<u8>,
    gen: &Arc<AtomicU64>,
    my_gen: u64,
    ping: Option<(Duration, String)>,
    idle_timeout: Option<Duration>,
    on_text: &mut dyn FnMut(&str) -> Result<(), String>,
) -> Result<(), String> {
    ws_loop_tick(tls, pending, gen, my_gen, ping, idle_timeout, on_text, &mut |_| Ok(()))
}

/// ws_loop plus a periodic tick (called once per frame
/// iteration; the read timeout bounds its cadence) that
/// may write frames -- the trunk uses it to flush
/// coalesced ticks and apply subscribe/unsubscribe
/// control messages on the same connection.
fn ws_loop_tick(
    tls: &mut Tls,
    mut pending: Vec<u8>,
    gen: &Arc<AtomicU64>,
    my_gen: u64,
    ping: Option<(Duration, String)>,
    idle_timeout: Option<Duration>,
    on_text: &mut dyn FnMut(&str) -> Result<(), String>,
    on_tick: &mut dyn FnMut(&mut Tls) -> Result<(), String>,
) -> Result<(), String> {
    let mut tmp = [0u8; 16384];
    let mut frag: Vec<u8> = Vec::new();
    let mut last_ping = Instant::now();
    // Idle watchdog (2.10.30): a half-open socket or a
    // silently-dead subscription (wrong route/symbol)
    // used to leave the chip "live"/"connecting"
    // forever. No frame within the window = reconnect
    // with the reason on the chip. None only for the
    // candle-only Single feed (quiet coins legitimately
    // go minutes between candle pushes).
    let mut last_frame = Instant::now();
    loop {
        on_tick(tls)?;
        if let Some(limit) = idle_timeout {
            if last_frame.elapsed() > limit {
                return Err(format!("ws idle {}s, reconnect", limit.as_secs()));
            }
        }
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
        last_frame = Instant::now();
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
/// Hyperliquid Single candle thread (2.10.12):
/// candle subscription only. (Data-page l2Book/trades
/// and the BN/OKX/LIT sources were removed with the
/// Data page in 2.10.50.)
pub(crate) fn spawn_candle(
    coin: String,
    tf: String,
    tx: Sender<Msg>,
    gen: Arc<AtomicU64>,
    my_gen: u64,
) {
    std::thread::spawn(move || {
        let mut backoff = 1u64;
        while gen.load(Ordering::Relaxed) == my_gen {
            let started = Instant::now();
            match run_hl(&coin, &tf, &tx, &gen, my_gen) {
                Ok(()) => return,
                Err(e) => {
                    let _ = e;
                    if gen.load(Ordering::Relaxed) != my_gen {
                        return;
                    }
                    if started.elapsed() > Duration::from_secs(60) {
                        backoff = 1;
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
    tx: &Sender<Msg>,
    gen: &Arc<AtomicU64>,
    my_gen: u64,
) -> Result<(), String> {
    let (mut tls, pending) =
        ws_connect("api.hyperliquid.xyz:443", "api.hyperliquid.xyz", "/ws", gen, my_gen)?;
    let sub = format!(
        "{{\"method\":\"subscribe\",\"subscription\":{{\"type\":\"candle\",\"coin\":\"{coin}\",\"interval\":\"{tf}\"}}}}"
    );
    send_frame(&mut tls, 1, sub.as_bytes()).map_err(|e| e.to_string())?;
    ws_loop(&mut tls, pending, gen, my_gen, None, None, &mut |text| {
        if let Some((c_coin, c_tf, c)) = parse_candle_full(text) {
            if c_coin == coin && c_tf == tf {
                let _ = tx.send(Msg::WsCandle { coin: coin.to_string(), tf: tf.to_string(), candle: c });
            }
        }
        Ok(())
    })
}

/// HL candle push: data carries s (coin) + i
/// (interval) beside the bar, so one trunk connection
/// can demultiplex the visible page's 24 candle
/// subscriptions (2.10.48).
fn parse_candle_full(text: &str) -> Option<(String, String, Candle)> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    if v.get("channel")?.as_str()? != "candle" {
        return None;
    }
    let d = v.get("data")?;
    let f = |k: &str| d.get(k)?.as_str()?.parse::<f64>().ok();
    Some((
        d.get("s")?.as_str()?.to_string(),
        d.get("i")?.as_str()?.to_string(),
        Candle {
            ts: d.get("t")?.as_i64()?,
            open: f("o")?,
            high: f("h")?,
            low: f("l")?,
            close: f("c")?,
            volume: f("v")?,
        },
    ))
}


/// page's 24 coins at the current TF (dynamic set via
/// the control channel: subscribe / unsubscribe on
/// the same connection when the page, ranking or TF
/// changes, never a connection per cell and never
/// the whole market; 1 + 24 + 24 = 49 subs of the
/// 1000/IP budget). The candle lane is what lets the
/// Wall skip periodic REST refreshes: push delivers
/// the forming bar and every bar roll at zero REST
/// weight, REST only seeds/heals the history window
/// (WS never sends history). Ticks coalesce here
/// (latest per coin) and flush at most every 100ms,
/// so the render thread sees <=10 batches/s.
/// Reconnect backoff 1/2/4..30s (reset after a minute
/// live); status is honest -- live only after first
/// data, down with the reason, and the UI marks
/// STALE after 15s of silence.
pub(crate) fn spawn_trunk(
    tx: Sender<Msg>,
    gen: Arc<AtomicU64>,
    my_gen: u64,
    ctl: std::sync::mpsc::Receiver<(Vec<String>, String)>,
) {
    std::thread::spawn(move || {
        let mut desired: (Vec<String>, String) = (Vec::new(), String::new());
        let mut attempt = 0u32;
        while gen.load(Ordering::Relaxed) == my_gen {
            while let Ok(coins) = ctl.try_recv() {
                desired = coins;
            }
            let started = Instant::now();
            match run_trunk(&tx, &gen, my_gen, &ctl, &mut desired) {
                Ok(()) => return,
                Err(e) => {
                    if gen.load(Ordering::Relaxed) != my_gen {
                        return;
                    }
                    let _ = tx.send(Msg::WsTrunkStatus {
                        live: false,
                        note: e.chars().take(90).collect(),
                    });
                    if started.elapsed() > Duration::from_secs(60) {
                        attempt = 0;
                    }
                    sleep_gen(&gen, my_gen, ws_backoff_secs(attempt));
                    attempt += 1;
                }
            }
        }
    });
}

fn run_trunk(
    tx: &Sender<Msg>,
    gen: &Arc<AtomicU64>,
    my_gen: u64,
    ctl: &std::sync::mpsc::Receiver<(Vec<String>, String)>,
    desired: &mut (Vec<String>, String),
) -> Result<(), String> {
    let (mut tls, pending) =
        ws_connect("api.hyperliquid.xyz:443", "api.hyperliquid.xyz", "/ws", gen, my_gen)?;
    // 100ms read timeout bounds the coalesce-flush tick.
    tls.get_mut()
        .set_read_timeout(Some(Duration::from_millis(100)))
        .ok();
    let sub_ctx = |tls: &mut Tls, method: &str, coin: &str| -> Result<(), String> {
        let body = format!(
            "{{\"method\":\"{method}\",\"subscription\":{{\"type\":\"activeAssetCtx\",\"coin\":\"{coin}\"}}}}"
        );
        send_frame(tls, 1, body.as_bytes()).map_err(|e| e.to_string())
    };
    let sub_candle = |tls: &mut Tls, method: &str, coin: &str, tf: &str| -> Result<(), String> {
        let body = format!(
            "{{\"method\":\"{method}\",\"subscription\":{{\"type\":\"candle\",\"coin\":\"{coin}\",\"interval\":\"{tf}\"}}}}"
        );
        send_frame(tls, 1, body.as_bytes()).map_err(|e| e.to_string())
    };
    send_frame(
        &mut tls,
        1,
        b"{\"method\":\"subscribe\",\"subscription\":{\"type\":\"allMids\"}}",
    )
    .map_err(|e| e.to_string())?;
    // Subscribed set as (coin, tf) candle pairs + ctx
    // coins; a TF switch unsubscribes every old-TF
    // candle and subscribes the new TF (2.10.48).
    let mut subscribed: Vec<String> = Vec::new();
    let mut subscribed_candles: Vec<(String, String)> = Vec::new();
    for coin in desired.0.clone() {
        sub_ctx(&mut tls, "subscribe", &coin)?;
        subscribed.push(coin.clone());
        if !desired.1.is_empty() {
            sub_candle(&mut tls, "subscribe", &coin, &desired.1)?;
            subscribed_candles.push((coin, desired.1.clone()));
        }
    }
    // Shared between the text and tick closures (same
    // thread, RefCell is enough).
    let mids_buf = std::rc::Rc::new(std::cell::RefCell::new(
        std::collections::HashMap::<String, f64>::new(),
    ));
    let ctx_buf = std::rc::Rc::new(std::cell::RefCell::new(Vec::<CtxTick>::new()));
    let candle_buf = std::rc::Rc::new(std::cell::RefCell::new(
        std::collections::HashMap::<String, (String, Candle)>::new(),
    ));
    let (mids_text, ctx_text, candle_text) =
        (mids_buf.clone(), ctx_buf.clone(), candle_buf.clone());
    let mut last_flush = Instant::now();
    let mut live_sent = false;
    ws_loop_tick(
        &mut tls,
        pending,
        gen,
        my_gen,
        // Server closes a connection silent for 60s;
        // protocol ping every 30s keeps the trunk up.
        Some((Duration::from_secs(30), "{\"method\":\"ping\"}".to_string())),
        Some(Duration::from_secs(30)),
        &mut |text| {
            if let Some(mids) = parse_all_mids(text) {
                for (coin, px) in mids {
                    mids_text.borrow_mut().insert(coin, px);
                }
            } else if let Some(tick) = parse_active_ctx(text) {
                ctx_text.borrow_mut().push(tick);
            } else if let Some((coin, tf, candle)) = parse_candle_full(text) {
                candle_text.borrow_mut().insert(coin, (tf, candle));
            }
            if !live_sent
                && (!mids_text.borrow().is_empty()
                    || !ctx_text.borrow().is_empty()
                    || !candle_text.borrow().is_empty())
            {
                live_sent = true;
                let _ = tx.send(Msg::WsTrunkStatus { live: true, note: String::new() });
            }
            Ok(())
        },
        &mut |tls| {
            // Dynamic set: diff desired vs subscribed
            // for ctx coins and (coin, tf) candles.
            while let Ok(next) = ctl.try_recv() {
                *desired = next;
            }
            for coin in subscribed.clone() {
                if !desired.0.contains(&coin) {
                    sub_ctx(tls, "unsubscribe", &coin)?;
                    subscribed.retain(|c| c != &coin);
                }
            }
            for coin in desired.0.clone() {
                if !subscribed.contains(&coin) {
                    sub_ctx(tls, "subscribe", &coin)?;
                    subscribed.push(coin);
                }
            }
            let want_candles: Vec<(String, String)> = if desired.1.is_empty() {
                Vec::new()
            } else {
                desired.0.iter().map(|c| (c.clone(), desired.1.clone())).collect()
            };
            for pair in subscribed_candles.clone() {
                if !want_candles.contains(&pair) {
                    sub_candle(tls, "unsubscribe", &pair.0, &pair.1)?;
                    subscribed_candles.retain(|p| p != &pair);
                }
            }
            for pair in want_candles {
                if !subscribed_candles.contains(&pair) {
                    sub_candle(tls, "subscribe", &pair.0, &pair.1)?;
                    subscribed_candles.push(pair);
                }
            }
            // Coalesced flush: at most 10 batches/s.
            if last_flush.elapsed() >= Duration::from_millis(100)
                && (!mids_buf.borrow().is_empty()
                    || !ctx_buf.borrow().is_empty()
                    || !candle_buf.borrow().is_empty())
            {
                last_flush = Instant::now();
                if !mids_buf.borrow().is_empty() {
                    let batch: Vec<(String, f64)> =
                        mids_buf.borrow_mut().drain().collect();
                    let _ = tx.send(Msg::WsMids(batch));
                }
                if !ctx_buf.borrow().is_empty() {
                    let batch = coalesce_ctx(std::mem::take(&mut *ctx_buf.borrow_mut()));
                    let _ = tx.send(Msg::WsCtx(batch));
                }
                if !candle_buf.borrow().is_empty() {
                    let batch: Vec<(String, String, Candle)> = candle_buf
                        .borrow_mut()
                        .drain()
                        .map(|(coin, (tf, candle))| (coin, tf, candle))
                        .collect();
                    let _ = tx.send(Msg::WsCandleBatch(batch));
                }
            }
            Ok(())
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_is_fresh_and_frame_roundtrips() {
        // Masks vary per call (collect several; all-identical
        // would mean the fixed-mask bug is back).
        let masks: Vec<[u8; 4]> = (0..16).map(|_| random_bytes::<4>()).collect();
        assert!(masks.windows(2).any(|w| w[0] != w[1]));
        // Frame: FIN+opcode, masked bit, mask, XORed payload.
        let mut wire: Vec<u8> = Vec::new();
        send_frame(&mut wire, 0x1, b"hello").unwrap();
        assert_eq!(wire[0], 0x81);
        assert_eq!(wire[1], 0x80 | 5);
        let mask = &wire[2..6];
        let decoded: Vec<u8> = wire[6..]
            .iter()
            .enumerate()
            .map(|(i, b)| b ^ mask[i % 4])
            .collect();
        assert_eq!(decoded, b"hello");
    }

    #[test]
    fn candle_push_demultiplexes_coin_and_interval() {
        // Trunk candle lane (2.10.48): one connection,
        // 24 subscriptions, demux by s/i.
        let text = r#"{"channel":"candle","data":{"t":1700000000000,"T":1700000059999,"s":"xyz:ANT","i":"1m","o":"1.5","c":"1.6","h":"1.7","l":"1.4","v":"123.4","n":42}}"#;
        let (coin, tf, c) = parse_candle_full(text).unwrap();
        assert_eq!(coin, "xyz:ANT");
        assert_eq!(tf, "1m");
        assert_eq!(c.ts, 1700000000000);
        assert!((c.close - 1.6).abs() < 1e-9);
        assert!(parse_candle_full(r#"{"channel":"allMids","data":{}}"#).is_none());
    }
}
