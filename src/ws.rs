//! Hyperliquid WebSocket candle push (2.10.12).
//!
//! Why others are fast: they do not poll REST -- the
//! exchange pushes every trade/candle update over one
//! persistent WebSocket (no per-request weight, no round
//! trip per coin). We do the same for the Single chart:
//! subscribe `candle` for the focus coin+TF, merge each
//! push into the live series. REST stays for history /
//! Wall / List (weight-budgeted trunk unchanged).
//!
//! Minimal RFC6455 client over native-tls (already a
//! dependency): HTTP upgrade, masked client frames,
//! ping->pong, fragmentation reassembly. No new crate.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Duration;

use crate::{Candle, Msg};

fn b64(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in data.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        out.push(T[(b[0] >> 2) as usize] as char);
        out.push(T[(((b[0] & 3) << 4) | (b[1] >> 4)) as usize] as char);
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

/// Spawn a candle-push thread for coin+tf. `gen`/`my_gen`:
/// when the app bumps the generation (coin/TF/page change)
/// the thread exits within its 1s read timeout.
pub(crate) fn spawn_candle(
    coin: String,
    tf: String,
    tx: Sender<Msg>,
    gen: Arc<AtomicU64>,
    my_gen: u64,
) {
    std::thread::spawn(move || {
        // Reconnect with backoff while still current.
        let mut backoff = 1u64;
        while gen.load(Ordering::Relaxed) == my_gen {
            match run_once(&coin, &tf, &tx, &gen, my_gen) {
                Ok(()) => return, // generation moved on
                Err(_) => {
                    std::thread::sleep(Duration::from_secs(backoff));
                    backoff = (backoff * 2).min(30);
                }
            }
        }
    });
}

fn run_once(
    coin: &str,
    tf: &str,
    tx: &Sender<Msg>,
    gen: &Arc<AtomicU64>,
    my_gen: u64,
) -> Result<(), String> {
    let tcp = TcpStream::connect("api.hyperliquid.xyz:443").map_err(|e| e.to_string())?;
    tcp.set_read_timeout(Some(Duration::from_secs(1))).ok();
    tcp.set_nodelay(true).ok();
    let connector = native_tls::TlsConnector::new().map_err(|e| e.to_string())?;
    let mut tls = connector
        .connect("api.hyperliquid.xyz", tcp)
        .map_err(|e| e.to_string())?;
    let key = b64(&[7u8; 16]);
    let req = format!(
        "GET /ws HTTP/1.1\r\nHost: api.hyperliquid.xyz\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
    );
    tls.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    // Read handshake response headers; keep any frame bytes
    // that arrived in the same packet.
    let mut buf: Vec<u8> = Vec::new();
    let mut tmp = [0u8; 4096];
    let header_end = loop {
        if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break p + 4;
        }
        match tls.read(&mut tmp) {
            Ok(0) => return Err("ws handshake eof".into()),
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock
                || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                if gen.load(Ordering::Relaxed) != my_gen {
                    return Ok(());
                }
            }
            Err(e) => return Err(e.to_string()),
        }
        if buf.len() > 16384 {
            return Err("ws handshake too big".into());
        }
    };
    if !String::from_utf8_lossy(&buf[..header_end]).contains("101") {
        return Err("ws handshake rejected".into());
    }
    let mut pending: Vec<u8> = buf.split_off(header_end);
    let sub = format!(
        "{{\"method\":\"subscribe\",\"subscription\":{{\"type\":\"candle\",\"coin\":\"{coin}\",\"interval\":\"{tf}\"}}}}"
    );
    send_frame(&mut tls, 1, sub.as_bytes()).map_err(|e| e.to_string())?;

    let mut frag: Vec<u8> = Vec::new();
    loop {
        if gen.load(Ordering::Relaxed) != my_gen {
            let _ = send_frame(&mut tls, 8, &[]);
            return Ok(());
        }
        // Parse one frame from pending, refilling as needed.
        let frame = loop {
            if pending.len() >= 2 {
                let fin = pending[0] & 0x80 != 0;
                let opcode = pending[0] & 0x0f;
                let masked = pending[1] & 0x80 != 0;
                let mut len = (pending[1] & 0x7f) as usize;
                let mut off = 2usize;
                if len == 126 {
                    if pending.len() < off + 2 { /* need more */ }
                    else {
                        len = u16::from_be_bytes([pending[off], pending[off + 1]]) as usize;
                        off += 2;
                    }
                } else if len == 127 {
                    if pending.len() < off + 8 { /* need more */ }
                    else {
                        len = u64::from_be_bytes(pending[off..off + 8].try_into().unwrap()) as usize;
                        off += 8;
                    }
                }
                let mask_len = if masked { 4 } else { 0 };
                if pending.len() >= off + mask_len + len
                    && !(len == 126 && off == 2)
                    && !(len == 127 && off == 2)
                {
                    let mut payload = pending[off + mask_len..off + mask_len + len].to_vec();
                    if masked {
                        let m = &pending[off..off + 4];
                        for (i, b) in payload.iter_mut().enumerate() {
                            *b ^= m[i % 4];
                        }
                    }
                    pending.drain(..off + mask_len + len);
                    break Some((fin, opcode, payload));
                }
            }
            match tls.read(&mut tmp) {
                Ok(0) => return Err("ws eof".into()),
                Ok(n) => pending.extend_from_slice(&tmp[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
                {
                    break None; // re-check generation
                }
                Err(e) => return Err(e.to_string()),
            }
        };
        let Some((fin, opcode, payload)) = frame else { continue };
        match opcode {
            9 => {
                let _ = send_frame(&mut tls, 10, &payload);
            }
            8 => return Err("ws closed".into()),
            1 | 2 | 0 => {
                frag.extend_from_slice(&payload);
                if fin {
                    let text = String::from_utf8_lossy(&frag).to_string();
                    frag.clear();
                    if let Some(c) = parse_candle(&text) {
                        let _ = tx.send(Msg::WsCandle {
                            coin: coin.to_string(),
                            tf: tf.to_string(),
                            candle: c,
                        });
                    }
                }
            }
            _ => {}
        }
    }
}

/// {"channel":"candle","data":{"t":..,"o":"..","c":..,"h":..,"l":..,"v":..}}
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
