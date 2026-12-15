use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType as PngFilter, PngEncoder};
use image::{ExtendedColorType, ImageEncoder};
use img_parts::jpeg::Jpeg;
use img_parts::png::Png;
use img_parts::webp::WebP;
use img_parts::{Bytes, ImageEXIF, ImageICC};
use rgb::FromSlice;
use serde::{Deserialize, Serialize};

use crate::decoder::orientation::read_exif_orientation;
use crate::decoder::resize_rgba_simd;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    Webp,
    Avif,
    Jpeg,
    Png,
}

impl OutputFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Webp => "webp",
            Self::Avif => "avif",
            Self::Jpeg => "jpg",
            Self::Png => "png",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EncodeOptions {
    pub format: OutputFormat,
    /// 1..=100
    pub quality: f32,
    pub lossless: bool,
    /// AVIF speed 1 (slowest/smallest) ..= 10 (fastest)
    pub avif_speed: u8,
    /// Optional longest-edge resize cap (None or 0 = original size)
    pub max_dimension: Option<u32>,
    /// Optional percentage scale (e.g. 50 = 50%, None = 100%)
    pub scale_percent: Option<u32>,
    /// Strip EXIF/GPS/XMP/IPTC (default true). When false, preserves EXIF & ICC on JPEG/PNG/WebP.
    pub strip_metadata: bool,
    /// Optional thread cap per AVIF encode (set to Some(1) inside parallel batch pools to avoid oversubscription)
    #[serde(default)]
    pub avif_threads: Option<usize>,
}

impl Default for EncodeOptions {
    fn default() -> Self {
        Self {
            format: OutputFormat::Webp,
            quality: 82.0,
            lossless: false,
            avif_speed: 6,
            max_dimension: None,
            scale_percent: None,
            strip_metadata: true,
            avif_threads: None,
        }
    }
}

pub struct EncodedBuffer {
    pub bytes: Vec<u8>,
    pub out_width: u32,
    pub out_height: u32,
}

/// Computes target dimensions given optional max_dimension or scale_percent while preserving aspect ratio.
pub fn compute_target_size(
    src_w: u32,
    src_h: u32,
    max_dimension: Option<u32>,
    scale_percent: Option<u32>,
) -> (u32, u32) {
    let mut w = src_w.max(1) as f64;
    let mut h = src_h.max(1) as f64;

    if let Some(pct) = scale_percent {
        if pct > 0 && pct < 100 {
            let s = pct as f64 / 100.0;
            w *= s;
            h *= s;
        }
    }

    if let Some(max_dim) = max_dimension {
        if max_dim >= 32 {
            let longest = w.max(h);
            if longest > max_dim as f64 {
                let s = max_dim as f64 / longest;
                w *= s;
                h *= s;
            }
        }
    }

    (w.round().max(1.0) as u32, h.round().max(1.0) as u32)
}

/// Encodes an RGBA8 image into WebP (SIMD libwebp), AVIF (pure-Rust rav1e/ravif), JPEG, or PNG.
/// Properly alpha-composites transparent pixels over white when encoding to opaque JPEG.
pub fn encode_rgba_buffer(
    rgba: &[u8],
    src_w: u32,
    src_h: u32,
    opts: &EncodeOptions,
) -> Result<EncodedBuffer, String> {
    let (dst_w, dst_h) =
        compute_target_size(src_w, src_h, opts.max_dimension, opts.scale_percent);

    let owned_resized;
    let pixels: &[u8] = if dst_w != src_w || dst_h != src_h {
        owned_resized = resize_rgba_simd(rgba, src_w, src_h, dst_w, dst_h)?;
        &owned_resized
    } else {
        rgba
    };

    let quality = opts.quality.clamp(1.0, 100.0);

    let bytes = match opts.format {
        OutputFormat::Webp => {
            let encoder = webp::Encoder::from_rgba(pixels, dst_w, dst_h);
            let mem = if opts.lossless {
                encoder.encode_lossless()
            } else {
                encoder.encode(quality)
            };
            mem.to_vec()
        }
        OutputFormat::Avif => {
            let rgba_slice = pixels.as_rgba();
            let img = ravif::Img::new(rgba_slice, dst_w as usize, dst_h as usize);
            let speed = opts.avif_speed.clamp(1, 10);
            let enc = ravif::Encoder::new()
                .with_quality(if opts.lossless { 100.0 } else { quality })
                .with_alpha_quality(if opts.lossless { 100.0 } else { quality })
                .with_speed(speed)
                .with_num_threads(opts.avif_threads.or(Some(2)))
                .with_internal_color_model(if opts.lossless {
                    ravif::ColorModel::RGB
                } else {
                    ravif::ColorModel::YCbCr
                });
            let res = enc
                .encode_rgba(img)
                .map_err(|e| format!("AVIF encode error: {e}"))?;
            res.avif_file
        }
        OutputFormat::Jpeg => {
            // Composite semi-transparent/cutout alpha cleanly over white (255,255,255)
            // so removed cutout backgrounds NEVER bleed back into opaque JPEG!
            let mut rgb = Vec::with_capacity((dst_w as usize) * (dst_h as usize) * 3);
            for px in pixels.as_chunks::<4>().0 {
                let a = px[3] as u32;
                if a == 255 {
                    rgb.extend_from_slice(&[px[0], px[1], px[2]]);
                } else if a == 0 {
                    rgb.extend_from_slice(&[255, 255, 255]);
                } else {
                    let inv = 255 - a;
                    rgb.push(((px[0] as u32 * a + 255 * inv + 127) / 255) as u8);
                    rgb.push(((px[1] as u32 * a + 255 * inv + 127) / 255) as u8);
                    rgb.push(((px[2] as u32 * a + 255 * inv + 127) / 255) as u8);
                }
            }
            let mut out = Vec::new();
            let mut enc = JpegEncoder::new_with_quality(&mut out, quality.round() as u8);
            enc.encode(&rgb, dst_w, dst_h, ExtendedColorType::Rgb8)
                .map_err(|e| format!("JPEG encode error: {e}"))?;
            out
        }
        OutputFormat::Png => {
            let mut out = Vec::new();
            let comp = if opts.lossless {
                CompressionType::Best
            } else {
                CompressionType::Fast
            };
            let enc = PngEncoder::new_with_quality(&mut out, comp, PngFilter::Adaptive);
            enc.write_image(pixels, dst_w, dst_h, ExtendedColorType::Rgba8)
                .map_err(|e| format!("PNG encode error: {e}"))?;
            out
        }
    };

    Ok(EncodedBuffer {
        bytes,
        out_width: dst_w,
        out_height: dst_h,
    })
}

/// When `strip_metadata == false`, copies EXIF & ICC profile from the original container bytes
/// into the newly encoded JPEG, PNG, or WebP output (patching IFD0 Orientation to 1 since pixels
/// are already baked upright).
pub fn preserve_metadata_if_enabled(
    src_bytes: &[u8],
    encoded_bytes: Vec<u8>,
    format: OutputFormat,
    strip_metadata: bool,
) -> Vec<u8> {
    if strip_metadata || matches!(format, OutputFormat::Avif) {
        return encoded_bytes;
    }

    let (src_exif, src_icc) = extract_source_exif_and_icc(src_bytes);
    if src_exif.is_none() && src_icc.is_none() {
        return encoded_bytes;
    }

    let patched_exif = src_exif.map(|ex| {
        if read_exif_orientation(src_bytes) > 1 {
            Bytes::from(reset_tiff_orientation_to_1(&ex))
        } else {
            ex
        }
    });

    let b = Bytes::from(encoded_bytes.clone());
    match format {
        OutputFormat::Jpeg => {
            if let Ok(mut jpg) = Jpeg::from_bytes(b) {
                if let Some(ex) = patched_exif {
                    jpg.set_exif(Some(ex));
                }
                if let Some(icc) = src_icc {
                    jpg.set_icc_profile(Some(icc));
                }
                let mut out = Vec::with_capacity(encoded_bytes.len() + 4096);
                if jpg.encoder().write_to(&mut out).is_ok() {
                    return out;
                }
            }
        }
        OutputFormat::Png => {
            if let Ok(mut png) = Png::from_bytes(b) {
                if let Some(ex) = patched_exif {
                    png.set_exif(Some(ex));
                }
                if let Some(icc) = src_icc {
                    png.set_icc_profile(Some(icc));
                }
                let mut out = Vec::with_capacity(encoded_bytes.len() + 4096);
                if png.encoder().write_to(&mut out).is_ok() {
                    return out;
                }
            }
        }
        OutputFormat::Webp => {
            if let Ok(mut wp) = WebP::from_bytes(b) {
                if let Some(ex) = patched_exif {
                    wp.set_exif(Some(ex));
                }
                if let Some(icc) = src_icc {
                    wp.set_icc_profile(Some(icc));
                }
                let mut out = Vec::with_capacity(encoded_bytes.len() + 4096);
                if wp.encoder().write_to(&mut out).is_ok() {
                    return out;
                }
            }
        }
        OutputFormat::Avif => {}
    }

    encoded_bytes
}

fn extract_source_exif_and_icc(src: &[u8]) -> (Option<Bytes>, Option<Bytes>) {
    let b = Bytes::copy_from_slice(src);
    if src.len() >= 3 && src[0] == 0xFF && src[1] == 0xD8 {
        if let Ok(jpg) = Jpeg::from_bytes(b) {
            return (jpg.exif(), jpg.icc_profile());
        }
    } else if src.len() >= 8 && &src[0..8] == b"\x89PNG\r\n\x1a\n" {
        if let Ok(png) = Png::from_bytes(b) {
            return (png.exif(), png.icc_profile());
        }
    } else if src.len() >= 12 && &src[0..4] == b"RIFF" && &src[8..12] == b"WEBP" {
        if let Ok(wp) = WebP::from_bytes(b) {
            return (wp.exif(), wp.icc_profile());
        }
    }
    (None, None)
}

/// Resets TIFF IFD0 tag `0x0112` (Orientation) to `1` in-place so baked upright pixels do not double-rotate.
fn reset_tiff_orientation_to_1(raw_exif: &[u8]) -> Vec<u8> {
    let mut buf = raw_exif.to_vec();
    let tiff_off = if buf.starts_with(b"Exif\0\0") { 6 } else { 0 };
    if buf.len() < tiff_off + 8 {
        return buf;
    }
    let little = match &buf[tiff_off..tiff_off + 2] {
        b"II" => true,
        b"MM" => false,
        _ => return buf,
    };
    let read_u16 = |b: &[u8], o: usize| -> u16 {
        if little {
            u16::from_le_bytes([b[o], b[o + 1]])
        } else {
            u16::from_be_bytes([b[o], b[o + 1]])
        }
    };
    let read_u32 = |b: &[u8], o: usize| -> u32 {
        if little {
            u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
        } else {
            u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
        }
    };

    let ifd0_rel = read_u32(&buf, tiff_off + 4) as usize;
    let Some(ifd0) = tiff_off.checked_add(ifd0_rel) else {
        return buf;
    };
    if ifd0 + 2 > buf.len() {
        return buf;
    }
    let count = read_u16(&buf, ifd0) as usize;
    for i in 0..count {
        let entry = ifd0 + 2 + i * 12;
        if entry + 12 > buf.len() {
            break;
        }
        let tag = read_u16(&buf, entry);
        let ty = read_u16(&buf, entry + 2);
        if tag == 0x0112 && ty == 3 {
            let one = if little { 1u16.to_le_bytes() } else { 1u16.to_be_bytes() };
            buf[entry + 8] = one[0];
            buf[entry + 9] = one[1];
            break;
        }
    }
    buf
}
