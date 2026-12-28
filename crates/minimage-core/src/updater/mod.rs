use std::cmp::Ordering;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::ai::models::sha256_file;
use crate::app_data_dir;

/// Official CDN-backed GitHub Releases manifest URL (bypasses GitHub API 60 req/hr rate limit).
pub const DEFAULT_MANIFEST_URL: &str =
    "https://github.com/pqminh-4/MinImage/releases/latest/download/latest.json";

/// Strictly pinned repository Releases prefix on `github.com` (lowercase).
const OFFICIAL_GITHUB_RELEASES_PREFIX: &str = "/pqminh-4/minimage/releases/";

/// Optional compile-time pinned Ed25519 verifying key (64 hex chars = 32 bytes).
/// Provision via `MINIMAGE_UPDATE_PUBKEY` env var at build time (set by GitHub Actions release workflow).
pub const COMPILED_UPDATE_PUBLIC_KEY_HEX: Option<&str> = option_env!("MINIMAGE_UPDATE_PUBKEY");

/// Domain separation prefix for canonical Ed25519 signing of `latest.json`.
const MANIFEST_SIGNING_DOMAIN: &[u8] = b"MinImage-Update-Manifest-v1\n";

/// Minimum interval between automatic background update checks (12 hours).
pub const AUTO_CHECK_INTERVAL_SECS: i64 = 12 * 3600;

/// Safety cap for downloaded installer binary (512 MB).
const MAX_INSTALLER_BYTES: u64 = 512 * 1024 * 1024;

/// Official GitHub Releases signed CDN redirect hosts (never accepted as unredirected primary URLs
/// unless explicitly redirected from `github.com/pqminh-4/MinImage/releases/`).
const TRUSTED_RELEASE_CDN_HOSTS: &[&str] = &[
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "github-releases.githubusercontent.com",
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
    /// Detached Ed25519 signature (128 hex chars = 64 bytes) over canonical manifest fields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature_ed25519: Option<String>,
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

/// Resolves the active pinned Ed25519 public key (64 hex chars) for verifying `latest.json`.
/// Runtime `MINIMAGE_UPDATE_PUBKEY` override is honored ONLY alongside `MINIMAGE_UPDATE_URL` (local QA).
pub fn active_update_public_key_hex() -> Option<String> {
    let (_, is_custom_url) = active_manifest_url();
    if is_custom_url {
        if let Ok(k) = std::env::var("MINIMAGE_UPDATE_PUBKEY") {
            let trimmed = k.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    COMPILED_UPDATE_PUBLIC_KEY_HEX
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

// ── Security Validators & Ed25519 Manifest Signing ──────────────────────────

fn is_official_github_releases_url(parsed: &reqwest::Url) -> bool {
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    if !host.eq_ignore_ascii_case("github.com") {
        return false;
    }
    let lower_path = parsed.path().to_ascii_lowercase();
    if lower_path.contains("..") || lower_path.contains("%2e") || lower_path.contains('\\') {
        return false;
    }
    lower_path.starts_with(OFFICIAL_GITHUB_RELEASES_PREFIX)
}

/// Validates an initial manifest, release page, or installer asset URL:
/// strictly requires `https://github.com/pqminh-4/MinImage/releases/...` (no arbitrary repos,
/// no `raw.githubusercontent.com`, no untrusted hosts).
/// Localhost HTTP (`127.0.0.1` / `localhost`) is permitted strictly when `allow_local_http` is set.
pub fn validate_update_url(raw_url: &str, allow_local_http: bool) -> Result<reqwest::Url, String> {
    validate_update_url_inner(raw_url, allow_local_http, false)
}

/// Validates an HTTP redirect target during manifest/installer fetch:
/// allows `github.com/pqminh-4/MinImage/releases/...` AND GitHub's official signed CDN hosts.
fn validate_redirect_url(raw_url: &str, allow_local_http: bool) -> Result<reqwest::Url, String> {
    validate_update_url_inner(raw_url, allow_local_http, true)
}

fn validate_update_url_inner(
    raw_url: &str,
    allow_local_http: bool,
    allow_release_cdn: bool,
) -> Result<reqwest::Url, String> {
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

    if is_official_github_releases_url(&parsed) {
        return Ok(parsed);
    }

    if allow_release_cdn
        && TRUSTED_RELEASE_CDN_HOSTS
            .iter()
            .any(|allowed| *allowed == host)
    {
        return Ok(parsed);
    }

    Err(format!(
        "Blocked untrusted update URL '{raw_url}' (must be under https://github.com/pqminh-4/MinImage/releases/)"
    ))
}

fn decode_hex_fixed<const N: usize>(hex: &str, label: &str) -> Result<[u8; N], String> {
    let clean = hex.trim();
    if clean.len() != N * 2 {
        return Err(format!(
            "Invalid {label} length: expected {} hex chars, got {}",
            N * 2,
            clean.len()
        ));
    }
    let mut out = [0u8; N];
    let bytes = clean.as_bytes();
    for i in 0..N {
        let hi = hex_nibble(bytes[i * 2])
            .ok_or_else(|| format!("Invalid hex character in {label}"))?;
        let lo = hex_nibble(bytes[i * 2 + 1])
            .ok_or_else(|| format!("Invalid hex character in {label}"))?;
        out[i] = (hi << 4) | lo;
    }
    Ok(out)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Builds the exact domain-separated canonical byte buffer signed by Ed25519 for `latest.json`.
pub fn canonical_manifest_signing_bytes(info: &UpdateReleaseInfo) -> Vec<u8> {
    let mut buf = Vec::with_capacity(512);
    buf.extend_from_slice(MANIFEST_SIGNING_DOMAIN);

    let push_str = |b: &mut Vec<u8>, s: &str| {
        b.extend_from_slice(&(s.len() as u32).to_le_bytes());
        b.extend_from_slice(s.as_bytes());
    };

    push_str(&mut buf, info.version.trim());
    push_str(&mut buf, info.published_at.trim());
    push_str(
        &mut buf,
        info.min_supported_version.as_deref().unwrap_or("").trim(),
    );
    push_str(&mut buf, &info.notes_vi);
    push_str(&mut buf, &info.notes_en);
    push_str(&mut buf, info.release_page_url.trim());
    push_str(&mut buf, info.windows_x64.url.trim());
    push_str(&mut buf, &info.windows_x64.sha256.trim().to_ascii_lowercase());
    buf.extend_from_slice(&info.windows_x64.size_bytes.to_le_bytes());
    push_str(&mut buf, info.windows_x64.file_name.trim());
    buf
}

/// Signs an [`UpdateReleaseInfo`] manifest with a 32-byte hex Ed25519 secret seed.
pub fn sign_manifest_ed25519(
    info: &UpdateReleaseInfo,
    secret_key_hex: &str,
) -> Result<String, String> {
    let seed = decode_hex_fixed::<32>(secret_key_hex, "Ed25519 secret key")?;
    let signing_key = SigningKey::from_bytes(&seed);
    let msg = canonical_manifest_signing_bytes(info);
    let sig: Signature = signing_key.sign(&msg);
    Ok(format_digest_hex(&sig.to_bytes()))
}

/// Strictly verifies `info.signature_ed25519` against a 32-byte hex Ed25519 public key.
pub fn verify_manifest_signature(
    info: &UpdateReleaseInfo,
    public_key_hex: &str,
) -> Result<(), String> {
    let pk_bytes = decode_hex_fixed::<32>(public_key_hex, "Ed25519 public key")?;
    let verifying_key = VerifyingKey::from_bytes(&pk_bytes)
        .map_err(|e| format!("Invalid Ed25519 verifying key: {e}"))?;

    let sig_hex = info
        .signature_ed25519
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Update manifest is missing required Ed25519 signature".to_string())?;
    let sig_bytes = decode_hex_fixed::<64>(sig_hex, "Ed25519 manifest signature")?;
    let signature = Signature::from_bytes(&sig_bytes);

    let msg = canonical_manifest_signing_bytes(info);
    verifying_key
        .verify_strict(&msg, &signature)
        .map_err(|_| "Update manifest Ed25519 signature verification failed (tampered or untrusted)".to_string())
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
        if let Err(err) = validate_redirect_url(attempt.url().as_str(), allow_local_http) {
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

    let pubkey = active_update_public_key_hex();
    evaluate_manifest_json_with_key(current_version, &body, allow_local_http, pubkey.as_deref())
}

pub fn evaluate_manifest_json(
    current_version: &str,
    manifest_json: &str,
    allow_local_http: bool,
) -> Result<UpdateCheckOutcome, String> {
    let pubkey = active_update_public_key_hex();
    evaluate_manifest_json_with_key(
        current_version,
        manifest_json,
        allow_local_http,
        pubkey.as_deref(),
    )
}

pub fn evaluate_manifest_json_with_key(
    current_version: &str,
    manifest_json: &str,
    allow_local_http: bool,
    required_pubkey_hex: Option<&str>,
) -> Result<UpdateCheckOutcome, String> {
    let info: UpdateReleaseInfo = serde_json::from_str(manifest_json)
        .map_err(|e| format!("Invalid update manifest JSON: {e}"))?;

    let current_sv = SemVer::parse(current_version)?;
    let remote_sv = SemVer::parse(&info.version)?;

    // Validate installer payload metadata & release page URL eagerly
    let _ = validate_update_url(&info.windows_x64.url, allow_local_http)?;
    if !info.release_page_url.trim().is_empty() {
        let _ = validate_update_url(&info.release_page_url, allow_local_http)?;
    }
    let _ = validate_installer_filename(&info.windows_x64.file_name)?;
    let _ = validate_sha256_hex(&info.windows_x64.sha256)?;

    // Fail-closed Ed25519 manifest signature verification whenever a pinned public key is configured
    if let Some(pubkey) = required_pubkey_hex {
        verify_manifest_signature(&info, pubkey)?;
    } else if let Some(sig) = info
        .signature_ed25519
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        // Even in unsigned dev mode, reject syntactically malformed signature fields
        let _ = decode_hex_fixed::<64>(sig, "Ed25519 manifest signature")?;
    }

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
            "https://github.com/pqminh-4/MinImage/releases/download/v2.3.0/MinImage_2.3.0_x64-setup.exe",
            false
        )
        .is_ok());
        // CDN hosts are allowed ONLY on verified HTTP redirects, never as primary manifest/asset URLs
        assert!(validate_update_url(
            "https://objects.githubusercontent.com/github-production-release-asset/foo.exe",
            false
        )
        .is_err());
        assert!(validate_redirect_url(
            "https://objects.githubusercontent.com/github-production-release-asset/foo.exe",
            false
        )
        .is_ok());
        // Block other GitHub repos, raw.githubusercontent.com, path traversal, insecure HTTP, untrusted hosts
        assert!(validate_update_url(
            "https://github.com/other-user/MinImage/releases/latest/download/latest.json",
            false
        )
        .is_err());
        assert!(validate_update_url(
            "https://github.com/pqminh-4/MinImage/releases/../../evil/repo/releases/latest.json",
            false
        )
        .is_err());
        assert!(validate_update_url(
            "https://raw.githubusercontent.com/pqminh-4/MinImage/main/latest.json",
            false
        )
        .is_err());
        assert!(validate_redirect_url(
            "https://raw.githubusercontent.com/pqminh-4/MinImage/main/latest.json",
            false
        )
        .is_err());
        assert!(validate_update_url("http://github.com/pqminh-4/MinImage/releases/latest.json", false).is_err());
        assert!(validate_update_url("https://evil.example.com/MinImage_setup.exe", false).is_err());
        assert!(validate_update_url("https://github.com.evil.org/pqminh-4/MinImage/releases/latest.json", false).is_err());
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
    fn test_ed25519_manifest_signature_verify_and_tamper_rejection() {
        let seed_bytes = [0x42u8; 32];
        let signing_key = SigningKey::from_bytes(&seed_bytes);
        let secret_hex = format_digest_hex(&seed_bytes);
        let pubkey_hex = format_digest_hex(&signing_key.verifying_key().to_bytes());

        let mut info = UpdateReleaseInfo {
            version: "2.4.0".to_string(),
            published_at: "2026-12-28T10:00:00Z".to_string(),
            min_supported_version: Some("2.0.0".to_string()),
            notes_vi: "- Bảo mật OTA Ed25519".to_string(),
            notes_en: "- Ed25519 OTA manifest verification".to_string(),
            release_page_url: "https://github.com/pqminh-4/MinImage/releases/tag/v2.4.0".to_string(),
            windows_x64: WindowsInstallerAsset {
                url: "https://github.com/pqminh-4/MinImage/releases/download/v2.4.0/MinImage_2.4.0_x64-setup.exe".to_string(),
                sha256: "c".repeat(64),
                size_bytes: 24_500_000,
                file_name: "MinImage_2.4.0_x64-setup.exe".to_string(),
            },
            signature_ed25519: None,
        };

        // 1. Unsigned manifest MUST be rejected when a verifying key is active
        let unsigned_json = serde_json::to_string(&info).unwrap();
        assert!(evaluate_manifest_json_with_key("2.2.2", &unsigned_json, false, Some(&pubkey_hex)).is_err());

        // 2. Signed manifest MUST verify cleanly
        let sig_hex = sign_manifest_ed25519(&info, &secret_hex).unwrap();
        info.signature_ed25519 = Some(sig_hex);
        let signed_json = serde_json::to_string(&info).unwrap();
        match evaluate_manifest_json_with_key("2.2.2", &signed_json, false, Some(&pubkey_hex)).unwrap() {
            UpdateCheckOutcome::Available(parsed) => assert_eq!(parsed.version, "2.4.0"),
            _ => panic!("Expected Available outcome for signed manifest"),
        }

        // 3. Tampering ANY field (e.g. sha256 or notes) MUST fail signature verification
        let mut tampered = info.clone();
        tampered.windows_x64.sha256 = "d".repeat(64);
        let tampered_json = serde_json::to_string(&tampered).unwrap();
        assert!(evaluate_manifest_json_with_key("2.2.2", &tampered_json, false, Some(&pubkey_hex)).is_err());

        // 4. Wrong public key MUST fail verification
        let wrong_pk = format_digest_hex(&SigningKey::from_bytes(&[0x99u8; 32]).verifying_key().to_bytes());
        assert!(evaluate_manifest_json_with_key("2.2.2", &signed_json, false, Some(&wrong_pk)).is_err());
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
            signature_ed25519: None,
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
