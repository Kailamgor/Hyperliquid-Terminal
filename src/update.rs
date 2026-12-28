//! Self-update via GitHub Releases (2.9.19), Tailscale-style:
//! press the version label -> check -> download -> replace -> restart.
//!
//! Flow: GET /repos/Kailamgor/Hyperliquid-Terminal/releases/latest,
//! compare tag (vX.Y.Z) with CARGO_PKG_VERSION. A release should
//! attach BOTH the Win11 zip and a bare `HyperliquidTerminal.exe`:
//! the bare exe is what self-replace consumes. Windows cannot
//! overwrite a running exe but CAN rename it, so install is:
//! download new exe beside current -> rename current to
//! `HyperliquidTerminal.old.exe` -> rename new into place ->
//! spawn new -> exit. The .old file is deleted on next start.
//! If only a zip asset exists we download it next to the exe and
//! open that folder instead of pretending to self-replace.
//!
//! Digest gate (2.10.42): when the GitHub API supplies a
//! `sha256:<hex>` asset digest, the download is hashed while it
//! streams and a mismatch deletes the file and fails -- the
//! staged exe is never installed. When no digest is supplied
//! there is NO self-replace at all: the asset is downloaded next
//! to the exe and the folder opened for manual install (see
//! `self_replaceable`). The exe is unsigned, so this cannot stop
//! a compromised release pipeline; it stops corrupt downloads
//! and swapped assets.
//!
//! Limits: the repo/releases must be public (unauthenticated API);
//! a private repo returns 404 and the UI says so plainly. The exe
//! is unsigned, so SmartScreen may prompt on the new binary too.

use serde_json::Value;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const REPO: &str = "Kailamgor/Hyperliquid-Terminal";
pub const LATEST_URL: &str =
    "https://api.github.com/repos/Kailamgor/Hyperliquid-Terminal/releases/latest";

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub tag: String,
    pub html_url: String,
    /// Bare-exe asset (preferred, self-replaceable).
    pub exe: Option<Asset>,
    /// Zip asset (fallback, manual install).
    pub zip: Option<Asset>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    /// `sha256:<hex>` digest from the GitHub API when present.
    pub digest: Option<String>,
}

/// Sidebar version-button state, for label rendering (2.9.38).
/// The sidebar is 196px wide (172px usable, 148px of text after
/// 12px padding each side): the old labels ("Restart to update
/// to v2.9.37", "v2.9.37 · Update check failed — click to
/// retry", "Zip downloaded — unzip to update") overflowed and
/// were clipped at the button edge. Labels here are the short
/// forms that fit; the full wording lives in the tooltip
/// (`version_button_tooltip`), and the GUI additionally
/// auto-shrinks the font (12.5 -> 10pt) and wraps as a last
/// resort, so no state can truncate again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VersionButtonState<'a> {
    Idle,
    Checking,
    UpToDate,
    Available(&'a str),
    /// (version, percent downloaded)
    Downloading(&'a str, f64),
    ReadyToRestart(&'a str),
    ZipDownloaded,
    Failed,
}

/// Short label shown on the sidebar version button (2.9.38).
pub fn version_button_label(zh: bool, cur: &str, state: VersionButtonState) -> String {
    match state {
        VersionButtonState::Idle => format!("v{cur}"),
        VersionButtonState::Checking => {
            if zh { format!("v{cur} · 檢查更新中…") }
            else { format!("v{cur} · Checking…") }
        }
        VersionButtonState::UpToDate => {
            if zh { format!("v{cur} · 已是最新版") }
            else { format!("v{cur} · Up to date") }
        }
        VersionButtonState::Available(v) => {
            if zh { format!("⬆ 更新至 v{v}") }
            else { format!("⬆ Update to v{v}") }
        }
        VersionButtonState::Downloading(v, pct) => {
            if zh { format!("下載緊 v{v} · {pct:.0}%") }
            else { format!("Downloading v{v} · {pct:.0}%") }
        }
        VersionButtonState::ReadyToRestart(v) => {
            if zh { format!("↻ 重啟更新至 v{v}") }
            else { format!("↻ Restart to update v{v}") }
        }
        VersionButtonState::ZipDownloaded => {
            if zh { "已下載，手動安裝".to_string() }
            else { "Downloaded — manual".to_string() }
        }
        VersionButtonState::Failed => {
            if zh { format!("v{cur} · 檢查失敗，重試") }
            else { format!("v{cur} · Failed — retry") }
        }
    }
}

/// Full wording for the version button tooltip (2.9.38): the
/// button face is shortened to fit the sidebar, nothing is lost.
pub fn version_button_tooltip(zh: bool, cur: &str, state: VersionButtonState) -> String {
    match state {
        VersionButtonState::Idle => {
            if zh { format!("v{cur} · 長按檢查更新") }
            else { format!("v{cur} · Hold to check for updates") }
        }
        VersionButtonState::Checking => {
            if zh { format!("v{cur} · 檢查更新中…") }
            else { format!("v{cur} · Checking for updates…") }
        }
        VersionButtonState::UpToDate => {
            if zh { format!("v{cur} · 已是最新版") }
            else { format!("v{cur} · Up to date") }
        }
        VersionButtonState::Available(v) => {
            if zh { format!("⬆ 更新至 v{v}（撳一下下載）") }
            else { format!("⬆ Update to v{v} (click to download)") }
        }
        VersionButtonState::Downloading(v, pct) => {
            if zh { format!("下載緊 v{v} · {pct:.0}%") }
            else { format!("Downloading v{v} · {pct:.0}%") }
        }
        VersionButtonState::ReadyToRestart(v) => {
            if zh { format!("↻ 重啟更新至 v{v}") }
            else { format!("↻ Restart to update to v{v}") }
        }
        VersionButtonState::ZipDownloaded => {
            if zh { "已下載到 exe 旁邊資料夾，請手動安裝（無 digest 唔自我替換）".to_string() }
            else { "Downloaded beside the exe — install manually (no digest, no self-replace)".to_string() }
        }
        VersionButtonState::Failed => {
            if zh { format!("v{cur} · 更新檢查失敗，撳一下重試") }
            else { format!("v{cur} · Update check failed — hold to retry") }
        }
    }
}

/// Parse "v2.9.19" / "2.9.19" / "v2.10" into numeric parts.
pub fn parse_version(s: &str) -> Option<Vec<u64>> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let core = s.split(['-', '+']).next()?;
    if core.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for part in core.split('.') {
        if part.is_empty() || !part.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        out.push(part.parse::<u64>().ok()?);
    }
    Some(out)
}

/// True when `latest` is strictly newer than `current`.
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(a), Some(b)) => {
            let n = a.len().max(b.len());
            for i in 0..n {
                let (x, y) = (
                    a.get(i).copied().unwrap_or(0),
                    b.get(i).copied().unwrap_or(0),
                );
                if x != y {
                    return x > y;
                }
            }
            false
        }
        _ => false,
    }
}

/// Pick the downloadable assets out of a releases/latest payload.
pub fn parse_release(v: &Value) -> Result<Release, String> {
    let tag = v
        .get("tag_name")
        .and_then(|t| t.as_str())
        .ok_or("release has no tag_name")?
        .to_string();
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    if parse_version(&version).is_none() {
        return Err(format!("unparsable release tag {tag}"));
    }
    let mut exe = None;
    let mut zip = None;
    if let Some(assets) = v.get("assets").and_then(|a| a.as_array()) {
        for a in assets {
            let name = a.get("name").and_then(|n| n.as_str()).unwrap_or("");
            let url = a
                .get("browser_download_url")
                .and_then(|u| u.as_str())
                .unwrap_or("");
            if url.is_empty() {
                continue;
            }
            let asset = Asset {
                name: name.to_string(),
                url: url.to_string(),
                size: a.get("size").and_then(|s| s.as_u64()).unwrap_or(0),
                digest: a
                    .get("digest")
                    .and_then(|d| d.as_str())
                    .map(|d| d.to_string()),
            };
            let lower = name.to_ascii_lowercase();
            if lower.ends_with(".exe") && exe.is_none() {
                exe = Some(asset);
            } else if lower.ends_with(".zip") && zip.is_none() {
                zip = Some(asset);
            }
        }
    }
    Ok(Release {
        version,
        tag,
        html_url: v
            .get("html_url")
            .and_then(|u| u.as_str())
            .unwrap_or("")
            .to_string(),
        exe,
        zip,
    })
}

fn agent() -> ureq::Agent {
    let mut builder = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(60))
        .user_agent(concat!("HyperliquidTerminal/", env!("CARGO_PKG_VERSION")));
    if let Ok(connector) = native_tls::TlsConnector::new() {
        builder = builder.tls_connector(std::sync::Arc::new(connector));
    }
    if let Ok(proxy_url) =
        std::env::var("HTTPS_PROXY").or_else(|_| std::env::var("https_proxy"))
    {
        if let Ok(proxy) = ureq::Proxy::new(&proxy_url) {
            builder = builder.proxy(proxy);
        }
    }
    builder.build()
}

/// Blocking latest-release check; call from a worker thread.
pub fn check_latest() -> Result<Release, String> {
    let resp = agent()
        .get(LATEST_URL)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(404, _) => {
                "no public release found (repo private or no release yet)".to_string()
            }
            other => other.to_string(),
        })?;
    let v: Value = resp.into_json().map_err(|e| format!("bad json: {e}"))?;
    parse_release(&v)
}


/// Minimal SHA-256 (FIPS 180-4), self-written so the digest gate
/// needs no new dependency. Streaming: feed chunks with
/// `update`, read the hex digest with `finalize_hex`.
pub struct Sha256 {
    state: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_len: u64,
}

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f,
    0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
    0xc67178f2,
];

impl Sha256 {
    pub fn new() -> Self {
        Sha256 {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
                0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
            ],
            buf: [0u8; 64],
            buf_len: 0,
            total_len: 0,
        }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.total_len = self.total_len.wrapping_add(data.len() as u64);
        if self.buf_len > 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let block = self.buf;
                self.compress(&block);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[..64]);
            self.compress(&block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4], block[i * 4 + 1], block[i * 4 + 2], block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h) = (
            self.state[0], self.state[1], self.state[2], self.state[3],
            self.state[4], self.state[5], self.state[6], self.state[7],
        );
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g; g = f; f = e;
            e = d.wrapping_add(t1);
            d = c; c = b; b = a;
            a = t1.wrapping_add(t2);
        }
        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
        self.state[4] = self.state[4].wrapping_add(e);
        self.state[5] = self.state[5].wrapping_add(f);
        self.state[6] = self.state[6].wrapping_add(g);
        self.state[7] = self.state[7].wrapping_add(h);
    }

    pub fn finalize_hex(mut self) -> String {
        let bit_len = self.total_len.wrapping_mul(8);
        self.update(&[0x80]);
        while self.buf_len != 56 {
            self.update(&[0]);
        }
        // Length block: feed manually so total_len is not polluted.
        self.buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let block = self.buf;
        self.compress(&block);
        self.state.iter().map(|v| format!("{v:08x}")).collect()
    }
}

/// One-shot SHA-256 hex of `data` (tests / small inputs).
pub fn sha256_hex(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize_hex()
}

/// Normalise a GitHub asset digest (`sha256:<64 hex>`) to the
/// bare lowercase hex. Anything else is malformed.
pub fn parse_sha256_digest(digest: &str) -> Option<String> {
    let hex = digest.trim().strip_prefix("sha256:")?.trim().to_ascii_lowercase();
    if hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(hex)
    } else {
        None
    }
}

/// True only when this asset may replace the running exe: it is
/// an exe AND carries a well-formed sha256 digest to verify
/// against (2.10.42). No digest -> manual install, never
/// self-replace.
pub fn self_replaceable(asset: &Asset) -> bool {
    asset.name.to_ascii_lowercase().ends_with(".exe")
        && asset.digest.as_deref().and_then(parse_sha256_digest).is_some()
}

/// Verify a downloaded file's hex digest against the asset's
/// GitHub digest. Ok when there is no digest (manual-install
/// path verifies nothing and replaces nothing); Err on a
/// malformed digest or any mismatch.
pub fn verify_digest(asset: &Asset, got_hex: &str) -> Result<(), String> {
    match &asset.digest {
        None => Ok(()),
        Some(d) => match parse_sha256_digest(d) {
            Some(want) if want == got_hex.to_ascii_lowercase() => Ok(()),
            Some(want) => Err(format!(
                "sha256 digest mismatch: got {got_hex}, want {want} -- download discarded, not installed"
            )),
            None => Err(format!(
                "malformed sha256 digest from GitHub ({d}) -- download discarded, not installed"
            )),
        },
    }
}

/// Open the folder containing `path` for manual install
/// (2.10.42 no-digest path). Best effort, never blocks.
pub fn open_folder(path: &Path) {
    let dir = if path.is_dir() {
        path.to_path_buf()
    } else {
        path.parent().map(|d| d.to_path_buf()).unwrap_or_else(|| PathBuf::from("."))
    };
    #[cfg(windows)]
    {
        // /select highlights the downloaded file in Explorer.
        let _ = std::process::Command::new("explorer")
            .arg(format!("/select,{}", path.display()))
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(&dir).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
    }
}

/// Download `asset` to `dest`, reporting (done,total) bytes.
/// Verifies size, the MZ header for exe assets, and -- when the
/// GitHub asset carries one -- the sha256 digest (2.10.42).
/// Any failure deletes the partial file; nothing is staged.
pub fn download(
    asset: &Asset,
    dest: &Path,
    mut progress: impl FnMut(u64, u64),
) -> Result<(), String> {
    let resp = agent()
        .get(&asset.url)
        .call()
        .map_err(|e| e.to_string())?;
    let total = resp
        .header("Content-Length")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(asset.size);
    let mut reader = resp.into_reader();
    let tmp = dest.with_extension("part");
    let mut file = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
    let mut buf = [0u8; 64 * 1024];
    let mut done: u64 = 0;
    let mut head = [0u8; 2];
    let mut hasher = Sha256::new();
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        if done == 0 && n >= 2 {
            head = [buf[0], buf[1]];
        }
        hasher.update(&buf[..n]);
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        progress(done, total);
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);
    if asset.size > 0 && done != asset.size {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("size mismatch: got {done}, want {}", asset.size));
    }
    if asset.name.to_ascii_lowercase().ends_with(".exe") && head != *b"MZ" {
        let _ = std::fs::remove_file(&tmp);
        return Err("downloaded file is not a Windows exe (no MZ header)".into());
    }
    if let Err(e) = verify_digest(asset, &hasher.finalize_hex()) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    std::fs::rename(&tmp, dest).map_err(|e| e.to_string())
}

/// Path of the running executable.
pub fn current_exe() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|e| e.to_string())
}

/// Where a downloaded replacement exe waits before install.
pub fn staged_exe_path() -> Result<PathBuf, String> {
    let exe = current_exe()?;
    let dir = exe.parent().ok_or("exe has no parent dir")?;
    Ok(dir.join("HyperliquidTerminal.new.exe"))
}

fn old_exe_path(exe: &Path) -> PathBuf {
    exe.with_file_name("HyperliquidTerminal.old.exe")
}

/// Delete a leftover .old exe from a previous update (best effort;
/// it may still be locked for a moment after restart).
pub fn cleanup_old() {
    if let Ok(exe) = current_exe() {
        let _ = std::fs::remove_file(old_exe_path(&exe));
    }
}

/// Install a staged exe over the running one and spawn it.
/// Caller must exit right after Ok. On failure the original exe
/// is restored when possible.
pub fn install_and_restart(staged: &Path) -> Result<(), String> {
    let exe = current_exe()?;
    let old = old_exe_path(&exe);
    let _ = std::fs::remove_file(&old);
    // Windows allows renaming a running exe, not overwriting it.
    std::fs::rename(&exe, &old)
        .map_err(|e| format!("cannot move current exe aside: {e}"))?;
    if let Err(e) = std::fs::rename(staged, &exe) {
        let _ = std::fs::rename(&old, &exe); // roll back
        return Err(format!("cannot move new exe into place: {e}"));
    }
    std::process::Command::new(&exe)
        .spawn()
        .map_err(|e| format!("new exe installed but failed to start: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn version_compare() {
        assert!(is_newer("v2.9.19", "2.9.18"));
        assert!(is_newer("2.10.0", "2.9.99"));
        assert!(!is_newer("v2.9.18", "2.9.18"));
        assert!(!is_newer("2.9.17", "2.9.18"));
        assert!(!is_newer("nightly", "2.9.18"));
        assert_eq!(parse_version("v2.9.19"), Some(vec![2, 9, 19]));
        assert_eq!(parse_version("v2.9"), Some(vec![2, 9]));
        assert_eq!(parse_version(""), None);
    }

    #[test]
    fn release_asset_pick() {
        let v = json!({
            "tag_name": "v2.9.19",
            "html_url": "https://github.com/Kailamgor/Hyperliquid-Terminal/releases/tag/v2.9.19",
            "assets": [
                {"name": "HyperliquidTerminal-Rust-2.9.19-Win11.zip",
                 "browser_download_url": "https://example.com/a.zip", "size": 8000000},
                {"name": "HyperliquidTerminal.exe",
                 "browser_download_url": "https://example.com/a.exe", "size": 19000000,
                 "digest": "sha256:abc"}
            ]
        });
        let r = parse_release(&v).unwrap();
        assert_eq!(r.version, "2.9.19");
        assert_eq!(r.exe.unwrap().name, "HyperliquidTerminal.exe");
        assert_eq!(r.zip.unwrap().size, 8000000);
        assert!(parse_release(&json!({"tag_name": "nightly"})).is_err());
    }

    #[test]
    fn version_button_labels_fit_sidebar() {
        // 2.9.38: every state, both languages, must be a short
        // label that fits the 148px text width of the sidebar
        // version button (the GUI auto-shrinks 12.5 -> 10pt and
        // wraps beyond that, but the face text itself must not
        // be the old overflowing sentences). Cap the character
        // count well below the old longest (48 chars EN Failed)
        // and pin the exact short forms.
        use VersionButtonState::*;
        let states = [
            Idle, Checking, UpToDate, Available("2.9.38"),
            Downloading("2.9.38", 100.0), ReadyToRestart("2.9.38"),
            ZipDownloaded, Failed,
        ];
        for zh in [true, false] {
            for s in states {
                let label = version_button_label(zh, "2.9.37", s);
                assert!(
                    label.chars().count() <= 28,
                    "label too long for sidebar: {label:?}"
                );
                assert!(!version_button_tooltip(zh, "2.9.37", s).is_empty());
            }
        }
        assert_eq!(
            version_button_label(false, "2.9.37", ReadyToRestart("2.9.38")),
            "↻ Restart to update v2.9.38"
        );
        assert_eq!(
            version_button_label(false, "2.9.37", Failed),
            "v2.9.37 · Failed — retry"
        );
        assert_eq!(
            version_button_label(false, "2.9.37", ZipDownloaded),
            "Downloaded — manual"
        );
        assert_eq!(
            version_button_label(false, "2.9.37", Checking),
            "v2.9.37 · Checking…"
        );
        // Full wording survives in the tooltip.
        assert_eq!(
            version_button_tooltip(false, "2.9.37", ReadyToRestart("2.9.38")),
            "↻ Restart to update to v2.9.38"
        );
        assert_eq!(
            version_button_tooltip(false, "2.9.37", Failed),
            "v2.9.37 · Update check failed — hold to retry"
        );
    }
    #[test]
    fn sha256_known_vectors() {
        assert_eq!(sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        // 56-byte padding boundary + streaming in odd chunks.
        let data = vec![b'a'; 1_000_000];
        let mut h = Sha256::new();
        for c in data.chunks(65_537) { h.update(c); }
        assert_eq!(h.finalize_hex(),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
    }

    #[test]
    fn digest_gate_blocks_mismatch_and_no_digest_self_replace() {
        let good = sha256_hex(b"MZpayload");
        let exe = Asset { name: "HyperliquidTerminal.exe".into(), url: "u".into(),
            size: 9, digest: Some(format!("sha256:{good}")) };
        assert!(self_replaceable(&exe));
        assert!(verify_digest(&exe, &good).is_ok());
        assert!(verify_digest(&exe, &sha256_hex(b"MZtampered")).is_err());
        // No digest: never self-replace; verify is a no-op because
        // the manual path installs nothing.
        let bare = Asset { digest: None, ..exe.clone() };
        assert!(!self_replaceable(&bare));
        assert!(verify_digest(&bare, &good).is_ok());
        // Malformed digest: not self-replaceable and verify fails.
        let bad = Asset { digest: Some("sha256:abc".into()), ..exe.clone() };
        assert!(!self_replaceable(&bad));
        assert!(verify_digest(&bad, &good).is_err());
        // Zip with digest verifies but never self-replaces.
        let zip = Asset { name: "a.zip".into(), ..exe };
        assert!(!self_replaceable(&zip));
        assert!(verify_digest(&zip, &good).is_ok());
    }
}
