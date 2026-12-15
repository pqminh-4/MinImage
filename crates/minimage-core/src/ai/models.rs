use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AiTaskKind {
    RemoveBg,
    SharpenSr,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiModelCatalogItem {
    pub id: String,
    pub name: String,
    pub task: AiTaskKind,
    pub file_name: String,
    pub approx_size_mb: f32,
    pub input_size: u32,
    pub norm_mode: String, // "imagenet" | "isnet" | "unit"
    pub license: String,
    pub description_vi: String,
    pub description_en: String,
    pub urls: Vec<String>,
    /// Official pinned SHA-256 digests (one or more valid official ONNX exports matching `urls`).
    pub expected_sha256: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiModelStatus {
    pub id: String,
    pub name: String,
    pub task: AiTaskKind,
    pub file_name: String,
    pub approx_size_mb: f32,
    pub license: String,
    pub description_vi: String,
    pub description_en: String,
    pub installed: bool,
    pub file_size_bytes: u64,
    pub sha256: Option<String>,
    /// True only when the installed file's SHA-256 matches an official pinned digest in `model_catalog()`.
    pub verified_against_catalog: bool,
    pub local_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiDownloadProgress {
    pub model_id: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: f32,
    pub status: String, // "downloading" | "verifying" | "done" | "cancelled" | "error"
}

pub fn model_catalog() -> Vec<AiModelCatalogItem> {
    vec![
        AiModelCatalogItem {
            id: "bg_u2netp".to_string(),
            name: "U²-Net Lite (Fast Cutout)".to_string(),
            task: AiTaskKind::RemoveBg,
            file_name: "u2netp.onnx".to_string(),
            approx_size_mb: 4.6,
            input_size: 320,
            norm_mode: "imagenet".to_string(),
            license: "Apache-2.0".to_string(),
            description_vi: "Siêu nhẹ (~4.6 MB), tách nền tức thì < 150 ms ngay cả trên CPU."
                .to_string(),
            description_en: "Ultra-light (~4.6 MB), instant cutout < 150 ms even on CPU."
                .to_string(),
            urls: vec![
                "https://github.com/danielgatis/rembg/releases/download/v0.0.0/u2netp.onnx"
                    .to_string(),
                "https://huggingface.co/edgetools/u2netp/resolve/main/u2netp.onnx".to_string(),
            ],
            expected_sha256: vec![
                "309c8469258dda742793dce0ebea8e6dd393174f89934733ecc8b14c76f4ddd8".to_string(),
            ],
        },
        AiModelCatalogItem {
            id: "bg_silueta".to_string(),
            name: "Silueta (Balanced Studio)".to_string(),
            task: AiTaskKind::RemoveBg,
            file_name: "silueta.onnx".to_string(),
            approx_size_mb: 44.2,
            input_size: 320,
            norm_mode: "imagenet".to_string(),
            license: "MIT".to_string(),
            description_vi: "Cân bằng tốc độ và độ sắc nét viền (~44 MB), tối ưu ảnh chân dung & sản phẩm.".to_string(),
            description_en: "Balanced speed and edge fidelity (~44 MB) for portraits & products.".to_string(),
            urls: vec![
                "https://github.com/danielgatis/rembg/releases/download/v0.0.0/silueta.onnx"
                    .to_string(),
            ],
            expected_sha256: vec![
                "75da6c8d2f8096ec743d071951be73b4a8bc7b3e51d9a6625d63644f90ffeedb".to_string(),
            ],
        },
        AiModelCatalogItem {
            id: "bg_isnet".to_string(),
            name: "ISNet General (Pro 1024px)".to_string(),
            task: AiTaskKind::RemoveBg,
            file_name: "isnet-general-use.onnx".to_string(),
            approx_size_mb: 178.6,
            input_size: 1024,
            norm_mode: "isnet".to_string(),
            license: "Apache-2.0".to_string(),
            description_vi: "Độ phân giải 1024px chuẩn studio, giữ chi tiết sợi tóc & kính mịn nhất (khuyên dùng GPU DirectML).".to_string(),
            description_en: "1024px studio-grade matting preserving fine hair & glass edges (best on DirectML GPU).".to_string(),
            urls: vec![
                "https://github.com/danielgatis/rembg/releases/download/v0.0.0/isnet-general-use.onnx"
                    .to_string(),
            ],
            expected_sha256: vec![
                "60920e99c45464f2ba57bee2ad08c919a52bbf852739e96947fbb4358c0d964a".to_string(),
            ],
        },
        AiModelCatalogItem {
            id: "sr_realesrgan_v3".to_string(),
            name: "Real-ESRGAN General x4v3".to_string(),
            task: AiTaskKind::SharpenSr,
            file_name: "realesr-general-x4v3.onnx".to_string(),
            approx_size_mb: 4.9,
            input_size: 256,
            norm_mode: "unit".to_string(),
            license: "BSD-3-Clause".to_string(),
            description_vi: "Model làm nét, khử mờ & nâng phân giải 2x/4x cực gọn (~4.9 MB), xử lý chi tiết tự nhiên.".to_string(),
            description_en: "Compact (~4.9 MB) neural sharpening, deblurring & 2x/4x super-resolution model.".to_string(),
            urls: vec![
                "https://huggingface.co/momoapps/optimix-models/resolve/main/realesr-general-x4v3.onnx".to_string(),
                "https://huggingface.co/Heliosoph/realesrgan-onnx/resolve/main/realesr-general-x4v3.onnx".to_string(),
            ],
            expected_sha256: vec![
                "7b10e80021ec3e0ff35017ae5022791879d93a799b2e201e1010a37510202266".to_string(),
                "09b757accd747d7e423c1d352b3e8f23e77cc5742d04bae958d4eb8082b76fa4".to_string(),
            ],
        },
    ]
}

pub fn find_model_spec(model_id: &str) -> Option<AiModelCatalogItem> {
    model_catalog().into_iter().find(|m| m.id == model_id)
}

pub fn matches_pinned_sha256(spec: &AiModelCatalogItem, sha: &str) -> bool {
    spec.expected_sha256
        .iter()
        .any(|exp| exp.eq_ignore_ascii_case(sha))
}

pub fn model_file_path(models_dir: &Path, spec: &AiModelCatalogItem) -> PathBuf {
    models_dir.join(&spec.file_name)
}

fn manifest_path(models_dir: &Path) -> PathBuf {
    models_dir.join("manifest.json")
}

fn read_manifest(models_dir: &Path) -> HashMap<String, String> {
    let path = manifest_path(models_dir);
    let Ok(raw) = std::fs::read_to_string(path) else {
        return HashMap::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

fn write_manifest(models_dir: &Path, map: &HashMap<String, String>) -> Result<(), String> {
    std::fs::create_dir_all(models_dir).map_err(|e| format!("Failed creating models dir: {e}"))?;
    let json = serde_json::to_string_pretty(map).map_err(|e| e.to_string())?;
    std::fs::write(manifest_path(models_dir), json)
        .map_err(|e| format!("Failed writing AI manifest.json: {e}"))?;
    Ok(())
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Failed reading model file: {e}"))?;
    Ok(sha256_hex(&bytes))
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut s = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

/// Verifies an installed ONNX model file against the stored SHA-256 digest in `manifest.json`.
pub fn verify_model_integrity(models_dir: &Path, model_id: &str) -> Result<PathBuf, String> {
    let spec = find_model_spec(model_id)
        .ok_or_else(|| format!("Unknown AI model id: {model_id}"))?;
    let path = model_file_path(models_dir, &spec);
    if !path.exists() {
        return Err(format!(
            "AI model '{}' is not installed. Open AI Model Manager to download or import a local .onnx file.",
            spec.name
        ));
    }
    let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
    if meta.len() < 100_000 {
        return Err(format!("AI model '{}' appears corrupted or truncated", spec.name));
    }
    let manifest = read_manifest(models_dir);
    if let Some(expected_sha) = manifest.get(&spec.id) {
        let actual = sha256_file(&path)?;
        if !actual.eq_ignore_ascii_case(expected_sha) {
            return Err(format!(
                "SHA-256 mismatch for '{}' (expected {}, got {}). Please re-download or re-import.",
                spec.name, expected_sha, actual
            ));
        }
    }
    Ok(path)
}

pub fn list_model_statuses(models_dir: &Path) -> Vec<AiModelStatus> {
    let manifest = read_manifest(models_dir);
    model_catalog()
        .into_iter()
        .map(|spec| {
            let path = model_file_path(models_dir, &spec);
            let file_size_bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            let installed = file_size_bytes > 100_000;
            let sha256 = if installed {
                manifest.get(&spec.id).cloned()
            } else {
                None
            };
            let verified_against_catalog = sha256
                .as_deref()
                .is_some_and(|s| matches_pinned_sha256(&spec, s));
            AiModelStatus {
                sha256,
                verified_against_catalog,
                local_path: path.to_string_lossy().to_string(),
                id: spec.id,
                name: spec.name,
                task: spec.task,
                file_name: spec.file_name,
                approx_size_mb: spec.approx_size_mb,
                license: spec.license,
                description_vi: spec.description_vi,
                description_en: spec.description_en,
                installed,
                file_size_bytes,
            }
        })
        .collect()
}

/// Imports a local `.onnx` file directly from disk for 100% air-gapped offline usage.
pub fn import_local_model(
    models_dir: &Path,
    model_id: &str,
    source_path: &Path,
) -> Result<AiModelStatus, String> {
    let spec = find_model_spec(model_id)
        .ok_or_else(|| format!("Unknown AI model id: {model_id}"))?;
    if !source_path.exists() {
        return Err("Selected local ONNX file does not exist".to_string());
    }
    let src_len = std::fs::metadata(source_path).map(|m| m.len()).unwrap_or(0);
    if src_len < 100_000 {
        return Err("Selected local ONNX file is too small or invalid".to_string());
    }
    std::fs::create_dir_all(models_dir).map_err(|e| e.to_string())?;
    let dest = model_file_path(models_dir, &spec);
    std::fs::copy(source_path, &dest)
        .map_err(|e| format!("Failed copying local ONNX model: {e}"))?;

    let sha = sha256_file(&dest)?;
    let verified_against_catalog = matches_pinned_sha256(&spec, &sha);
    let mut manifest = read_manifest(models_dir);
    manifest.insert(spec.id.clone(), sha.clone());
    write_manifest(models_dir, &manifest)?;

    let size = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
    Ok(AiModelStatus {
        id: spec.id,
        name: spec.name,
        task: spec.task,
        file_name: spec.file_name,
        approx_size_mb: spec.approx_size_mb,
        license: spec.license,
        description_vi: spec.description_vi,
        description_en: spec.description_en,
        installed: size > 100_000,
        file_size_bytes: size,
        sha256: Some(sha),
        verified_against_catalog,
        local_path: dest.to_string_lossy().to_string(),
    })
}

pub fn delete_installed_model(models_dir: &Path, model_id: &str) -> Result<(), String> {
    let spec = find_model_spec(model_id)
        .ok_or_else(|| format!("Unknown AI model id: {model_id}"))?;
    let path = model_file_path(models_dir, &spec);
    if path.exists() {
        std::fs::remove_file(&path).map_err(|e| format!("Failed removing model: {e}"))?;
    }
    let mut manifest = read_manifest(models_dir);
    manifest.remove(&spec.id);
    let _ = write_manifest(models_dir, &manifest);
    Ok(())
}

/// Downloads an AI model once with streaming progress, strict pinned SHA-256 verification,
/// HTTP timeouts, async disk writes, and cancellation support.
pub async fn download_model_with_progress<F>(
    models_dir: &Path,
    model_id: &str,
    cancel_flag: Arc<AtomicBool>,
    on_progress: F,
) -> Result<AiModelStatus, String>
where
    F: Fn(AiDownloadProgress) + Send + Sync,
{
    let spec = find_model_spec(model_id)
        .ok_or_else(|| format!("Unknown AI model id: {model_id}"))?;
    tokio::fs::create_dir_all(models_dir)
        .await
        .map_err(|e| e.to_string())?;

    let dest = model_file_path(models_dir, &spec);
    let unique_id = uuid::Uuid::new_v4();
    let part_path = models_dir.join(format!("{}.{unique_id}.part", spec.file_name));

    let client = reqwest::Client::builder()
        .user_agent(concat!(
            "MinImage/",
            env!("CARGO_PKG_VERSION"),
            " (Offline AI Model Manager)"
        ))
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let mut last_err = String::from("No download URL configured");
    let mut downloaded_ok = false;

    for url in &spec.urls {
        if cancel_flag.load(Ordering::Relaxed) {
            on_progress(AiDownloadProgress {
                model_id: spec.id.clone(),
                downloaded_bytes: 0,
                total_bytes: 0,
                percent: 0.0,
                status: "cancelled".to_string(),
            });
            return Err("Download cancelled".to_string());
        }

        let resp = match client.get(url).send().await {
            Ok(r) if r.status().is_success() => r,
            Ok(r) => {
                last_err = format!("HTTP {} from {url}", r.status());
                continue;
            }
            Err(e) => {
                last_err = format!("Network error ({url}): {e}");
                continue;
            }
        };

        let total = resp
            .content_length()
            .unwrap_or((spec.approx_size_mb * 1024.0 * 1024.0) as u64);
        let mut file = tokio::fs::File::create(&part_path)
            .await
            .map_err(|e| format!("Failed creating temp model file: {e}"))?;
        let mut hasher = Sha256::new();
        let mut downloaded = 0u64;
        let mut last_emit = 0u64;

        let mut stream = resp.bytes_stream();
        let mut stream_err = None;
        let mut cancelled = false;
        while let Some(chunk_res) = stream.next().await {
            if cancel_flag.load(Ordering::Relaxed) {
                cancelled = true;
                break;
            }
            match chunk_res {
                Ok(chunk) => {
                    if let Err(e) = file.write_all(&chunk).await {
                        stream_err = Some(format!("Disk write error: {e}"));
                        break;
                    }
                    hasher.update(&chunk);
                    downloaded += chunk.len() as u64;
                    if downloaded.saturating_sub(last_emit) >= 256 * 1024 || downloaded >= total {
                        last_emit = downloaded;
                        let pct = if total > 0 {
                            ((downloaded as f64 / total as f64) * 100.0).min(99.5) as f32
                        } else {
                            0.0
                        };
                        on_progress(AiDownloadProgress {
                            model_id: spec.id.clone(),
                            downloaded_bytes: downloaded,
                            total_bytes: total,
                            percent: pct,
                            status: "downloading".to_string(),
                        });
                    }
                }
                Err(e) => {
                    stream_err = Some(format!("Download interrupted: {e}"));
                    break;
                }
            }
        }

        let _ = file.flush().await;
        drop(file);

        if cancelled {
            let _ = tokio::fs::remove_file(&part_path).await;
            on_progress(AiDownloadProgress {
                model_id: spec.id.clone(),
                downloaded_bytes: 0,
                total_bytes: 0,
                percent: 0.0,
                status: "cancelled".to_string(),
            });
            return Err("Download cancelled".to_string());
        }

        if let Some(err) = stream_err {
            let _ = tokio::fs::remove_file(&part_path).await;
            last_err = err;
            continue;
        }

        if downloaded < 100_000 {
            let _ = tokio::fs::remove_file(&part_path).await;
            last_err = "Downloaded model file was unexpectedly small".to_string();
            continue;
        }

        on_progress(AiDownloadProgress {
            model_id: spec.id.clone(),
            downloaded_bytes: downloaded,
            total_bytes: downloaded,
            percent: 99.8,
            status: "verifying".to_string(),
        });

        let digest = hasher.finalize();
        let mut sha = String::with_capacity(64);
        for b in digest {
            use std::fmt::Write as _;
            let _ = write!(&mut sha, "{b:02x}");
        }

        // Strict cryptographic integrity check against official pinned SHA-256 digests!
        if !spec.expected_sha256.is_empty() && !matches_pinned_sha256(&spec, &sha) {
            let _ = tokio::fs::remove_file(&part_path).await;
            last_err = format!(
                "SHA-256 integrity mismatch for '{}' from {url} (got {sha})",
                spec.name
            );
            continue;
        }

        if dest.exists() {
            let _ = tokio::fs::remove_file(&dest).await;
        }
        tokio::fs::rename(&part_path, &dest)
            .await
            .map_err(|e| format!("Failed finalizing model install: {e}"))?;

        let mut manifest = read_manifest(models_dir);
        manifest.insert(spec.id.clone(), sha.clone());
        write_manifest(models_dir, &manifest)?;

        on_progress(AiDownloadProgress {
            model_id: spec.id.clone(),
            downloaded_bytes: downloaded,
            total_bytes: downloaded,
            percent: 100.0,
            status: "done".to_string(),
        });

        downloaded_ok = true;
        break;
    }

    if !downloaded_ok {
        on_progress(AiDownloadProgress {
            model_id: spec.id.clone(),
            downloaded_bytes: 0,
            total_bytes: 0,
            percent: 0.0,
            status: "error".to_string(),
        });
        return Err(last_err);
    }

    list_model_statuses(models_dir)
        .into_iter()
        .find(|m| m.id == spec.id)
        .ok_or_else(|| "Model installed but status lookup failed".to_string())
}
