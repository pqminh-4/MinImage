use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

use parking_lot::Mutex;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::batch::encoder::{encode_rgba_buffer, preserve_metadata_if_enabled, EncodeOptions};
use crate::decoder::decode_bytes_fast;
use crate::decoder::format::detect_format;
use crate::decoder::raw_pipeline::develop_raw_stage2_full;
use crate::decoder::types::ImageFormatKind;
use crate::gpu::engine::{apply_develop_cpu, DevelopParams};

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchJobConfig {
    pub files: Vec<String>,
    pub output_dir: Option<String>,
    pub suffix: String,
    pub overwrite: bool,
    pub threads: Option<usize>,
    /// When true (default), decodes Camera RAW via Stage-2 full sensor demosaic instead of embedded preview.
    #[serde(default = "default_true")]
    pub full_raw_demosaic: bool,
    /// Optional non-destructive Linear-light Develop color grading preset applied to every image in the batch.
    #[serde(default)]
    pub develop: Option<DevelopParams>,
    pub encode: EncodeOptions,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchItemProgress {
    pub job_id: String,
    pub index: usize,
    pub total: usize,
    pub completed: usize,
    pub source_path: String,
    pub output_path: Option<String>,
    pub original_bytes: u64,
    pub output_bytes: u64,
    pub savings_pct: f64,
    pub out_width: u32,
    pub out_height: u32,
    pub duration_ms: f64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchSummary {
    pub job_id: String,
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub cancelled: bool,
    pub total_original_bytes: u64,
    pub total_output_bytes: u64,
    pub total_savings_pct: f64,
    pub total_duration_ms: f64,
    pub threads_used: usize,
    #[serde(default)]
    pub errors: Vec<String>,
}

/// Runs parallel `rayon` batch conversion & compression on a dedicated thread pool
/// (leaving 1–2 cores free so the 120fps GPU viewport & UI remain silky smooth).
pub fn run_batch_pipeline<F>(
    job_id: String,
    config: &BatchJobConfig,
    cancel_flag: Arc<AtomicBool>,
    on_item: F,
) -> Result<BatchSummary, String>
where
    F: Fn(BatchItemProgress) + Send + Sync,
{
    let started = Instant::now();
    let total = config.files.len();
    if total == 0 {
        return Err("No files queued for batch conversion".to_string());
    }

    let max_threads = std::thread::available_parallelism()
        .map(|n| n.get().saturating_sub(1).max(1))
        .unwrap_or(4);
    let threads_used = config
        .threads
        .map(|t| t.clamp(1, max_threads.max(1)))
        .unwrap_or(max_threads);

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads_used)
        .thread_name(|i| format!("minimage-batch-{i}"))
        .build()
        .map_err(|e| format!("Failed creating rayon batch pool: {e}"))?;

    // Avoid CPU oversubscription inside parallel Rayon pool (ravif 1 thread per file when parallel)
    let mut item_encode = config.encode.clone();
    if threads_used > 1 && item_encode.avif_threads.is_none() {
        item_encode.avif_threads = Some(1);
    }

    // Reserve output paths atomically across parallel Rayon threads to prevent TOCTOU overwrites!
    let reserved_outputs: Mutex<HashSet<String>> = Mutex::new(HashSet::new());
    let completed_counter = AtomicUsize::new(0);
    let results: Vec<BatchItemProgress> = pool.install(|| {
        config
            .files
            .par_iter()
            .enumerate()
            .map(|(index, src_str)| {
                if cancel_flag.load(Ordering::Relaxed) {
                    return BatchItemProgress {
                        job_id: job_id.clone(),
                        index,
                        total,
                        completed: completed_counter.load(Ordering::Relaxed),
                        source_path: src_str.clone(),
                        output_path: None,
                        original_bytes: 0,
                        output_bytes: 0,
                        savings_pct: 0.0,
                        out_width: 0,
                        out_height: 0,
                        duration_ms: 0.0,
                        error: Some("Cancelled".to_string()),
                    };
                }

                let item_start = Instant::now();
                let src_path = PathBuf::from(src_str);
                let orig_bytes = std::fs::metadata(&src_path).map(|m| m.len()).unwrap_or(0);

                let outcome = (|| -> Result<(PathBuf, u64, u32, u32), String> {
                    let src_bytes = std::fs::read(&src_path)
                        .map_err(|e| format!("Failed reading {}: {e}", src_path.display()))?;
                    if src_bytes.is_empty() {
                        return Err("File is empty (0 bytes)".to_string());
                    }

                    let fmt = detect_format(&src_bytes, &src_path);
                    let (rgba, width, height) =
                        if fmt == ImageFormatKind::Raw && config.full_raw_demosaic {
                            match develop_raw_stage2_full(None, &src_bytes, 0.0) {
                                Ok((full, _)) => (full.rgba, full.width, full.height),
                                Err(_) => {
                                    let (frame, _) = decode_bytes_fast(
                                        &src_bytes,
                                        &src_path,
                                        src_bytes.len() as u64,
                                        Instant::now(),
                                    )?;
                                    let px = Arc::try_unwrap(frame.rgba)
                                        .unwrap_or_else(|a| (*a).clone());
                                    (px, frame.width, frame.height)
                                }
                            }
                        } else {
                            let (frame, _) = decode_bytes_fast(
                                &src_bytes,
                                &src_path,
                                src_bytes.len() as u64,
                                Instant::now(),
                            )?;
                            let px =
                                Arc::try_unwrap(frame.rgba).unwrap_or_else(|a| (*a).clone());
                            (px, frame.width, frame.height)
                        };

                    let rgba = match &config.develop {
                        Some(dev) if !dev.is_identity() => {
                            apply_develop_cpu(&rgba, width, height, dev)
                        }
                        _ => rgba,
                    };

                    let encoded = encode_rgba_buffer(&rgba, width, height, &item_encode)?;
                    let final_bytes = preserve_metadata_if_enabled(
                        &src_bytes,
                        encoded.bytes,
                        item_encode.format,
                        item_encode.strip_metadata,
                    );
                    let out_path = resolve_output_path_reserved(
                        &src_path,
                        config.output_dir.as_deref(),
                        &config.suffix,
                        item_encode.format.extension(),
                        config.overwrite,
                        &reserved_outputs,
                    );
                    if let Some(parent) = out_path.parent() {
                        std::fs::create_dir_all(parent)
                            .map_err(|e| format!("Failed creating output dir: {e}"))?;
                    }
                    std::fs::write(&out_path, &final_bytes)
                        .map_err(|e| format!("Failed writing {}: {e}", out_path.display()))?;
                    Ok((
                        out_path,
                        final_bytes.len() as u64,
                        encoded.out_width,
                        encoded.out_height,
                    ))
                })();

                let completed = completed_counter.fetch_add(1, Ordering::SeqCst) + 1;
                let progress = match outcome {
                    Ok((out_path, out_len, ow, oh)) => {
                        let savings_pct = if orig_bytes > 0 {
                            (1.0 - (out_len as f64 / orig_bytes as f64)) * 100.0
                        } else {
                            0.0
                        };
                        BatchItemProgress {
                            job_id: job_id.clone(),
                            index,
                            total,
                            completed,
                            source_path: src_str.clone(),
                            output_path: Some(out_path.to_string_lossy().to_string()),
                            original_bytes: orig_bytes,
                            output_bytes: out_len,
                            savings_pct,
                            out_width: ow,
                            out_height: oh,
                            duration_ms: item_start.elapsed().as_secs_f64() * 1000.0,
                            error: None,
                        }
                    }
                    Err(err) => BatchItemProgress {
                        job_id: job_id.clone(),
                        index,
                        total,
                        completed,
                        source_path: src_str.clone(),
                        output_path: None,
                        original_bytes: orig_bytes,
                        output_bytes: 0,
                        savings_pct: 0.0,
                        out_width: 0,
                        out_height: 0,
                        duration_ms: item_start.elapsed().as_secs_f64() * 1000.0,
                        error: Some(err),
                    },
                };

                on_item(progress.clone());
                progress
            })
            .collect()
    });

    let mut succeeded = 0usize;
    let mut failed = 0usize;
    let mut total_orig = 0u64;
    let mut total_out = 0u64;
    let mut errors = Vec::new();

    for r in &results {
        if r.error.is_none() {
            succeeded += 1;
            total_orig += r.original_bytes;
            total_out += r.output_bytes;
        } else if let Some(err) = &r.error {
            if err != "Cancelled" {
                failed += 1;
                if errors.len() < 16 {
                    let name = Path::new(&r.source_path)
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or(&r.source_path);
                    errors.push(format!("{name}: {err}"));
                }
            }
        }
    }

    let total_savings_pct = if total_orig > 0 {
        (1.0 - (total_out as f64 / total_orig as f64)) * 100.0
    } else {
        0.0
    };

    Ok(BatchSummary {
        job_id,
        total,
        succeeded,
        failed,
        cancelled: cancel_flag.load(Ordering::Relaxed),
        total_original_bytes: total_orig,
        total_output_bytes: total_out,
        total_savings_pct,
        total_duration_ms: started.elapsed().as_secs_f64() * 1000.0,
        threads_used,
        errors,
    })
}

fn resolve_output_path_reserved(
    src: &Path,
    output_dir: Option<&str>,
    suffix: &str,
    ext: &str,
    overwrite: bool,
    reserved: &Mutex<HashSet<String>>,
) -> PathBuf {
    let stem = src
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("image");
    let dir = match output_dir {
        Some(d) if !d.trim().is_empty() => PathBuf::from(d),
        _ => src.parent().unwrap_or_else(|| Path::new(".")).to_path_buf(),
    };

    let mut guard = reserved.lock();
    let candidate = dir.join(format!("{stem}{suffix}.{ext}"));
    let cand_key = candidate.to_string_lossy().to_ascii_lowercase();
    if !guard.contains(&cand_key) && (overwrite || !candidate.exists()) {
        guard.insert(cand_key);
        return candidate;
    }

    for n in 1..10_000 {
        let alt = dir.join(format!("{stem}{suffix}_{n}.{ext}"));
        let alt_key = alt.to_string_lossy().to_ascii_lowercase();
        if !guard.contains(&alt_key) && !alt.exists() {
            guard.insert(alt_key);
            return alt;
        }
    }
    guard.insert(cand_key);
    candidate
}
