use std::cmp::Ordering;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::ai::models::sha256_file;
use crate::app_data_dir;

/// Official CDN-backed GitHub Releases manifest URL (bypasses GitHub API 60 req/hr rate limit).
pub const DEFAULT_MANIFEST_URL: &str =
    "https://github.com/pqminh-4/MinImage/releases/latest/download/latest.json";

/// Minimum interval between automatic background update checks (12 hours).
pub const AUTO_CHECK_INTERVAL_SECS: i64 = 12 * 3600;

/// Safety cap for downloaded installer binary (512 MB).
const MAX_INSTALLER_BYTES: u64 = 512 * 1024 * 1024;

/// Strictly trusted GitHub Releases HTTPS hosts for manifest & installer downloads (and redirects).
const TRUSTED_GITHUB_HOSTS: &[&str] = &[
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "github-releases.githubusercontent.com",
    "raw.githubusercontent.com",
];

// ── Public Data Types ───────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre: Option<String>,
}

impl SemVer {
    pub fn parse(raw: &str) -> Result<Self, String> {
        let trimmed = raw.trim();
        let no_prefix = trimmed
            .strip_prefix('v')
            .or_else(|| trimmed.strip_prefix('V'))
            .unwrap_or(trimmed);
        // Strip optional +build metadata
        let no_build = no_prefix.split('+').next().unwrap_or(no_prefix);
        let (core, pre) = match no_build.split_once('-') {
            Some((c, p)) if !p.is_empty() => (c, Some(p.to_string())),
            Some((c, _)) => (c, None),
            None => (no_build, None),
        };

        let mut parts = core.split('.');
        let major = parts
            .next()
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or_else(|| format!("Invalid SemVer major in '{raw}'"))?;
        let minor = parts
            .next()
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or_else(|| format!("Invalid SemVer minor in '{raw}'"))?;
        let patch = parts
            .next()
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or_else(|| format!("Invalid SemVer patch in '{raw}'"))?;
        if parts.next().is_some() {
            return Err(format!("Too many SemVer components in '{raw}'"));
        }

        Ok(Self {
            major,
            minor,
            patch,
            pre,
        })
    }
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        self.major
            .cmp(&other.major)
            .then_with(|| self.minor.cmp(&other.minor))
            .then_with(|| self.patch.cmp(&other.patch))
            .then_with(|| match (&self.pre, &other.pre) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater, // Stable > prerelease
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => compare_prerelease(a, b),
            })
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn compare_prerelease(a: &str, b: &str) -> Ordering {
    let mut ia = a.split('.');
    let mut ib = b.split('.');
    loop {
        match (ia.next(), ib.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(sa), Some(sb)) => {
                let ord = match (sa.parse::<u64>(), sb.parse::<u64>()) {
                    (Ok(na), Ok(nb)) => na.cmp(&nb),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => sa.cmp(sb),
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowsInstallerAsset {
    pub url: String,
    pub sha256: String,
    pub size_bytes: u64,
    pub file_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateReleaseInfo {
    pub version: String,
    #[serde(default)]
    pub published_at: String,
    #[serde(default)]
    pub min_supported_version: Option<String>,
    #[serde(default)]
    pub notes_vi: String,
    #[serde(default)]
    pub notes_en: String,
    #[serde(default)]
    pub release_page_url: String,
    pub windows_x64: WindowsInstallerAsset,
}

#[derive(Debug, Clone)]
pub enum UpdateCheckOutcome {
    UpToDate { current: String, latest: String },
    Available(UpdateReleaseInfo),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDownloadProgress {
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: f32,
    pub speed_bps: f64,
    /// "downloading" | "verifying" | "ready" | "cancelled" | "error"
    pub status: String,
}

// ── Paths & Environment Override ────────────────────────────────────────────

pub fn updates_dir() -> PathBuf {
    app_data_dir().join("updates")
}

pub fn relaunch_state_path() -> PathBuf {
    app_data_dir().join("update_relaunch.txt")
}

/// Resolves active manifest URL (`MINIMAGE_UPDATE_URL` env override or official GitHub Releases).
pub fn active_manifest_url() -> (String, bool) {
    if let Ok(custom) = std::env::var("MINIMAGE_UPDATE_URL") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return (trimmed.to_string(), true);
        }
    }
    (DEFAULT_MANIFEST_URL.to_string(), false)
}

pub fn is_auto_check_due(last_check_unix: i64, now_unix: i64) -> bool {
    if last_check_unix <= 0 {
        return true;
    }
    now_unix.saturating_sub(last_check_unix) >= AUTO_CHECK_INTERVAL_SECS
}

// ── Security Validators ─────────────────────────────────────────────────────

/// Validates that an update manifest or installer URL uses HTTPS on a trusted GitHub Releases host.
/// Localhost HTTP (`127.0.0.1` / `localhost`) is permitted strictly when `allow_local_http` is set
/// (unit tests or explicit `MINIMAGE_UPDATE_URL` local QA override).
pub fn validate_update_url(raw_url: &str, allow_local_http: bool) -> Result<reqwest::Url, String> {
    let parsed =
        reqwest::Url::parse(raw_url).map_err(|e| format!("Invalid update URL '{raw_url}': {e}"))?;
    let scheme = parsed.scheme();
    let host = parsed
        .host_str()
        .ok_or_else(|| format!("Update URL missing host: '{raw_url}'"))?
        .to_ascii_lowercase();

    if allow_local_http
        && (scheme == "http" || scheme == "https")
        && (host == "127.0.0.1" || host == "localhost")
    {
        return Ok(parsed);
    }

    if scheme != "https" {
        return Err(format!(
            "Blocked insecure update URL scheme '{scheme}' (HTTPS required)"
        ));
    }

    if !TRUSTED_GITHUB_HOSTS.iter().any(|allowed| *allowed == host) {
        return Err(format!(
            "Blocked untrusted update host '{host}' (expected GitHub Releases CDN)"
        ));
    }

    Ok(parsed)
}

/// Ensures installer filename is a plain `.exe` basename with zero path traversal risk.
pub fn validate_installer_filename(file_name: &str) -> Result<String, String> {
    let trimmed = file_name.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || trimmed.contains(':')
        || trimmed.contains('\0')
    {
        return Err(format!("Unsafe installer file name: '{file_name}'"));
    }
    if !trimmed.to_ascii_lowercase().ends_with(".exe") {
        return Err(format!(
            "Installer file name must end with .exe: '{file_name}'"
        ));
    }
    Ok(trimmed.to_string())
}

pub fn validate_sha256_hex(hash: &str) -> Result<String, String> {
    let clean = hash.trim().to_ascii_lowercase();
    if clean.len() != 64 || !clean.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Invalid SHA-256 digest in update manifest (expected 64 hex chars)".to_string());
    }
    Ok(clean)
}

fn format_digest_hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

fn build_secure_client(allow_local_http: bool, total_timeout: Option<Duration>) -> Result<reqwest::Client, String> {
    let redirect_policy = reqwest::redirect::Policy::custom(move |attempt| {
        if attempt.previous().len() >= 8 {
            return attempt.error("Too many update redirects");
        }
        if let Err(err) = validate_update_url(attempt.url().as_str(), allow_local_http) {
            return attempt.error(err);
        }
        attempt.follow()
    });

    let mut builder = reqwest::Client::builder()
        .user_agent(format!(
            "MinImage/{} (Windows x64 Updater)",
            env!("CARGO_PKG_VERSION")
        ))
        .connect_timeout(Duration::from_secs(8))
        .redirect(redirect_policy);

    if let Some(t) = total_timeout {
        builder = builder.timeout(t);
    }

    builder
        .build()
        .map_err(|e| format!("Failed initializing HTTPS updater client: {e}"))
}

// ── Check, Download & Verify ────────────────────────────────────────────────

/// Checks the configured manifest URL and compares `remote.version` against `current_version`.
pub async fn check_for_update(current_version: &str) -> Result<UpdateCheckOutcome, String> {
    let (url, is_custom_env) = active_manifest_url();
    check_for_update_from_url(current_version, &url, is_custom_env).await
}

pub async fn check_for_update_from_url(
    current_version: &str,
    manifest_url: &str,
    allow_local_http: bool,
) -> Result<UpdateCheckOutcome, String> {
    let parsed_url = validate_update_url(manifest_url, allow_local_http)?;
    let client = build_secure_client(allow_local_http, Some(Duration::from_secs(15)))?;

    let resp = client
        .get(parsed_url)
        .header(reqwest::header::ACCEPT, "application/json")
        .send()
        .await
        .map_err(|e| format!("Update check request failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Update server returned HTTP {}", resp.status()));
    }

    let body = resp
        .text()
        .await
        .map_err(|e| format!("Failed reading update manifest: {e}"))?;

    evaluate_manifest_json(current_version, &body, allow_local_http)
}

pub fn evaluate_manifest_json(
    current_version: &str,
    manifest_json: &str,
    allow_local_http: bool,
) -> Result<UpdateCheckOutcome, String> {
    let info: UpdateReleaseInfo = serde_json::from_str(manifest_json)
        .map_err(|e| format!("Invalid update manifest JSON: {e}"))?;

    let current_sv = SemVer::parse(current_version)?;
    let remote_sv = SemVer::parse(&info.version)?;

    // Validate installer payload metadata eagerly so broken manifests never surface to users
    let _ = validate_update_url(&info.windows_x64.url, allow_local_http)?;
    let _ = validate_installer_filename(&info.windows_x64.file_name)?;
    let _ = validate_sha256_hex(&info.windows_x64.sha256)?;

    if remote_sv > current_sv {
        Ok(UpdateCheckOutcome::Available(info))
    } else {
        Ok(UpdateCheckOutcome::UpToDate {
            current: current_version.to_string(),
            latest: info.version,
        })
    }
}

/// Streams the SFX installer to `%LOCALAPPDATA%\MinImage\updates\<fileName>.part`,
/// verifies exact SHA-256 digest, supports immediate cancellation, and renames atomically.
pub async fn download_installer_with_progress<F>(
    info: &UpdateReleaseInfo,
    dest_dir: &Path,
    allow_local_http: bool,
    cancel_flag: Arc<AtomicBool>,
    on_progress: F,
) -> Result<PathBuf, String>
where
    F: Fn(UpdateDownloadProgress) + Send + Sync,
{
    let parsed_url = validate_update_url(&info.windows_x64.url, allow_local_http)?;
    let safe_name = validate_installer_filename(&info.windows_x64.file_name)?;
    let expected_sha = validate_sha256_hex(&info.windows_x64.sha256)?;

    std::fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Failed creating updates directory: {e}"))?;

    let dest_path = dest_dir.join(&safe_name);
    let part_path = dest_dir.join(format!("{safe_name}.part"));

    // Fast path: reuse previously downloaded & verified installer if SHA-256 matches 100%
    if dest_path.exists() {
        if let Ok(existing_sha) = sha256_file(&dest_path) {
            if existing_sha.eq_ignore_ascii_case(&expected_sha) {
                let sz = std::fs::metadata(&dest_path)
                    .map(|m| m.len())
                    .unwrap_or(info.windows_x64.size_bytes);
                on_progress(UpdateDownloadProgress {
                    downloaded_bytes: sz,
                    total_bytes: sz,
                    percent: 100.0,
                    speed_bps: 0.0,
                    status: "ready".to_string(),
                });
                return Ok(dest_path);
            }
        }
        let _ = std::fs::remove_file(&dest_path);
    }

    if cancel_flag.load(AtomicOrdering::Relaxed) {
        return Err("Cancelled".to_string());
    }

    let client = build_secure_client(allow_local_http, None)?;
    let resp = client
        .get(parsed_url)
        .send()
        .await
        .map_err(|e| format!("Failed connecting to download installer: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!(
            "Installer download failed with HTTP {}",
            resp.status()
        ));
    }

    let total_bytes = resp
        .content_length()
        .filter(|&len| len > 0)
        .unwrap_or(info.windows_x64.size_bytes);

    if total_bytes > MAX_INSTALLER_BYTES {
        return Err("Installer exceeds maximum safety size cap (512 MB)".to_string());
    }

    let mut file = std::fs::File::create(&part_path)
        .map_err(|e| format!("Failed creating temp update file: {e}"))?;
    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let started = Instant::now();
    let mut last_emit = Instant::now() - Duration::from_secs(1);

    let mut stream = resp.bytes_stream();
    while let Some(chunk_res) = stream.next().await {
        if cancel_flag.load(AtomicOrdering::Relaxed) {
            drop(file);
            let _ = std::fs::remove_file(&part_path);
            on_progress(UpdateDownloadProgress {
                downloaded_bytes: downloaded,
                total_bytes,
                percent: 0.0,
                speed_bps: 0.0,
                status: "cancelled".to_string(),
            });
            return Err("Cancelled".to_string());
        }

        let chunk = match chunk_res {
            Ok(c) => c,
            Err(e) => {
                drop(file);
                let _ = std::fs::remove_file(&part_path);
                return Err(format!("Download interrupted: {e}"));
            }
        };

        downloaded = downloaded.saturating_add(chunk.len() as u64);
        if downloaded > MAX_INSTALLER_BYTES {
            drop(file);
            let _ = std::fs::remove_file(&part_path);
            return Err("Downloaded installer exceeded safety size cap".to_string());
        }

        if let Err(e) = file.write_all(&chunk) {
            drop(file);
            let _ = std::fs::remove_file(&part_path);
            return Err(format!("Disk write error during update download: {e}"));
        }
        hasher.update(&chunk);

        if last_emit.elapsed() >= Duration::from_millis(100) || downloaded >= total_bytes {
            last_emit = Instant::now();
            let elapsed = started.elapsed().as_secs_f64().max(0.05);
            let speed_bps = downloaded as f64 / elapsed;
            let percent = if total_bytes > 0 {
                ((downloaded as f64 / total_bytes as f64) * 100.0).min(99.5) as f32
            } else {
                0.0
            };
            on_progress(UpdateDownloadProgress {
                downloaded_bytes: downloaded,
                total_bytes,
                percent,
                speed_bps,
                status: "downloading".to_string(),
            });
        }
    }

    let _ = file.flush();
    drop(file);

    on_progress(UpdateDownloadProgress {
        downloaded_bytes: downloaded,
        total_bytes: total_bytes.max(downloaded),
        percent: 99.8,
        speed_bps: 0.0,
        status: "verifying".to_string(),
    });

    let digest = hasher.finalize();
    let actual_sha = format_digest_hex(&digest);
    if !actual_sha.eq_ignore_ascii_case(&expected_sha) {
        let _ = std::fs::remove_file(&part_path);
        return Err(format!(
            "SHA-256 mismatch! Expected {expected_sha}, got {actual_sha}. Corrupted file removed."
        ));
    }

    if dest_path.exists() {
        let _ = std::fs::remove_file(&dest_path);
    }
    std::fs::rename(&part_path, &dest_path)
        .map_err(|e| format!("Failed finalizing installer file: {e}"))?;

    on_progress(UpdateDownloadProgress {
        downloaded_bytes: downloaded,
        total_bytes: downloaded,
        percent: 100.0,
        speed_bps: 0.0,
        status: "ready".to_string(),
    });

    Ok(dest_path)
}

// ── Silent SFX Execution & Relaunch State ───────────────────────────────────

pub fn save_relaunch_photo(path: &Path) -> Result<(), String> {
    save_relaunch_photo_to(&relaunch_state_path(), path)
}

pub fn save_relaunch_photo_to(state_file: &Path, photo_path: &Path) -> Result<(), String> {
    if let Some(parent) = state_file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let clean = photo_path
        .to_string_lossy()
        .strip_prefix(r"\\?\")
        .unwrap_or(&photo_path.to_string_lossy())
        .to_string();
    std::fs::write(state_file, clean.as_bytes())
        .map_err(|e| format!("Failed saving update relaunch state: {e}"))
}

pub fn consume_relaunch_photo() -> Option<PathBuf> {
    consume_relaunch_photo_from(&relaunch_state_path())
}

pub fn consume_relaunch_photo_from(state_file: &Path) -> Option<PathBuf> {
    let raw = std::fs::read_to_string(state_file).ok()?;
    let _ = std::fs::remove_file(state_file);
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let pb = PathBuf::from(trimmed);
    pb.exists().then_some(pb)
}

pub fn cleanup_stale_installers() {
    cleanup_stale_installers_in(&updates_dir());
}

pub fn cleanup_stale_installers_in(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            let name = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if name.ends_with(".exe") || name.ends_with(".part") {
                let _ = std::fs::remove_file(&p);
            }
        }
    }
}

/// Re-verifies SHA-256 on disk, records active photo for seamless reopen, and spawns the
/// SFX installer silently (`/S /RELAUNCH /D=<current_dir>`) as a detached process.
pub fn launch_silent_installer(
    installer_path: &Path,
    expected_sha256: &str,
    active_photo: Option<&Path>,
) -> Result<(), String> {
    if !installer_path.exists() {
        return Err("Downloaded installer file no longer exists on disk".to_string());
    }
    let expected = validate_sha256_hex(expected_sha256)?;
    let actual = sha256_file(installer_path)?;
    if !actual.eq_ignore_ascii_case(&expected) {
        let _ = std::fs::remove_file(installer_path);
        return Err("Installer SHA-256 verification failed before launch".to_string());
    }

    if let Some(photo) = active_photo {
        let _ = save_relaunch_photo(photo);
    } else {
        let _ = std::fs::remove_file(relaunch_state_path());
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;

        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from(r"."));
        let raw_dir = exe_dir.to_string_lossy();
        let clean_dir = raw_dir.strip_prefix(r"\\?\").unwrap_or(&raw_dir);

        // Trailing `/D=<dir>` MUST be the final unquoted parameter on the command line so paths with spaces parse intact!
        let mut cmd = std::process::Command::new(installer_path);
        cmd.raw_arg(format!("/S /RELAUNCH /D={clean_dir}"))
            .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);

        cmd.spawn()
            .map_err(|e| format!("Failed launching silent SFX updater: {e}"))?;
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = installer_path;
        Err("Silent SFX update installation is only supported on Windows".to_string())
    }
}

/// Opens a verified GitHub release page safely in the user's default browser.
pub fn open_release_page(url: &str) -> Result<(), String> {
    let (_, allow_local) = active_manifest_url();
    let parsed = validate_update_url(url, allow_local)?;

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("cmd")
            .args(["/C", "start", "", parsed.as_str()])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed opening release page: {e}"))?;
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = parsed;
        Err("Opening release page is only supported on Windows".to_string())
    }
}

// ── Unit & Local HTTP Integration Tests ─────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[test]
    fn test_semver_parsing_and_ordering() {
        let v200 = SemVer::parse("2.0.0").unwrap();
        let v200_v = SemVer::parse("v2.0.0").unwrap();
        let v201 = SemVer::parse("2.0.1").unwrap();
        let v210_rc = SemVer::parse("v2.1.0-rc.1").unwrap();
        let v210_rc2 = SemVer::parse("v2.1.0-rc.2").unwrap();
        let v210 = SemVer::parse("2.1.0").unwrap();
        let v300 = SemVer::parse("3.0.0+build42").unwrap();

        assert_eq!(v200, v200_v);
        assert!(v200 < v201);
        assert!(v201 < v210_rc);
        assert!(v210_rc < v210_rc2);
        assert!(v210_rc2 < v210);
        assert!(v210 < v300);

        assert!(SemVer::parse("2.0").is_err());
        assert!(SemVer::parse("not-a-version").is_err());
        assert!(SemVer::parse("2.0.0.1").is_err());
    }

    #[test]
    fn test_url_allowlist_and_filename_security() {
        assert!(validate_update_url(DEFAULT_MANIFEST_URL, false).is_ok());
        assert!(validate_update_url(
            "https://objects.githubusercontent.com/github-production-release-asset/foo.exe",
            false
        )
        .is_ok());
        // Reject insecure HTTP or untrusted hosts
        assert!(validate_update_url("http://github.com/pqminh-4/MinImage/latest.json", false).is_err());
        assert!(validate_update_url("https://evil.example.com/MinImage_setup.exe", false).is_err());
        assert!(validate_update_url("https://github.com.evil.org/latest.json", false).is_err());
        assert!(validate_update_url("http://127.0.0.1:8080/latest.json", false).is_err());
        assert!(validate_update_url("http://127.0.0.1:8080/latest.json", true).is_ok());

        // Reject unsafe filenames
        assert!(validate_installer_filename("MinImage_2.1.0_x64-setup.exe").is_ok());
        assert!(validate_installer_filename("../evil.exe").is_err());
        assert!(validate_installer_filename(r"sub\setup.exe").is_err());
        assert!(validate_installer_filename("MinImage.msi").is_err());
        assert!(validate_installer_filename("").is_err());
    }

    #[test]
    fn test_manifest_parsing_and_update_decision() {
        let sample_sha = "a".repeat(64);
        let json = format!(
            r#"{{
              "version": "2.1.0",
              "publishedAt": "2026-12-20T09:00:00Z",
              "notesVi": "- Hỗ trợ tự động cập nhật",
              "notesEn": "- Added auto-updater",
              "releasePageUrl": "https://github.com/pqminh-4/MinImage/releases/tag/v2.1.0",
              "windowsX64": {{
                "url": "https://github.com/pqminh-4/MinImage/releases/download/v2.1.0/MinImage_2.1.0_x64-setup.exe",
                "sha256": "{sample_sha}",
                "sizeBytes": 23096904,
                "fileName": "MinImage_2.1.0_x64-setup.exe"
              }}
            }}"#
        );

        match evaluate_manifest_json("2.0.0", &json, false).unwrap() {
            UpdateCheckOutcome::Available(info) => {
                assert_eq!(info.version, "2.1.0");
                assert_eq!(info.windows_x64.file_name, "MinImage_2.1.0_x64-setup.exe");
            }
            _ => panic!("Expected Available outcome for 2.0.0 -> 2.1.0"),
        }

        match evaluate_manifest_json("2.1.0", &json, false).unwrap() {
            UpdateCheckOutcome::UpToDate { current, latest } => {
                assert_eq!(current, "2.1.0");
                assert_eq!(latest, "2.1.0");
            }
            _ => panic!("Expected UpToDate outcome when versions match"),
        }

        assert!(is_auto_check_due(0, 1000));
        assert!(!is_auto_check_due(1000, 1000 + 3600));
        assert!(is_auto_check_due(1000, 1000 + AUTO_CHECK_INTERVAL_SECS));
    }

    #[test]
    fn test_relaunch_photo_unicode_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("minimage_upd_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();
        let photo = tmp.join("Đà Lạt 2026 — Ảnh Mẫu.jpg");
        std::fs::write(&photo, b"fake").unwrap();
        let state_file = tmp.join("update_relaunch.txt");

        save_relaunch_photo_to(&state_file, &photo).unwrap();
        assert!(state_file.exists());

        let restored = consume_relaunch_photo_from(&state_file).unwrap();
        assert_eq!(restored, photo);
        assert!(!state_file.exists(), "State file should be deleted after consume");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_streaming_download_sha256_verify_and_tamper_rejection() {
        let payload = vec![0x5Au8; 128 * 1024]; // 128 KB mock installer
        let valid_sha = crate::ai::models::sha256_hex(&payload);
        let bad_sha = "0".repeat(64);

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let payload_srv = payload.clone();

        // Spawn tiny HTTP server serving up to 3 requests (valid, tampered, cancelled)
        let server = tokio::spawn(async move {
            for _ in 0..3 {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                let mut req_buf = [0u8; 1024];
                let _ = socket.read(&mut req_buf).await;
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
                    payload_srv.len()
                );
                let _ = socket.write_all(header.as_bytes()).await;
                let _ = socket.write_all(&payload_srv).await;
                let _ = socket.shutdown().await;
            }
        });

        let tmp_dir = std::env::temp_dir().join(format!("minimage_dl_test_{}", uuid::Uuid::new_v4()));
        let base_info = |sha: String, name: &str| UpdateReleaseInfo {
            version: "2.1.0".to_string(),
            published_at: "2026-12-20T09:00:00Z".to_string(),
            min_supported_version: None,
            notes_vi: String::new(),
            notes_en: String::new(),
            release_page_url: String::new(),
            windows_x64: WindowsInstallerAsset {
                url: format!("http://{addr}/{name}"),
                sha256: sha,
                size_bytes: payload.len() as u64,
                file_name: name.to_string(),
            },
        };

        // Case 1: Valid SHA-256 download succeeds and emits progress
        let seen_ready = Arc::new(AtomicBool::new(false));
        let seen_c = Arc::clone(&seen_ready);
        let ok_path = download_installer_with_progress(
            &base_info(valid_sha.clone(), "MinImage_2.1.0_x64-setup.exe"),
            &tmp_dir,
            true,
            Arc::new(AtomicBool::new(false)),
            move |p| {
                if p.status == "ready" && p.percent >= 100.0 {
                    seen_c.store(true, AtomicOrdering::SeqCst);
                }
            },
        )
        .await
        .expect("Valid SHA-256 download should succeed");
        assert!(ok_path.exists());
        assert!(seen_ready.load(AtomicOrdering::SeqCst));

        // Case 2: Mismatched SHA-256 fails and deletes `.part` cleanly
        let bad_res = download_installer_with_progress(
            &base_info(bad_sha, "MinImage_tampered.exe"),
            &tmp_dir,
            true,
            Arc::new(AtomicBool::new(false)),
            |_| {},
        )
        .await;
        assert!(bad_res.is_err());
        assert!(!tmp_dir.join("MinImage_tampered.exe").exists());
        assert!(!tmp_dir.join("MinImage_tampered.exe.part").exists());

        // Case 3: Cancelled before download aborts cleanly
        let cancel_flag = Arc::new(AtomicBool::new(true));
        let cancel_res = download_installer_with_progress(
            &base_info(valid_sha, "MinImage_cancelled.exe"),
            &tmp_dir,
            true,
            cancel_flag,
            |_| {},
        )
        .await;
        assert!(cancel_res.is_err());
        assert!(!tmp_dir.join("MinImage_cancelled.exe").exists());

        cleanup_stale_installers_in(&tmp_dir);
        assert!(!ok_path.exists());
        server.abort();
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
