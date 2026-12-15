use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use ort::value::Tensor;
use serde::{Deserialize, Serialize};

use crate::ai::models::find_model_spec;
use crate::ai::session::AiSessionManager;
use crate::decoder::resize_rgba_simd;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SharpenMode {
    /// Neural AI deblur & detail recovery preserving original dimensions (blendable 0..100%)
    Sharpen1x,
    /// Neural AI 2x Super-Resolution
    Upscale2x,
    /// Neural AI 4x Super-Resolution
    Upscale4x,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiTileProgress {
    pub task_id: String,
    pub tile_done: usize,
    pub tile_total: usize,
    pub percent: f32,
    pub elapsed_ms: f64,
}

pub struct SharpenSrOutput {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub inference_ms: f64,
    pub provider_label: String,
    pub tiles_processed: usize,
}

/// Computes overlapping tile grid rectangles covering `(width, height)`.
pub fn compute_tile_grid(
    width: u32,
    height: u32,
    tile_size: u32,
    overlap: u32,
) -> Vec<(u32, u32, u32, u32)> {
    let ts = tile_size.max(64);
    let ov = overlap.min(ts / 4);
    let step = (ts - ov).max(32);

    let mut xs = Vec::new();
    let mut x = 0u32;
    loop {
        let w = ts.min(width.saturating_sub(x));
        xs.push((x, w));
        if x + w >= width {
            break;
        }
        x += step;
        if x + ts > width && width > ts {
            x = width - ts;
        }
    }

    let mut ys = Vec::new();
    let mut y = 0u32;
    loop {
        let h = ts.min(height.saturating_sub(y));
        ys.push((y, h));
        if y + h >= height {
            break;
        }
        y += step;
        if y + ts > height && height > ts {
            y = height - ts;
        }
    }

    let mut tiles = Vec::with_capacity(xs.len() * ys.len());
    for &(ty, th) in &ys {
        for &(tx, tw) in &xs {
            tiles.push((tx, ty, tw, th));
        }
    }
    tiles
}

/// Hard safety ceiling preventing multi-gigabyte RAM OOM and DX12 texture crashes (>16384px).
pub const MAX_SR_OUTPUT_DIM: u32 = 16_384;
pub const MAX_SR_OUTPUT_PIXELS: u64 = 100_000_000; // 100 MP (~1.6 GB peak accumulator)

pub fn validate_sr_target_dimensions(
    width: u32,
    height: u32,
    mode: SharpenMode,
) -> Result<(u32, u32), String> {
    if width == 0 || height == 0 {
        return Err("Invalid zero-dimension image for AI Sharpen/SR".to_string());
    }
    let scale = match mode {
        SharpenMode::Sharpen1x => 1u32,
        SharpenMode::Upscale2x => 2u32,
        SharpenMode::Upscale4x => 4u32,
    };
    let dst_w = width
        .checked_mul(scale)
        .ok_or_else(|| "Target AI SR width overflow".to_string())?;
    let dst_h = height
        .checked_mul(scale)
        .ok_or_else(|| "Target AI SR height overflow".to_string())?;
    let dst_px = (dst_w as u64).saturating_mul(dst_h as u64);

    if dst_w > MAX_SR_OUTPUT_DIM || dst_h > MAX_SR_OUTPUT_DIM || dst_px > MAX_SR_OUTPUT_PIXELS {
        return Err(format!(
            "Target {scale}x output ({dst_w}×{dst_h}, {:.1} MP) exceeds safe RAM/GPU ceiling ({MAX_SR_OUTPUT_DIM}px / 100 MP). Please use 1x Sharpen or 2x SR instead.",
            dst_px as f64 / 1_000_000.0
        ));
    }
    Ok((dst_w, dst_h))
}

/// Runs overlapping tiled offline ONNX Super-Resolution / AI Sharpening (`realesr-general-x4v3`)
/// with linear feather seam blending and target-resolution accumulation (up to 16× lower RAM usage
/// for `Sharpen1x` and 4× lower for `Upscale2x`), preventing VRAM & RAM OOM on 24MP–50MP photos.
#[allow(clippy::too_many_arguments)]
pub fn run_ai_sharpen_sr<F>(
    sessions: &mut AiSessionManager,
    models_dir: &Path,
    model_id: &str,
    task_id: &str,
    rgba: &[u8],
    width: u32,
    height: u32,
    mode: SharpenMode,
    strength: f32,
    cancel_flag: Arc<AtomicBool>,
    on_progress: F,
) -> Result<SharpenSrOutput, String>
where
    F: Fn(AiTileProgress),
{
    let started = Instant::now();
    let _spec = find_model_spec(model_id)
        .ok_or_else(|| format!("Unknown AI sharpen model: {model_id}"))?;

    let (target_w, target_h) = validate_sr_target_dimensions(width, height, mode)?;
    let target_scale: u32 = match mode {
        SharpenMode::Sharpen1x => 1,
        SharpenMode::Upscale2x => 2,
        SharpenMode::Upscale4x => 4,
    };

    let tile_size = 256u32;
    let overlap = 24u32;
    let tiles = compute_tile_grid(width, height, tile_size, overlap);
    let tile_total = tiles.len().max(1);

    let loaded = sessions.get_or_load(models_dir, model_id)?;
    let provider_label = loaded.provider_label.clone();

    let dst_px = (target_w as usize) * (target_h as usize);
    let mut accum_rgb = vec![0.0f32; dst_px * 3];
    let mut accum_w = vec![0.0f32; dst_px];

    for (idx, &(tx, ty, tw, th)) in tiles.iter().enumerate() {
        if cancel_flag.load(Ordering::Relaxed) {
            return Err("AI Sharpen cancelled by user".to_string());
        }

        // Pad tiny edge tiles to multiples of 4 (min 16) via edge clamping so strict ONNX graphs never fail
        let pad_w = tw.max(16).div_ceil(4) * 4;
        let pad_h = th.max(16).div_ceil(4) * 4;
        let hw = (pad_w as usize) * (pad_h as usize);
        let mut tile_in = vec![0.0f32; 3 * hw];
        for y in 0..pad_h as usize {
            let sy = (ty as usize + y.min(th as usize - 1)).min(height as usize - 1);
            let src_row = sy * (width as usize) * 4;
            for x in 0..pad_w as usize {
                let sx = (tx as usize + x.min(tw as usize - 1)).min(width as usize - 1);
                let s = src_row + sx * 4;
                let dst_i = y * (pad_w as usize) + x;
                tile_in[dst_i] = rgba[s] as f32 / 255.0;
                tile_in[hw + dst_i] = rgba[s + 1] as f32 / 255.0;
                tile_in[2 * hw + dst_i] = rgba[s + 2] as f32 / 255.0;
            }
        }

        let input_tensor = Tensor::from_array((
            [1usize, 3, pad_h as usize, pad_w as usize],
            tile_in.into_boxed_slice(),
        ))
        .map_err(|e| format!("Failed creating SR tile tensor: {e}"))?;

        let outputs = loaded
            .session
            .run(ort::inputs![input_tensor])
            .map_err(|e| format!("ONNX SR tile inference error: {e}"))?;

        let (shape, out_slice) = outputs[0]
            .try_extract_tensor::<f32>()
            .map_err(|e| format!("Failed extracting SR tile output: {e}"))?;

        let raw_out_h = shape.get(2).copied().unwrap_or(pad_h as i64).max(1) as u32;
        let raw_out_w = shape.get(3).copied().unwrap_or(pad_w as i64).max(1) as u32;
        let raw_out_hw = (raw_out_w as usize).saturating_mul(raw_out_h as usize);
        if raw_out_hw == 0 || out_slice.len() < 3 * raw_out_hw {
            return Err("ONNX SR model output tensor does not match NCHW RGB layout".to_string());
        }

        let model_scale_x = (raw_out_w / pad_w.max(1)).max(1);
        let model_scale_y = (raw_out_h / pad_h.max(1)).max(1);
        let valid_w = (tw * model_scale_x).min(raw_out_w);
        let valid_h = (th * model_scale_y).min(raw_out_h);

        // Convert valid unpadded tile output to RGBA8, then resize per-tile directly to target scale!
        let mut tile_rgba = vec![255u8; (valid_w as usize) * (valid_h as usize) * 4];
        for y in 0..valid_h as usize {
            let row_o = y * (raw_out_w as usize);
            let row_d = y * (valid_w as usize) * 4;
            for x in 0..valid_w as usize {
                let si = row_o + x;
                let di = row_d + x * 4;
                tile_rgba[di] = (out_slice[si].clamp(0.0, 1.0) * 255.0).round() as u8;
                tile_rgba[di + 1] =
                    (out_slice[raw_out_hw + si].clamp(0.0, 1.0) * 255.0).round() as u8;
                tile_rgba[di + 2] =
                    (out_slice[2 * raw_out_hw + si].clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }

        let dst_tw = (tw * target_scale).max(1);
        let dst_th = (th * target_scale).max(1);
        let tile_target = if valid_w == dst_tw && valid_h == dst_th {
            tile_rgba
        } else {
            resize_rgba_simd(&tile_rgba, valid_w, valid_h, dst_tw, dst_th)?
        };

        let feather = ((overlap * target_scale) as f32).max(4.0);
        let ox_base = (tx * target_scale) as usize;
        let oy_base = (ty * target_scale) as usize;

        for y in 0..dst_th as usize {
            let gy = oy_base + y;
            if gy >= target_h as usize {
                continue;
            }
            let wy = edge_feather_weight(
                y as f32,
                dst_th as f32,
                feather,
                ty == 0,
                ty + th >= height,
            );

            for x in 0..dst_tw as usize {
                let gx = ox_base + x;
                if gx >= target_w as usize {
                    continue;
                }
                let wx = edge_feather_weight(
                    x as f32,
                    dst_tw as f32,
                    feather,
                    tx == 0,
                    tx + tw >= width,
                );
                let w = (wx * wy).max(1e-4);

                let ti = (y * (dst_tw as usize) + x) * 4;
                let r = tile_target[ti] as f32 / 255.0;
                let g = tile_target[ti + 1] as f32 / 255.0;
                let b = tile_target[ti + 2] as f32 / 255.0;

                let gi = gy * (target_w as usize) + gx;
                let g3 = gi * 3;
                accum_rgb[g3] += r * w;
                accum_rgb[g3 + 1] += g * w;
                accum_rgb[g3 + 2] += b * w;
                accum_w[gi] += w;
            }
        }

        let done = idx + 1;
        on_progress(AiTileProgress {
            task_id: task_id.to_string(),
            tile_done: done,
            tile_total,
            percent: (done as f32 / tile_total as f32) * 100.0,
            elapsed_ms: started.elapsed().as_secs_f64() * 1000.0,
        });
    }

    // Resolve normalized target RGBA buffer
    let mut final_rgba = vec![255u8; dst_px * 4];
    for (i, (&w_raw, dst)) in accum_w
        .iter()
        .zip(final_rgba.as_chunks_mut::<4>().0.iter_mut())
        .enumerate()
    {
        let w = w_raw.max(1e-5);
        let s = i * 3;
        dst[0] = ((accum_rgb[s] / w).clamp(0.0, 1.0) * 255.0).round() as u8;
        dst[1] = ((accum_rgb[s + 1] / w).clamp(0.0, 1.0) * 255.0).round() as u8;
        dst[2] = ((accum_rgb[s + 2] / w).clamp(0.0, 1.0) * 255.0).round() as u8;
        dst[3] = 255;
    }

    // Strength blending (0..=1.0) now works consistently across 1x, 2x, AND 4x modes,
    // and preserves transparency cleanly!
    let blend = strength.clamp(0.0, 1.0);
    let has_trans = rgba.as_chunks::<4>().0.iter().any(|p| p[3] < 255);
    if blend < 0.995 || has_trans {
        let base_ref = if target_w == width && target_h == height {
            std::borrow::Cow::Borrowed(rgba)
        } else {
            std::borrow::Cow::Owned(resize_rgba_simd(rgba, width, height, target_w, target_h)?)
        };
        for (dst, orig) in final_rgba
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(base_ref.as_chunks::<4>().0.iter())
        {
            if blend < 0.995 {
                dst[0] = (orig[0] as f32 * (1.0 - blend) + dst[0] as f32 * blend).round() as u8;
                dst[1] = (orig[1] as f32 * (1.0 - blend) + dst[1] as f32 * blend).round() as u8;
                dst[2] = (orig[2] as f32 * (1.0 - blend) + dst[2] as f32 * blend).round() as u8;
            }
            dst[3] = orig[3];
        }
    }

    Ok(SharpenSrOutput {
        rgba: final_rgba,
        width: target_w,
        height: target_h,
        inference_ms: started.elapsed().as_secs_f64() * 1000.0,
        provider_label,
        tiles_processed: tile_total,
    })
}

fn edge_feather_weight(
    pos: f32,
    len: f32,
    feather: f32,
    at_start_edge: bool,
    at_end_edge: bool,
) -> f32 {
    let w_left = if at_start_edge {
        1.0
    } else {
        ((pos + 1.0) / feather).clamp(0.0, 1.0)
    };
    let w_right = if at_end_edge {
        1.0
    } else {
        ((len - pos) / feather).clamp(0.0, 1.0)
    };
    w_left.min(w_right)
}

/// Instant zero-download local unsharp mask enhancement (used if user triggers quick optical sharpen
/// before downloading an ONNX SR model, or as subtle finishing crispness).
pub fn optical_unsharp_mask(rgba: &[u8], width: u32, height: u32, amount: f32) -> Vec<u8> {
    use rayon::prelude::*;

    let w = width as usize;
    let h = height as usize;
    let k = amount.clamp(0.0, 2.5);
    let mut out = vec![0u8; w * h * 4];

    out.par_chunks_exact_mut(w * 4)
        .enumerate()
        .for_each(|(y, row)| {
            let ym = y.saturating_sub(1);
            let yp = (y + 1).min(h - 1);
            for x in 0..w {
                let xm = x.saturating_sub(1);
                let xp = (x + 1).min(w - 1);
                let idx = (y * w + x) * 4;
                for c in 0..3 {
                    let center = rgba[idx + c] as f32;
                    let blur = (rgba[(ym * w + xm) * 4 + c] as f32
                        + 2.0 * rgba[(ym * w + x) * 4 + c] as f32
                        + rgba[(ym * w + xp) * 4 + c] as f32
                        + 2.0 * rgba[(y * w + xm) * 4 + c] as f32
                        + 4.0 * center
                        + 2.0 * rgba[(y * w + xp) * 4 + c] as f32
                        + rgba[(yp * w + xm) * 4 + c] as f32
                        + 2.0 * rgba[(yp * w + x) * 4 + c] as f32
                        + rgba[(yp * w + xp) * 4 + c] as f32)
                        / 16.0;
                    let sharp = center + k * (center - blur);
                    row[x * 4 + c] = sharp.clamp(0.0, 255.0).round() as u8;
                }
                row[x * 4 + 3] = rgba[idx + 3];
            }
        });
    out
}
