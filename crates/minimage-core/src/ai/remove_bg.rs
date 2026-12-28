use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use fast_image_resize::images::{Image, ImageRef};
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};
use ort::value::Tensor;

use crate::ai::models::find_model_spec;
use crate::ai::session::AiSessionManager;
use crate::decoder::resize_rgba_simd;

pub struct RemoveBgMaskOutput {
    pub alpha_mask: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub inference_ms: f64,
    pub provider_label: String,
    pub model_name: String,
}

/// Runs offline ONNX saliency / foreground matting (`u2netp`, `silueta`, `isnet-general-use`, etc.)
/// and returns a full-resolution `width * height` 8-bit alpha mask ready for `wgpu` DX12 edge
/// decontamination and backdrop compositing.
pub fn run_remove_bg_mask(
    sessions: &mut AiSessionManager,
    models_dir: &Path,
    model_id: &str,
    rgba: &[u8],
    width: u32,
    height: u32,
    cancel_flag: &AtomicBool,
) -> Result<RemoveBgMaskOutput, String> {
    if cancel_flag.load(Ordering::Relaxed) {
        return Err("Cancelled".to_string());
    }
    let started = Instant::now();
    let spec = find_model_spec(model_id)
        .ok_or_else(|| format!("Unknown background removal model: {model_id}"))?;
    let target = spec.input_size.max(256);

    // 1. AVX2 SIMD resize to model input resolution (320x320 or 1024x1024)
    let resized = resize_rgba_simd(rgba, width, height, target, target)?;
    if cancel_flag.load(Ordering::Relaxed) {
        return Err("Cancelled".to_string());
    }

    // 2. Build NCHW [1, 3, target, target] normalized float32 tensor
    let hw = (target as usize) * (target as usize);
    let mut tensor_data = vec![0.0f32; 3 * hw];
    let (mean, std) = if spec.norm_mode == "isnet" {
        ([0.5f32, 0.5, 0.5], [1.0f32, 1.0, 1.0])
    } else {
        ([0.485f32, 0.456, 0.406], [0.229f32, 0.224, 0.225])
    };

    for i in 0..hw {
        let p = i * 4;
        let r = resized[p] as f32 / 255.0;
        let g = resized[p + 1] as f32 / 255.0;
        let b = resized[p + 2] as f32 / 255.0;
        tensor_data[i] = (r - mean[0]) / std[0];
        tensor_data[hw + i] = (g - mean[1]) / std[1];
        tensor_data[2 * hw + i] = (b - mean[2]) / std[2];
    }

    let input_tensor = Tensor::from_array((
        [1usize, 3, target as usize, target as usize],
        tensor_data.into_boxed_slice(),
    ))
    .map_err(|e| format!("Failed creating AI matting tensor: {e}"))?;

    if cancel_flag.load(Ordering::Relaxed) {
        return Err("Cancelled".to_string());
    }

    // 3. Run offline ONNX inference (DirectML GPU or CPU fallback)
    let loaded = sessions.get_or_load(models_dir, model_id)?;
    let provider_label = loaded.provider_label.clone();

    if cancel_flag.load(Ordering::Relaxed) {
        return Err("Cancelled".to_string());
    }

    let outputs = loaded
        .session
        .run(ort::inputs![input_tensor])
        .map_err(|e| format!("ONNX background removal inference failed: {e}"))?;

    if cancel_flag.load(Ordering::Relaxed) {
        return Err("Cancelled".to_string());
    }

    let (shape, raw_out) = outputs[0]
        .try_extract_tensor::<f32>()
        .map_err(|e| format!("Failed extracting matting mask tensor: {e}"))?;

    let (mask_h, mask_w) = match shape.len() {
        4 => (
            shape[2].max(1) as u32,
            shape[3].max(1) as u32,
        ),
        3 => (
            shape[1].max(1) as u32,
            shape[2].max(1) as u32,
        ),
        2 => (
            shape[0].max(1) as u32,
            shape[1].max(1) as u32,
        ),
        _ => (target, target),
    };

    let mask_px = (mask_w as usize).saturating_mul(mask_h as usize);
    if mask_px == 0 || raw_out.len() < mask_px {
        return Err("ONNX matting model returned an undersized or empty mask tensor".to_string());
    }
    let slice = &raw_out[..mask_px];
    let small_mask = normalize_saliency_mask(slice);

    // 4. Smoothly upscale alpha matte to full image resolution via AVX2 SIMD
    let alpha_mask = if mask_w == width && mask_h == height {
        small_mask
    } else {
        let src = ImageRef::new(mask_w, mask_h, &small_mask, PixelType::U8)
            .map_err(|e| format!("Mask resize src error: {e}"))?;
        let mut dst = Image::new(width, height, PixelType::U8);
        let mut resizer = Resizer::new();
        resizer
            .resize(
                &src,
                &mut dst,
                &ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::CatmullRom)),
            )
            .map_err(|e| format!("Mask resize error: {e}"))?;
        dst.into_vec()
    };

    Ok(RemoveBgMaskOutput {
        alpha_mask,
        width,
        height,
        inference_ms: started.elapsed().as_secs_f64() * 1000.0,
        provider_label,
        model_name: spec.name,
    })
}

/// Converts model saliency output (either raw logits or `[0, 1]` probabilities) into 8-bit alpha
/// without amplifying uniform background noise via blind min-max stretching.
pub fn normalize_saliency_mask(slice: &[f32]) -> Vec<u8> {
    let mut min_v = f32::INFINITY;
    let mut max_v = f32::NEG_INFINITY;
    for &v in slice {
        if v.is_finite() {
            if v < min_v {
                min_v = v;
            }
            if v > max_v {
                max_v = v;
            }
        }
    }

    let needs_sigmoid = min_v.is_finite() && max_v.is_finite() && (min_v < -0.15 || max_v > 1.15);
    let mut small_mask = vec![0u8; slice.len()];
    if needs_sigmoid {
        for (i, &v) in slice.iter().enumerate() {
            let safe = if v.is_finite() { v.clamp(-20.0, 20.0) } else { 0.0 };
            let s = 1.0 / (1.0 + (-safe).exp());
            small_mask[i] = (s.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    } else {
        for (i, &v) in slice.iter().enumerate() {
            let safe = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
            small_mask[i] = (safe * 255.0).round() as u8;
        }
    }
    small_mask
}
