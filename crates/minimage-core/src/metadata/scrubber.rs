use std::path::{Path, PathBuf};
use std::time::Instant;

use img_parts::jpeg::{markers, Jpeg};
use img_parts::png::Png;
use img_parts::webp::WebP;
use img_parts::{Bytes, ImageEXIF, ImageICC};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::decoder::decode_file_fast;
use crate::decoder::orientation::read_exif_orientation;
use crate::metadata::reader::inspect_metadata_bytes;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScrubOptions {
    pub preserve_icc: bool,
    pub auto_bake_orientation: bool,
    pub overwrite: bool,
    pub output_path: Option<String>,
}

impl Default for ScrubOptions {
    fn default() -> Self {
        Self {
            preserve_icc: true,
            auto_bake_orientation: true,
            overwrite: false,
            output_path: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScrubResult {
    pub source_path: String,
    pub output_path: String,
    pub original_bytes: u64,
    pub scrubbed_bytes: u64,
    pub metadata_removed_bytes: i64,
    /// "lossless" | "reencode"
    pub mode: String,
    pub verified_clean: bool,
    pub remaining_exif_tags: usize,
    pub remaining_gps: bool,
    pub remaining_xmp: bool,
    pub preserved_icc: bool,
    pub duration_ms: f64,
}

/// Losslessly strips EXIF / GPS / XMP / IPTC / Comments from JPEG, PNG, and WebP buffers
/// while optionally preserving ICC color profiles.
pub fn scrub_bytes_lossless(
    bytes: &[u8],
    preserve_icc: bool,
) -> Result<(Vec<u8>, bool), String> {
    let b = Bytes::copy_from_slice(bytes);

    // 1. JPEG lossless structural scrub (zero DCT recompression!)
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
        let mut jpeg =
            Jpeg::from_bytes(b).map_err(|e| format!("Invalid JPEG structure: {e}"))?;
        let icc_backup = if preserve_icc {
            jpeg.icc_profile()
        } else {
            None
        };

        // Preserve APP14 (Adobe YCCK/CMYK color transform marker!) so CMYK JPEGs don't corrupt!
        jpeg.segments_mut().retain(|seg| {
            let m = seg.marker();
            if matches!(
                m,
                markers::APP1 | markers::APP12 | markers::APP13 | markers::COM
            ) {
                return false;
            }
            if m == markers::APP2 && !preserve_icc {
                return false;
            }
            true
        });

        let had_icc = icc_backup.is_some();
        if let Some(icc) = icc_backup {
            jpeg.set_icc_profile(Some(icc));
        }

        let mut out = Vec::with_capacity(bytes.len());
        jpeg.encoder()
            .write_to(&mut out)
            .map_err(|e| format!("JPEG scrub write error: {e}"))?;
        return Ok((out, had_icc));
    }

    // 2. PNG lossless chunk scrub
    if bytes.len() >= 8 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        let mut png = Png::from_bytes(b).map_err(|e| format!("Invalid PNG structure: {e}"))?;
        let had_icc = preserve_icc && png.icc_profile().is_some();

        png.chunks_mut().retain(|chunk| {
            let k = chunk.kind();
            if matches!(&k, b"eXIf" | b"tEXt" | b"iTXt" | b"zTXt" | b"tIME") {
                return false;
            }
            if &k == b"iCCP" && !preserve_icc {
                return false;
            }
            true
        });

        let mut out = Vec::with_capacity(bytes.len());
        png.encoder()
            .write_to(&mut out)
            .map_err(|e| format!("PNG scrub write error: {e}"))?;
        return Ok((out, had_icc));
    }

    // 3. WebP lossless RIFF chunk scrub
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        let mut webp =
            WebP::from_bytes(b).map_err(|e| format!("Invalid WebP structure: {e}"))?;
        let had_icc = preserve_icc && webp.icc_profile().is_some();
        webp.set_exif(None);
        if !preserve_icc {
            webp.set_icc_profile(None);
        }
        webp.chunks_mut()
            .retain(|chunk| chunk.id() != *b"XMP " && chunk.id() != *b"EXIF");

        let mut out = Vec::with_capacity(bytes.len());
        webp.encoder()
            .write_to(&mut out)
            .map_err(|e| format!("WebP scrub write error: {e}"))?;
        return Ok((out, had_icc));
    }

    Err("Format does not support lossless container metadata scrub".to_string())
}

/// Scrubs all EXIF, GPS, IPTC, XMP, and comment metadata from an image file and runs a
/// post-scrub verification audit pass confirming zero sensitive tags remain.
pub fn scrub_file(path: &Path, options: &ScrubOptions) -> Result<ScrubResult, String> {
    let started = Instant::now();
    let orig_bytes =
        std::fs::read(path).map_err(|e| format!("Failed reading {}: {e}", path.display()))?;
    let original_len = orig_bytes.len() as u64;

    let orientation = read_exif_orientation(&orig_bytes);
    let needs_orientation_bake = options.auto_bake_orientation && orientation > 1;

    let is_jpeg = orig_bytes.len() >= 3 && orig_bytes[0] == 0xFF && orig_bytes[1] == 0xD8;
    let is_png = orig_bytes.len() >= 8 && &orig_bytes[0..8] == b"\x89PNG\r\n\x1a\n";
    let is_webp = orig_bytes.len() >= 12
        && &orig_bytes[0..4] == b"RIFF"
        && &orig_bytes[8..12] == b"WEBP";
    let is_lossless_container = is_jpeg || is_png || is_webp;

    let (clean_bytes, mode, preserved_icc, same_format_overwrite_ok, default_ext) =
        if is_lossless_container && !needs_orientation_bake {
            let (out, had_icc) = scrub_bytes_lossless(&orig_bytes, options.preserve_icc)?;
            (out, "lossless".to_string(), had_icc, true, None)
        } else {
            // Re-encode path: decodes cleanly with orientation baked in, outputs zero-metadata image
            // preserving original container format for JPEG, PNG, and WebP!
            let (frame, _) = decode_file_fast(path)?;
            let icc_backup = if options.preserve_icc {
                extract_icc_profile(&orig_bytes)
            } else {
                None
            };

            if is_jpeg {
                let mut rgb = Vec::with_capacity((frame.width * frame.height * 3) as usize);
                for px in frame.rgba.as_chunks::<4>().0 {
                    rgb.extend_from_slice(&[px[0], px[1], px[2]]);
                }
                let mut out = Vec::new();
                let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95);
                enc.encode(&rgb, frame.width, frame.height, image::ExtendedColorType::Rgb8)
                    .map_err(|e| format!("Clean JPEG re-encode failed: {e}"))?;
                let (out, kept_icc) = attach_icc_jpeg(out, icc_backup);
                (out, "reencode".to_string(), kept_icc, true, Some("jpg"))
            } else if is_png {
                use image::codecs::png::{CompressionType, FilterType as PngFilter, PngEncoder};
                use image::{ExtendedColorType, ImageEncoder};
                let mut out = Vec::new();
                let enc =
                    PngEncoder::new_with_quality(&mut out, CompressionType::Best, PngFilter::Adaptive);
                enc.write_image(&frame.rgba, frame.width, frame.height, ExtendedColorType::Rgba8)
                    .map_err(|e| format!("Clean PNG re-encode failed: {e}"))?;
                let (out, kept_icc) = attach_icc_png(out, icc_backup);
                (out, "reencode".to_string(), kept_icc, true, Some("png"))
            } else {
                let enc = webp::Encoder::from_rgba(&frame.rgba, frame.width, frame.height);
                let out = enc.encode(94.0).to_vec();
                let (out, kept_icc) = attach_icc_webp(out, icc_backup);
                (out, "reencode".to_string(), kept_icc, is_webp, Some("webp"))
            }
        };

    // Determine destination path safely (overwrite oriented JPEG/PNG/WebP when requested!)
    let dest_path = if let Some(ref custom) = options.output_path {
        PathBuf::from(custom)
    } else if options.overwrite && same_format_overwrite_ok {
        path.to_path_buf()
    } else {
        derive_clean_path(path, default_ext)
    };

    if let Some(parent) = dest_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    // Atomic-style write via UUID-unique temp file in same directory (zero parallel batch races!)
    if dest_path == path {
        let parent = path.parent().unwrap_or_else(|| Path::new("."));
        let fname = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("image");
        let tmp = parent.join(format!(".{fname}.{}.minimage_clean.tmp", uuid::Uuid::new_v4()));
        if let Err(e) = std::fs::write(&tmp, &clean_bytes) {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("Failed writing temp scrubbed file: {e}"));
        }
        if let Err(e) = std::fs::rename(&tmp, &dest_path) {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("Failed replacing original with scrubbed file: {e}"));
        }
    } else {
        std::fs::write(&dest_path, &clean_bytes)
            .map_err(|e| format!("Failed writing scrubbed file: {e}"))?;
    }

    // Post-scrub Verification Audit Pass (includes EXIF, GPS, XMP, IPTC, AND Comments!)
    let audit = inspect_metadata_bytes(&clean_bytes);
    let verified_clean = audit.exif_tag_count == 0
        && !audit.has_exif
        && !audit.has_gps
        && !audit.has_xmp
        && !audit.has_iptc
        && !audit.has_comments;

    let scrubbed_len = clean_bytes.len() as u64;
    Ok(ScrubResult {
        source_path: path.to_string_lossy().to_string(),
        output_path: dest_path.to_string_lossy().to_string(),
        original_bytes: original_len,
        scrubbed_bytes: scrubbed_len,
        metadata_removed_bytes: (original_len as i64) - (scrubbed_len as i64),
        mode,
        verified_clean,
        remaining_exif_tags: audit.exif_tag_count,
        remaining_gps: audit.has_gps,
        remaining_xmp: audit.has_xmp,
        preserved_icc,
        duration_ms: started.elapsed().as_secs_f64() * 1000.0,
    })
}

/// Parallel `rayon` batch privacy scrubber for wiping EXIF/GPS from hundreds of images at once.
pub fn scrub_files_batch(
    paths: &[PathBuf],
    options: &ScrubOptions,
) -> Vec<Result<ScrubResult, String>> {
    paths
        .par_iter()
        .map(|p| scrub_file(p, options))
        .collect()
}

fn extract_icc_profile(bytes: &[u8]) -> Option<Bytes> {
    let b = Bytes::copy_from_slice(bytes);
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
        Jpeg::from_bytes(b).ok()?.icc_profile()
    } else if bytes.len() >= 8 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        Png::from_bytes(b).ok()?.icc_profile()
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        WebP::from_bytes(b).ok()?.icc_profile()
    } else {
        None
    }
}

fn attach_icc_jpeg(bytes: Vec<u8>, icc: Option<Bytes>) -> (Vec<u8>, bool) {
    if let Some(profile) = icc {
        if let Ok(mut jpg) = Jpeg::from_bytes(Bytes::from(bytes.clone())) {
            jpg.set_icc_profile(Some(profile));
            let mut out = Vec::with_capacity(bytes.len() + 2048);
            if jpg.encoder().write_to(&mut out).is_ok() {
                return (out, true);
            }
        }
    }
    (bytes, false)
}

fn attach_icc_png(bytes: Vec<u8>, icc: Option<Bytes>) -> (Vec<u8>, bool) {
    if let Some(profile) = icc {
        if let Ok(mut png) = Png::from_bytes(Bytes::from(bytes.clone())) {
            png.set_icc_profile(Some(profile));
            let mut out = Vec::with_capacity(bytes.len() + 2048);
            if png.encoder().write_to(&mut out).is_ok() {
                return (out, true);
            }
        }
    }
    (bytes, false)
}

fn attach_icc_webp(bytes: Vec<u8>, icc: Option<Bytes>) -> (Vec<u8>, bool) {
    if let Some(profile) = icc {
        if let Ok(mut wp) = WebP::from_bytes(Bytes::from(bytes.clone())) {
            wp.set_icc_profile(Some(profile));
            let mut out = Vec::with_capacity(bytes.len() + 2048);
            if wp.encoder().write_to(&mut out).is_ok() {
                return (out, true);
            }
        }
    }
    (bytes, false)
}

fn derive_clean_path(path: &Path, override_ext: Option<&str>) -> PathBuf {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("image");
    let ext = override_ext
        .or_else(|| path.extension().and_then(|e| e.to_str()))
        .unwrap_or("jpg");
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    parent.join(format!("{stem}_clean.{ext}"))
}
