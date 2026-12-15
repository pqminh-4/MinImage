use std::path::Path;
use std::sync::Arc;

use rawler::decoders::{Orientation, RawDecodeParams};
use rawler::imgop::develop::RawDevelop;
use rawler::imgop::xyz::Illuminant;
use rawler::rawsource::RawSource;
use rawler::RawImageData;

use crate::decoder::fast_raster::{decode_jpeg_fast, FastRasterOutput};
use crate::decoder::orientation::{apply_exif_orientation, read_exif_orientation};
use crate::decoder::types::RawBayerData;
use crate::decoder::wic_windows::decode_via_windows_wic;
use crate::gpu::engine::{demosaic_raw_with_fallback, GpuEngine};

fn rawler_orientation_to_exif(o: Orientation, bytes: &[u8]) -> u32 {
    match o {
        Orientation::Normal => 1,
        Orientation::HorizontalFlip => 2,
        Orientation::Rotate180 => 3,
        Orientation::VerticalFlip => 4,
        Orientation::Transpose => 5,
        Orientation::Rotate90 => 6,
        Orientation::Transverse => 7,
        Orientation::Rotate270 => 8,
        Orientation::Unknown => read_exif_orientation(bytes),
    }
}

/// Computes a D65 white-balanced camera-to-linear-sRGB 3×3 matrix from rawler's `xyz_to_cam` matrix.
fn compute_cam_to_srgb_matrix(xyz_to_cam: [[f32; 3]; 3]) -> [[f32; 4]; 3] {
    // Standard D65 Linear sRGB -> CIE XYZ matrix
    const SRGB_TO_XYZ: [[f32; 3]; 3] = [
        [0.4124564, 0.3575761, 0.1804375],
        [0.2126729, 0.7151522, 0.0721750],
        [0.0193339, 0.119_192, 0.9503041],
    ];
    const FALLBACK: [[f32; 4]; 3] = [
        [1.06, -0.04, -0.02, 0.0],
        [-0.03, 1.05, -0.02, 0.0],
        [-0.02, -0.05, 1.07, 0.0],
    ];

    // rgb_to_cam = xyz_to_cam * SRGB_TO_XYZ
    let mut m = [[0.0f32; 3]; 3];
    for i in 0..3 {
        let mut row_sum = 0.0f32;
        for j in 0..3 {
            let v = xyz_to_cam[i][0] * SRGB_TO_XYZ[0][j]
                + xyz_to_cam[i][1] * SRGB_TO_XYZ[1][j]
                + xyz_to_cam[i][2] * SRGB_TO_XYZ[2][j];
            m[i][j] = v;
            row_sum += v;
        }
        if !row_sum.is_finite() || row_sum.abs() < 1e-5 {
            return FALLBACK;
        }
        // Normalize each row so neutral D65 white (1, 1, 1) maps cleanly to (1, 1, 1)
        for val in &mut m[i] {
            *val /= row_sum;
        }
    }

    // Invert 3×3 matrix `m` -> cam_to_srgb
    let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    if !det.is_finite() || det.abs() < 1e-5 {
        return FALLBACK;
    }
    let inv_det = 1.0 / det;
    let inv = [
        [
            (m[1][1] * m[2][2] - m[1][2] * m[2][1]) * inv_det,
            (m[0][2] * m[2][1] - m[0][1] * m[2][2]) * inv_det,
            (m[0][1] * m[1][2] - m[0][2] * m[1][1]) * inv_det,
            0.0,
        ],
        [
            (m[1][2] * m[2][0] - m[1][0] * m[2][2]) * inv_det,
            (m[0][0] * m[2][2] - m[0][2] * m[2][0]) * inv_det,
            (m[0][2] * m[1][0] - m[0][0] * m[1][2]) * inv_det,
            0.0,
        ],
        [
            (m[1][0] * m[2][1] - m[1][1] * m[2][0]) * inv_det,
            (m[0][1] * m[2][0] - m[0][0] * m[2][1]) * inv_det,
            (m[0][0] * m[1][1] - m[0][1] * m[1][0]) * inv_det,
            0.0,
        ],
    ];
    if inv.iter().flatten().all(|v| v.is_finite() && v.abs() < 16.0) {
        inv
    } else {
        FALLBACK
    }
}

fn shift_cfa_pattern(cfa_pattern: u32, dx: usize, dy: usize) -> u32 {
    // Base color table for phase ((y&1)<<1)|(x&1): 0=R, 1=G, 2=B
    let base: [u32; 4] = match cfa_pattern {
        1 => [2, 1, 1, 0], // BGGR
        2 => [1, 0, 2, 1], // GRBG
        3 => [1, 2, 0, 1], // GBRG
        _ => [0, 1, 1, 2], // RGGB
    };
    let mut shifted = [0u32; 4];
    for y in 0..2 {
        for x in 0..2 {
            let src_phase = (((y + dy) & 1) << 1) | ((x + dx) & 1);
            let dst_phase = (y << 1) | x;
            shifted[dst_phase] = base[src_phase];
        }
    }
    match shifted {
        [0, 1, 1, 2] => 0, // RGGB
        [2, 1, 1, 0] => 1, // BGGR
        [1, 0, 2, 1] => 2, // GRBG
        [1, 2, 0, 1] => 3, // GBRG
        _ => cfa_pattern,
    }
}

/// Fast Stage-1 RAW open (< 8–12 ms):
/// 1. Uses `rawler` to extract the camera's embedded full/preview JPEG without demosaicing.
/// 2. Falls back to scanning the largest embedded JPEG stream inside the RAW container.
/// 3. Decodes that JPEG via `zune-jpeg` AVX2 SIMD!
/// 4. Falls back to Windows WIC Raw Image Extension if no embedded preview exists.
pub fn decode_raw_stage1(bytes: &[u8], path: &Path) -> Result<(FastRasterOutput, bool), String> {
    let rawsource = RawSource::new_from_slice(bytes);
    let container_orient = read_exif_orientation(bytes);

    if let Ok(decoder) = rawler::get_decoder(&rawsource) {
        let params = RawDecodeParams::default();
        if let Ok(Some(preview_img)) = decoder.full_image(&rawsource, &params) {
            let rgba = preview_img.to_rgba8();
            let (rw, rh) = (rgba.width(), rgba.height());
            let (w, h, oriented) =
                apply_exif_orientation(rgba.into_raw(), rw, rh, container_orient);
            return Ok((
                FastRasterOutput {
                    width: w,
                    height: h,
                    rgba: oriented,
                    decoder_name: "rawler-preview-fast",
                    bit_depth: 8,
                    has_alpha: false,
                },
                true,
            ));
        }
        if let Ok(Some(preview_img)) = decoder.preview_image(&rawsource, &params) {
            let rgba = preview_img.to_rgba8();
            let (rw, rh) = (rgba.width(), rgba.height());
            let (w, h, oriented) =
                apply_exif_orientation(rgba.into_raw(), rw, rh, container_orient);
            return Ok((
                FastRasterOutput {
                    width: w,
                    height: h,
                    rgba: oriented,
                    decoder_name: "rawler-thumb-fast",
                    bit_depth: 8,
                    has_alpha: false,
                },
                true,
            ));
        }
    }

    // Ultra-fast embedded JPEG carve fallback (works on virtually every CR2/NEF/ARW/DNG/RAF)
    if let Some(jpeg_slice) = find_largest_embedded_jpeg(bytes) {
        if let Ok(mut out) = decode_jpeg_fast(jpeg_slice) {
            if read_exif_orientation(jpeg_slice) <= 1 && container_orient > 1 {
                let (w, h, oriented) =
                    apply_exif_orientation(out.rgba, out.width, out.height, container_orient);
                out.width = w;
                out.height = h;
                out.rgba = oriented;
            }
            out.decoder_name = "raw-embedded-zune-avx2";
            return Ok((out, true));
        }
    }

    // Fallback to Windows WIC Raw Image Extension
    if let Ok(out) = decode_via_windows_wic(bytes, "wic-raw-hw") {
        return Ok((out, false));
    }

    // Final fallback: direct CPU rawler demosaic
    let (out, _bayer) = decode_raw_stage2_cpu(bytes, path)?;
    Ok((out, false))
}

fn build_bayer_from_raw_image(
    raw_img: &rawler::RawImage,
    bytes: &[u8],
) -> Result<Arc<RawBayerData>, String> {
    if raw_img.cpp != 1 || raw_img.camera.cfa.width != 2 || raw_img.camera.cfa.height != 2 {
        return Err(format!(
            "Non-2x2 Bayer RAW sensor (cpp={}, cfa={}x{})",
            raw_img.cpp, raw_img.camera.cfa.width, raw_img.camera.cfa.height
        ));
    }

    let full_w = raw_img.width;
    let full_h = raw_img.height;
    let raw_pixels: Vec<u16> = match &raw_img.data {
        RawImageData::Integer(v) => v.clone(),
        RawImageData::Float(v) => v
            .iter()
            .map(|&f| (f.clamp(0.0, 1.0) * 65535.0).round() as u16)
            .collect(),
    };

    if raw_pixels.len() < full_w.saturating_mul(full_h) {
        return Err("RAW sensor data smaller than image dimensions".to_string());
    }

    // Map CFA pattern to 0=RGGB, 1=BGGR, 2=GRBG, 3=GBRG
    let cfa_str = raw_img.camera.cfa.name.to_ascii_uppercase();
    let base_cfa = match cfa_str.as_str() {
        "BGGR" => 1u32,
        "GRBG" => 2u32,
        "GBRG" => 3u32,
        "RGGB" => 0u32,
        other => return Err(format!("Unsupported CFA pattern: {other}")),
    };

    // Apply recommended crop_area / active_area to eliminate optical black borders
    let crop = raw_img.crop_area.or(raw_img.active_area);
    let (cx, cy, cw, ch) = if let Some(r) = crop {
        let x = r.p.x.min(full_w.saturating_sub(1));
        let y = r.p.y.min(full_h.saturating_sub(1));
        let w = r.d.w.min(full_w.saturating_sub(x));
        let h = r.d.h.min(full_h.saturating_sub(y));
        if w >= 16 && h >= 16 {
            (x, y, w, h)
        } else {
            (0, 0, full_w, full_h)
        }
    } else {
        (0, 0, full_w, full_h)
    };

    let pixels = if cx == 0 && cy == 0 && cw == full_w && ch == full_h {
        raw_pixels
    } else {
        let mut cropped = Vec::with_capacity(cw * ch);
        for row in cy..(cy + ch) {
            let start = row * full_w + cx;
            cropped.extend_from_slice(&raw_pixels[start..start + cw]);
        }
        cropped
    };

    let cfa_pattern = shift_cfa_pattern(base_cfa, cx, cy);
    let bl = if raw_img.blacklevel.levels.is_empty() {
        [0.0; 4]
    } else {
        raw_img.blacklevel.shift(cx, cy).as_bayer_array()
    };
    let wl = if raw_img.whitelevel.0.is_empty() {
        [16383.0; 4]
    } else {
        raw_img.whitelevel.as_bayer_array()
    };

    let wb = raw_img.wb_coeffs;
    let wb_coeffs = if wb[0].is_finite() && wb[0] > 0.0 && wb[1].is_finite() && wb[1] > 0.0 {
        let g_norm = wb[1];
        [
            wb[0] / g_norm,
            1.0,
            if wb[2].is_finite() && wb[2] > 0.0 {
                wb[2] / g_norm
            } else {
                1.5
            },
            1.0,
        ]
    } else {
        let n = raw_img.neutralwb();
        if n[0].is_finite() && n[0] > 0.0 && n[2].is_finite() && n[2] > 0.0 {
            [n[0], 1.0, n[2], 1.0]
        } else {
            [1.8, 1.0, 1.5, 1.0]
        }
    };

    // Extract true camera color matrix (prefer D65 illuminant)
    let mut xyz_to_cam = [[0.0f32; 3]; 3];
    let found_mat = raw_img
        .color_matrix
        .get(&Illuminant::D65)
        .or_else(|| raw_img.color_matrix.values().next());
    let has_valid_cm = if let Some(flat) = found_mat {
        if flat.len() >= 9 {
            for r in 0..3 {
                for c in 0..3 {
                    xyz_to_cam[r][c] = flat[r * 3 + c];
                }
            }
            true
        } else {
            false
        }
    } else {
        false
    };
    if !has_valid_cm {
        xyz_to_cam.copy_from_slice(&raw_img.xyz_to_cam[..3]);
    }
    let cam_to_srgb = compute_cam_to_srgb_matrix(xyz_to_cam);
    let orientation = rawler_orientation_to_exif(raw_img.orientation, bytes);

    Ok(Arc::new(RawBayerData {
        width: cw as u32,
        height: ch as u32,
        cfa_pattern,
        black_level: bl,
        white_level: wl,
        wb_coeffs,
        cam_to_srgb,
        orientation,
        pixels,
    }))
}

/// Extracts 14/16-bit Bayer sensor data from Camera RAW for `wgpu` DX12 Malvar-He-Cutler demosaicing.
pub fn extract_raw_bayer(bytes: &[u8]) -> Result<Arc<RawBayerData>, String> {
    let rawsource = RawSource::new_from_slice(bytes);
    let decoder = rawler::get_decoder(&rawsource)
        .map_err(|e| format!("rawler unsupported RAW format: {e}"))?;
    let params = RawDecodeParams::default();
    let raw_img = decoder
        .raw_image(&rawsource, &params, false)
        .map_err(|e| format!("rawler raw_image error: {e}"))?;
    build_bayer_from_raw_image(&raw_img, bytes)
}

/// Full Stage-2 RAW development (supports BOTH fast DX12 5×5 Malvar-He-Cutler Bayer demosaic
/// AND non-Bayer sensors such as Fujifilm X-Trans / 3-channel Linear DNG via `rawler::RawDevelop`),
/// with optical black crop, true D65 camera color matrix, and upright EXIF orientation!
pub fn develop_raw_stage2_full(
    gpu: Option<&GpuEngine>,
    bytes: &[u8],
    exposure_ev: f32,
) -> Result<(FastRasterOutput, Option<Arc<RawBayerData>>), String> {
    let rawsource = RawSource::new_from_slice(bytes);
    let decoder = rawler::get_decoder(&rawsource)
        .map_err(|e| format!("rawler unsupported RAW format: {e}"))?;
    let params = RawDecodeParams::default();
    let raw_img = decoder
        .raw_image(&rawsource, &params, false)
        .map_err(|e| format!("rawler raw_image error: {e}"))?;

    // Fast path: 2×2 RGB Bayer -> DX12 Malvar-He-Cutler (or matching Rayon CPU fallback)
    if let Ok(bayer) = build_bayer_from_raw_image(&raw_img, bytes) {
        let (raw_rgba, dec_name) = demosaic_raw_with_fallback(gpu, &bayer, exposure_ev);
        let (w, h, oriented) =
            apply_exif_orientation(raw_rgba, bayer.width, bayer.height, bayer.orientation);
        return Ok((
            FastRasterOutput {
                width: w,
                height: h,
                rgba: oriented,
                decoder_name: dec_name,
                bit_depth: raw_img.bps.clamp(8, 16) as u8,
                has_alpha: false,
            },
            Some(bayer),
        ));
    }

    // Non-Bayer path (Fuji X-Trans, 3-channel Linear DNG, 4-color sensors, Monochrome)
    let dev = RawDevelop::default();
    let inter = dev
        .develop_intermediate(&raw_img)
        .map_err(|e| format!("rawler RawDevelop error: {e}"))?;
    let dyn_img = inter
        .to_dynamic_image()
        .ok_or_else(|| "rawler RawDevelop returned empty image".to_string())?;
    let rgba = dyn_img.to_rgba8();
    let (rw, rh) = (rgba.width(), rgba.height());
    let orientation = rawler_orientation_to_exif(raw_img.orientation, bytes);
    let (w, h, oriented) = apply_exif_orientation(rgba.into_raw(), rw, rh, orientation);

    Ok((
        FastRasterOutput {
            width: w,
            height: h,
            rgba: oriented,
            decoder_name: "rawler-develop-full",
            bit_depth: raw_img.bps.clamp(8, 16) as u8,
            has_alpha: false,
        },
        None,
    ))
}

/// CPU fallback full RAW development using `rawler` + bilinear demosaic when GPU is unavailable.
pub fn decode_raw_stage2_cpu(
    bytes: &[u8],
    _path: &Path,
) -> Result<(FastRasterOutput, Option<Arc<RawBayerData>>), String> {
    develop_raw_stage2_full(None, bytes, 0.0)
}

/// Parallel `rayon` fast bilinear Bayer demosaic + camera color matrix + white-preserving highlight
/// shoulder + sRGB gamma fallback (exact color parity with `raw_demosaic.wgsl`).
pub fn cpu_demosaic_bayer(bayer: &RawBayerData, exposure_ev: f32) -> Vec<u8> {
    use rayon::prelude::*;

    let w = bayer.width as usize;
    let h = bayer.height as usize;
    let mut out = vec![255u8; w * h * 4];
    let exposure_mult = 2.0f32.powf(exposure_ev);

    let sample_norm = |x: usize, y: usize| -> f32 {
        let px = bayer.pixels[y * w + x] as f32;
        let idx = ((y & 1) << 1) | (x & 1);
        let bl = bayer.black_level[idx];
        let wl = (bayer.white_level[idx] - bl).max(1.0);
        ((px - bl) / wl).clamp(0.0, 1.0)
    };

    out.par_chunks_exact_mut(w * 4)
        .enumerate()
        .for_each(|(y, row)| {
            let ym = y.saturating_sub(1);
            let yp = (y + 1).min(h - 1);
            for x in 0..w {
                let xm = x.saturating_sub(1);
                let xp = (x + 1).min(w - 1);

                let px_phase = ((y & 1) << 1) | (x & 1);
                // 0=R, 1=G, 2=B depending on cfa_pattern
                let color = match bayer.cfa_pattern {
                    1 => [2, 1, 1, 0][px_phase], // BGGR
                    2 => [1, 0, 2, 1][px_phase], // GRBG
                    3 => [1, 2, 0, 1][px_phase], // GBRG
                    _ => [0, 1, 1, 2][px_phase], // RGGB
                };

                let c = sample_norm(x, y);
                let (r, g, b) = match color {
                    0 => {
                        let g = 0.25
                            * (sample_norm(xm, y)
                                + sample_norm(xp, y)
                                + sample_norm(x, ym)
                                + sample_norm(x, yp));
                        let b = 0.25
                            * (sample_norm(xm, ym)
                                + sample_norm(xp, ym)
                                + sample_norm(xm, yp)
                                + sample_norm(xp, yp));
                        (c, g, b)
                    }
                    2 => {
                        let r = 0.25
                            * (sample_norm(xm, ym)
                                + sample_norm(xp, ym)
                                + sample_norm(xm, yp)
                                + sample_norm(xp, yp));
                        let g = 0.25
                            * (sample_norm(xm, y)
                                + sample_norm(xp, y)
                                + sample_norm(x, ym)
                                + sample_norm(x, yp));
                        (r, g, c)
                    }
                    _ => {
                        let horiz_is_r = match bayer.cfa_pattern {
                            0 => (y & 1) == 0,
                            1 => (y & 1) == 1,
                            2 => (y & 1) == 0,
                            _ => (y & 1) == 1,
                        };
                        let h_avg = 0.5 * (sample_norm(xm, y) + sample_norm(xp, y));
                        let v_avg = 0.5 * (sample_norm(x, ym) + sample_norm(x, yp));
                        if horiz_is_r {
                            (h_avg, c, v_avg)
                        } else {
                            (v_avg, c, h_avg)
                        }
                    }
                };

                let rw = r.max(0.0) * bayer.wb_coeffs[0] * exposure_mult;
                let gw = g.max(0.0) * bayer.wb_coeffs[1] * exposure_mult;
                let bw = b.max(0.0) * bayer.wb_coeffs[2] * exposure_mult;

                // Camera-to-linear-sRGB matrix + white-preserving highlight shoulder (matches raw_demosaic.wgsl)
                let cm = &bayer.cam_to_srgb;
                let sr = (rw * cm[0][0] + gw * cm[0][1] + bw * cm[0][2]).max(0.0);
                let sg = (rw * cm[1][0] + gw * cm[1][1] + bw * cm[1][2]).max(0.0);
                let sb = (rw * cm[2][0] + gw * cm[2][1] + bw * cm[2][2]).max(0.0);

                let shoulder = |v: f32| -> f32 { (v * 1.12) / (1.0 + 0.12 * v) };

                // Fast sRGB gamma encoding
                let to_srgb = |v: f32| -> u8 {
                    let c = shoulder(v).clamp(0.0, 1.0);
                    let s = if c <= 0.0031308 {
                        c * 12.92
                    } else {
                        1.055 * c.powf(1.0 / 2.4) - 0.055
                    };
                    (s.clamp(0.0, 1.0) * 255.0).round() as u8
                };

                let d = x * 4;
                row[d] = to_srgb(sr);
                row[d + 1] = to_srgb(sg);
                row[d + 2] = to_srgb(sb);
                row[d + 3] = 255;
            }
        });

    out
}

/// Scans a RAW binary container for the largest embedded JPEG preview (`FF D8 FF` ... `FF D9`).
fn find_largest_embedded_jpeg(bytes: &[u8]) -> Option<&[u8]> {
    let mut best: Option<&[u8]> = None;
    let mut best_len = 16_384usize; // Ignore tiny 160x120 EXIF thumbnails when larger previews exist
    let mut i = 0usize;
    let limit = bytes.len().min(128 * 1024 * 1024);

    while i + 4 < limit {
        if bytes[i] == 0xFF && bytes[i + 1] == 0xD8 && bytes[i + 2] == 0xFF {
            // Walk JPEG markers cleanly to find true EOI without false positives
            let start = i;
            if let Some(end) = walk_jpeg_end(bytes, start) {
                let len = end - start;
                if len > best_len {
                    best_len = len;
                    best = Some(&bytes[start..end]);
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }

    best
}

fn walk_jpeg_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut pos = start + 2;
    let n = bytes.len();
    while pos + 2 <= n {
        if bytes[pos] != 0xFF {
            pos += 1;
            continue;
        }
        while pos < n && bytes[pos] == 0xFF {
            pos += 1;
        }
        if pos >= n {
            return None;
        }
        let marker = bytes[pos];
        pos += 1;
        if marker == 0xD9 {
            return Some(pos);
        }
        if marker == 0xD8 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            continue;
        }
        if pos + 2 > n {
            return None;
        }
        let seg_len = u16::from_be_bytes([bytes[pos], bytes[pos + 1]]) as usize;
        if seg_len < 2 || pos + seg_len > n {
            return None;
        }
        pos += seg_len;
        if marker == 0xDA {
            // Start of Scan: scan entropy-coded data until non-stuffed FF D9
            while pos + 1 < n {
                if bytes[pos] == 0xFF {
                    let next = bytes[pos + 1];
                    if next == 0xD9 {
                        return Some(pos + 2);
                    }
                    if next == 0x00 || (0xD0..=0xD7).contains(&next) {
                        pos += 2;
                        continue;
                    }
                }
                pos += 1;
            }
            return None;
        }
    }
    None
}
