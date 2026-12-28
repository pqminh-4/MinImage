pub mod avif_rust;
pub mod fast_raster;
pub mod format;
pub mod orientation;
pub mod psd_fast;
pub mod raw_pipeline;
pub mod types;
pub mod wic_windows;

use std::fs::File;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use memmap2::Mmap;

use crate::decoder::avif_rust::decode_avif_pure_rust;
use crate::decoder::fast_raster::{
    decode_generic_fast, decode_jpeg_fast, decode_jxl_fast, decode_png_fast, decode_svg_fast,
    decode_webp_fast,
};
use crate::decoder::format::detect_format;
use crate::decoder::psd_fast::decode_psd_stage1;
use crate::decoder::raw_pipeline::decode_raw_stage1;
use crate::decoder::types::{DecodeStage, DecodedFrame, ImageFormatKind};
use crate::decoder::wic_windows::decode_via_windows_wic;

/// Decodes any supported image file into an RGBA8 GPU-ready frame using the fastest Stage-1 path.
/// Target latency: < 15 ms for RAW, HEIC, AVIF, WebP, PSD, JPEG, PNG.
pub fn decode_file_fast(path: &Path) -> Result<(DecodedFrame, bool), String> {
    let started = Instant::now();
    let file = File::open(path).map_err(|e| format!("Failed opening {}: {e}", path.display()))?;
    let metadata = file
        .metadata()
        .map_err(|e| format!("Failed reading metadata: {e}"))?;
    let file_size = metadata.len();
    if file_size == 0 {
        return Err("File is empty (0 bytes)".to_string());
    }

    // Use safe owned read for normal files (<64 MB) to avoid mmap UB on concurrent truncation/scrub;
    // reserve zero-copy Mmap for very large RAW/PSB files (>=64 MB).
    let mmap_opt = if file_size >= 64 * 1024 * 1024 {
        unsafe { Mmap::map(&file).ok() }
    } else {
        None
    };
    let owned_fallback;
    let bytes: &[u8] = match &mmap_opt {
        Some(m) => m.as_ref(),
        None => {
            owned_fallback =
                std::fs::read(path).map_err(|e| format!("Failed reading file bytes: {e}"))?;
            &owned_fallback
        }
    };

    decode_bytes_fast(bytes, path, file_size, started)
}

pub fn decode_bytes_fast(
    bytes: &[u8],
    path: &Path,
    file_size: u64,
    started: Instant,
) -> Result<(DecodedFrame, bool), String> {
    let format = detect_format(bytes, path);
    let mut has_stage2_raw = false;

    let out = match format {
        ImageFormatKind::Jpeg => decode_jpeg_fast(bytes)?,
        ImageFormatKind::Png => decode_png_fast(bytes)?,
        ImageFormatKind::WebP => decode_webp_fast(bytes)?,
        ImageFormatKind::Heic => decode_via_windows_wic(bytes, "wic-heic-hw")?,
        ImageFormatKind::Avif => decode_via_windows_wic(bytes, "wic-avif-hw")
            .or_else(|_| decode_avif_pure_rust(bytes))?,
        ImageFormatKind::Raw => {
            let (out, stage2) = decode_raw_stage1(bytes, path)?;
            has_stage2_raw = stage2;
            out
        }
        ImageFormatKind::Psd => decode_psd_stage1(bytes)?,
        ImageFormatKind::Jxl => decode_jxl_fast(bytes)?,
        ImageFormatKind::Svg => decode_svg_fast(bytes)?,
        _ => decode_generic_fast(bytes)
            .or_else(|_| decode_via_windows_wic(bytes, "wic-fallback"))?,
    };

    let decode_ms = started.elapsed().as_secs_f64() * 1000.0;
    let stage = if has_stage2_raw {
        DecodeStage::Stage1Preview
    } else {
        DecodeStage::Stage2Full
    };

    let image_id = format!(
        "{:x}",
        blake_like_hash(path.to_string_lossy().as_bytes(), file_size)
    );

    let frame = DecodedFrame {
        image_id,
        path: path.to_path_buf(),
        format,
        width: out.width,
        height: out.height,
        original_width: out.width,
        original_height: out.height,
        rgba: Arc::new(out.rgba),
        stage,
        decode_ms,
        decoder_name: out.decoder_name.to_string(),
        bit_depth: out.bit_depth,
        color_space: "sRGB".to_string(),
        has_alpha: out.has_alpha,
        file_size,
        raw_bayer: None,
        icc_profile: None,
    };

    Ok((frame, has_stage2_raw))
}

/// Fast FNV-1a 64-bit hash for cache keys.
pub fn blake_like_hash(data: &[u8], salt: u64) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325 ^ salt;
    for &b in data {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Resizes an RGBA8 frame using AVX2/SSE4.1 SIMD (`fast_image_resize`) — ~10x faster than `imageops`.
pub fn resize_rgba_simd(
    rgba: &[u8],
    src_w: u32,
    src_h: u32,
    dst_w: u32,
    dst_h: u32,
) -> Result<Vec<u8>, String> {
    use fast_image_resize::images::{Image, ImageRef};
    use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};

    if src_w == dst_w && src_h == dst_h {
        return Ok(rgba.to_vec());
    }

    let src = ImageRef::new(src_w, src_h, rgba, PixelType::U8x4)
        .map_err(|e| format!("fast_image_resize src error: {e}"))?;
    let mut dst = Image::new(dst_w, dst_h, PixelType::U8x4);

    let mut resizer = Resizer::new();
    let opts = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Lanczos3));
    resizer
        .resize(&src, &mut dst, &opts)
        .map_err(|e| format!("fast_image_resize error: {e}"))?;

    Ok(dst.into_vec())
}
