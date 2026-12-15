use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

use crate::decoder::orientation::{apply_exif_orientation, read_exif_orientation};

pub struct FastRasterOutput {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub decoder_name: &'static str,
    pub bit_depth: u8,
    pub has_alpha: bool,
}

/// Decodes JPEG using AVX2-accelerated `zune-jpeg` directly to RGBA8 (typical 4K decode: 2–5 ms),
/// with automatic fallback to `image` crate for exotic CMYK / 12-bit / non-standard JPEGs.
pub fn decode_jpeg_fast(bytes: &[u8]) -> Result<FastRasterOutput, String> {
    let zune_res = (|| -> Result<(u32, u32, Vec<u8>), String> {
        let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
        let mut decoder = JpegDecoder::new_with_options(bytes, options);
        decoder
            .decode_headers()
            .map_err(|e| format!("zune-jpeg header error: {e}"))?;
        let info = decoder
            .info()
            .ok_or_else(|| "zune-jpeg missing dimensions".to_string())?;
        let raw_w = info.width as u32;
        let raw_h = info.height as u32;
        let rgba = decoder
            .decode()
            .map_err(|e| format!("zune-jpeg decode error: {e}"))?;
        Ok((raw_w, raw_h, rgba))
    })();

    let (raw_w, raw_h, rgba, decoder_name) = match zune_res {
        Ok((w, h, px)) => (w, h, px, "zune-jpeg-avx2"),
        Err(zune_err) => {
            let dyn_img = image::load_from_memory(bytes)
                .map_err(|e| format!("{zune_err}; jpeg fallback failed: {e}"))?;
            let img = dyn_img.to_rgba8();
            (img.width(), img.height(), img.into_raw(), "image-jpeg")
        }
    };

    let orientation = read_exif_orientation(bytes);
    let (w, h, oriented) = apply_exif_orientation(rgba, raw_w, raw_h, orientation);

    Ok(FastRasterOutput {
        width: w,
        height: h,
        rgba: oriented,
        decoder_name,
        bit_depth: 8,
        has_alpha: false,
    })
}

/// Decodes PNG using SIMD-accelerated `zune-png` directly to RGBA8 (with safe fallback to `image`
/// crate for interlaced/exotic PNGs and full PNG `eXIf` orientation support).
pub fn decode_png_fast(bytes: &[u8]) -> Result<FastRasterOutput, String> {
    let zune_res = (|| -> Result<(u32, u32, Vec<u8>, u8, bool), String> {
        let opts = zune_png::zune_core::options::DecoderOptions::default()
            .png_set_add_alpha_channel(true)
            .png_set_strip_to_8bit(true);
        let mut decoder = zune_png::PngDecoder::new_with_options(bytes, opts);
        decoder
            .decode_headers()
            .map_err(|e| format!("zune-png header error: {e}"))?;
        let (w, h) = decoder
            .get_dimensions()
            .ok_or_else(|| "zune-png missing dimensions".to_string())?;
        let cs = decoder
            .get_colorspace()
            .unwrap_or(zune_png::zune_core::colorspace::ColorSpace::RGBA);
        let bit_depth = decoder
            .get_depth()
            .map(|d| d.bit_size() as u8)
            .unwrap_or(8);

        let raw = decoder
            .decode_raw()
            .map_err(|e| format!("zune-png decode error: {e}"))?;

        let expected_px = w.saturating_mul(h);
        let (rgba, has_alpha) = match cs {
            zune_png::zune_core::colorspace::ColorSpace::RGBA => (raw, true),
            zune_png::zune_core::colorspace::ColorSpace::RGB => {
                let mut out = Vec::with_capacity(expected_px * 4);
                for c in raw.as_chunks::<3>().0 {
                    out.extend_from_slice(&[c[0], c[1], c[2], 255]);
                }
                (out, false)
            }
            zune_png::zune_core::colorspace::ColorSpace::LumaA => {
                let mut out = Vec::with_capacity(expected_px * 4);
                for c in raw.as_chunks::<2>().0 {
                    out.extend_from_slice(&[c[0], c[0], c[0], c[1]]);
                }
                (out, true)
            }
            zune_png::zune_core::colorspace::ColorSpace::Luma => {
                let mut out = Vec::with_capacity(expected_px * 4);
                for &g in &raw {
                    out.extend_from_slice(&[g, g, g, 255]);
                }
                (out, false)
            }
            _ => return Err("Exotic PNG colorspace -> fallback".to_string()),
        };
        Ok((w as u32, h as u32, rgba, bit_depth, has_alpha))
    })();

    let (raw_w, raw_h, rgba, bit_depth, has_alpha, decoder_name) = match zune_res {
        Ok((w, h, px, bd, ha)) => (w, h, px, bd, ha, "zune-png-simd"),
        Err(zune_err) => {
            let dyn_img = image::load_from_memory(bytes)
                .map_err(|e| format!("{zune_err}; png fallback error: {e}"))?;
            let ha = dyn_img.color().has_alpha();
            let img = dyn_img.to_rgba8();
            (img.width(), img.height(), img.into_raw(), 8, ha, "image-png")
        }
    };

    let orientation = read_exif_orientation(bytes);
    let (w, h, oriented) = apply_exif_orientation(rgba, raw_w, raw_h, orientation);

    Ok(FastRasterOutput {
        width: w,
        height: h,
        rgba: oriented,
        decoder_name,
        bit_depth,
        has_alpha,
    })
}

/// Decodes WebP using SIMD `libwebp` directly with parallel RGB->RGBA expansion when opaque.
pub fn decode_webp_fast(bytes: &[u8]) -> Result<FastRasterOutput, String> {
    if let Some(decoded) = webp::Decoder::new(bytes).decode() {
        let w = decoded.width();
        let h = decoded.height();
        let has_alpha = decoded.is_alpha();
        let rgba = if has_alpha {
            decoded.to_vec()
        } else {
            use rayon::prelude::*;
            let src = &*decoded;
            let mut out = vec![255u8; (w as usize) * (h as usize) * 4];
            let row_src = (w as usize) * 3;
            let row_dst = (w as usize) * 4;
            out.par_chunks_exact_mut(row_dst)
                .zip(src.par_chunks_exact(row_src))
                .for_each(|(dst_r, src_r)| {
                    for (d, s) in dst_r
                        .as_chunks_mut::<4>()
                        .0
                        .iter_mut()
                        .zip(src_r.as_chunks::<3>().0.iter())
                    {
                        d[0] = s[0];
                        d[1] = s[1];
                        d[2] = s[2];
                    }
                });
            out
        };
        let orientation = read_exif_orientation(bytes);
        let (ow, oh, oriented) = apply_exif_orientation(rgba, w, h, orientation);
        return Ok(FastRasterOutput {
            width: ow,
            height: oh,
            rgba: oriented,
            decoder_name: "libwebp-simd",
            bit_depth: 8,
            has_alpha,
        });
    }

    // Fallback for animated WebP (first frame)
    let dyn_img =
        image::load_from_memory(bytes).map_err(|e| format!("WebP decode failed: {e}"))?;
    let img = dyn_img.to_rgba8();
    let (rw, rh) = (img.width(), img.height());
    let orientation = read_exif_orientation(bytes);
    let (ow, oh, oriented) = apply_exif_orientation(img.into_raw(), rw, rh, orientation);
    Ok(FastRasterOutput {
        width: ow,
        height: oh,
        rgba: oriented,
        decoder_name: "image-webp-anim",
        bit_depth: 8,
        has_alpha: true,
    })
}

/// Decodes JPEG XL using pure-Rust `jxl-oxide`.
pub fn decode_jxl_fast(bytes: &[u8]) -> Result<FastRasterOutput, String> {
    let image = jxl_oxide::JxlImage::builder()
        .read(std::io::Cursor::new(bytes))
        .map_err(|e| format!("JXL header error: {e}"))?;
    let render = image
        .render_frame(0)
        .map_err(|e| format!("JXL render error: {e}"))?;
    let fb = render.image_all_channels();
    let w = fb.width() as u32;
    let h = fb.height() as u32;
    let ch = fb.channels();
    let buf = fb.buf();
    let px_count = (w as usize) * (h as usize);
    let mut rgba = vec![255u8; px_count * 4];

    for i in 0..px_count {
        let base = i * ch;
        let d = i * 4;
        if ch >= 3 {
            rgba[d] = (buf[base].clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[d + 1] = (buf[base + 1].clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[d + 2] = (buf[base + 2].clamp(0.0, 1.0) * 255.0).round() as u8;
            if ch >= 4 {
                rgba[d + 3] = (buf[base + 3].clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        } else if ch >= 1 {
            let g = (buf[base].clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[d] = g;
            rgba[d + 1] = g;
            rgba[d + 2] = g;
            if ch == 2 {
                rgba[d + 3] = (buf[base + 1].clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
    }

    Ok(FastRasterOutput {
        width: w,
        height: h,
        rgba,
        decoder_name: "jxl-oxide",
        bit_depth: 8,
        has_alpha: ch == 2 || ch >= 4,
    })
}

/// Renders SVG crisply up to 2048px longest side using pure-Rust `resvg` with system fonts loaded.
pub fn decode_svg_fast(bytes: &[u8]) -> Result<FastRasterOutput, String> {
    let mut opt = resvg::usvg::Options::default();
    opt.fontdb_mut().load_system_fonts();
    let tree =
        resvg::usvg::Tree::from_data(bytes, &opt).map_err(|e| format!("SVG parse error: {e}"))?;
    let sz = tree.size();
    let max_dim = 2048.0f32;
    let scale = (max_dim / sz.width().max(sz.height()).max(1.0)).clamp(1.0, 8.0);
    let w = (sz.width() * scale).round().max(1.0) as u32;
    let h = (sz.height() * scale).round().max(1.0) as u32;

    let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h)
        .ok_or_else(|| "Failed allocating SVG pixmap".to_string())?;
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    // Un-premultiply tiny_skia premultiplied RGBA -> straight RGBA
    let mut rgba = pixmap.take();
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = px[3] as u32;
        if a > 0 && a < 255 {
            px[0] = ((px[0] as u32 * 255) / a).min(255) as u8;
            px[1] = ((px[1] as u32 * 255) / a).min(255) as u8;
            px[2] = ((px[2] as u32 * 255) / a).min(255) as u8;
        }
    }

    Ok(FastRasterOutput {
        width: w,
        height: h,
        rgba,
        decoder_name: "resvg-vector",
        bit_depth: 8,
        has_alpha: true,
    })
}

/// Generic fallback decoder via `image` crate (TIFF, BMP, GIF, ICO, TGA, QOI).
pub fn decode_generic_fast(bytes: &[u8]) -> Result<FastRasterOutput, String> {
    let dyn_img =
        image::load_from_memory(bytes).map_err(|e| format!("Generic image decode error: {e}"))?;
    let has_alpha = dyn_img.color().has_alpha();
    let img = dyn_img.to_rgba8();
    let raw_w = img.width();
    let raw_h = img.height();
    let orientation = read_exif_orientation(bytes);
    let (w, h, oriented) = apply_exif_orientation(img.into_raw(), raw_w, raw_h, orientation);
    Ok(FastRasterOutput {
        width: w,
        height: h,
        rgba: oriented,
        decoder_name: "image-crate",
        bit_depth: 8,
        has_alpha,
    })
}
