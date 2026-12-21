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
            if zh { "已下載 zip，解壓更新".to_string() }
            else { "Zip downloaded — unzip".to_string() }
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
            if zh { format!("v{cur} · 撳一下檢查更新") }
            else { format!("v{cur} · Click to check for updates") }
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
            if zh { "已下載 zip，解壓更新".to_string() }
            else { "Zip downloaded — unzip to update".to_string() }
        }
        VersionButtonState::Failed => {
            if zh { format!("v{cur} · 更新檢查失敗，撳一下重試") }
            else { format!("v{cur} · Update check failed — click to retry") }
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

/// Download `asset` to `dest`, reporting (done,total) bytes.
/// Verifies size and, for exe assets, the MZ header.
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
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        if done == 0 && n >= 2 {
            head = [buf[0], buf[1]];
        }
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
            "Zip downloaded — unzip"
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
            "v2.9.37 · Update check failed — click to retry"
        );
    }
}
