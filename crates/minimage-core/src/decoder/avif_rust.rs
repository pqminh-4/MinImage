//! Pure-Rust AVIF fallback decoder (`avif-parse` + `rav1d`, zero C/NASM/Microsoft Store codecs).
//!
//! Used automatically when Windows WIC lacks the optional Microsoft Store AV1 Video Extension,
//! enabling both AVIF viewing and Batch Lab Live Split AVIF Preview on every Windows 10/11 system.

use std::io::Cursor;
use std::mem::MaybeUninit;
use std::ptr::{self, NonNull};

use rav1d::include::dav1d::data::Dav1dData;
use rav1d::include::dav1d::dav1d::{Dav1dContext, Dav1dSettings};
use rav1d::include::dav1d::headers::{
    DAV1D_MC_BT2020_CL, DAV1D_MC_BT2020_NCL, DAV1D_MC_BT470BG, DAV1D_MC_BT601, DAV1D_MC_BT709,
    DAV1D_MC_FCC, DAV1D_MC_IDENTITY, DAV1D_MC_SMPTE240, DAV1D_PIXEL_LAYOUT_I400,
    DAV1D_PIXEL_LAYOUT_I420, DAV1D_PIXEL_LAYOUT_I422, DAV1D_PIXEL_LAYOUT_I444,
};
use rav1d::include::dav1d::picture::Dav1dPicture;
use rav1d::src::lib::{
    dav1d_close, dav1d_data_create, dav1d_data_unref, dav1d_default_settings, dav1d_get_picture,
    dav1d_open, dav1d_picture_unref, dav1d_send_data,
};

use crate::decoder::fast_raster::FastRasterOutput;

struct Rav1dSession {
    ctx: Option<Dav1dContext>,
}

impl Rav1dSession {
    fn new(threads: usize) -> Result<Self, String> {
        unsafe {
            let mut settings = MaybeUninit::<Dav1dSettings>::uninit();
            dav1d_default_settings(NonNull::from(&mut settings).cast());
            let settings = settings.assume_init_mut();
            settings.n_threads = threads.clamp(1, 16) as _;
            settings.max_frame_delay = 1;
            settings.apply_grain = 1;

            let mut ctx = None;
            let res = dav1d_open(Some(NonNull::from(&mut ctx)), Some(NonNull::from(settings)));
            if res.0 != 0 || ctx.is_none() {
                return Err(format!("rav1d init failed (code {})", res.0));
            }
            Ok(Self { ctx })
        }
    }

    fn decode_item(&mut self, av1_obus: &[u8]) -> Result<OwnedRav1dPicture, String> {
        let ctx = self.ctx.ok_or_else(|| "rav1d context closed".to_string())?;
        if av1_obus.is_empty() {
            return Err("Empty AV1 bitstream in AVIF item".to_string());
        }

        unsafe {
            let mut data = Dav1dData::default();
            let mut last_pic: Option<Dav1dPicture> = None;

            let send_res: Result<(), String> = (|| {
                let buf = dav1d_data_create(Some(NonNull::from(&mut data)), av1_obus.len());
                let Some(buf) = NonNull::new(buf) else {
                    return Err("rav1d out of memory allocating bitstream buffer".to_string());
                };
                ptr::copy_nonoverlapping(av1_obus.as_ptr(), buf.as_ptr(), av1_obus.len());

                loop {
                    let res = dav1d_send_data(Some(ctx), Some(NonNull::from(&mut data)));
                    if res.0 == 0 {
                        return Ok(());
                    }
                    let mut pending = Dav1dPicture::default();
                    let drain = dav1d_get_picture(Some(ctx), Some(NonNull::from(&mut pending)));
                    if drain.0 != 0 {
                        dav1d_picture_unref(Some(NonNull::from(&mut pending)));
                        return Err(format!("rav1d_send_data failed (code {})", res.0));
                    }
                    if let Some(mut prev) = last_pic.replace(pending) {
                        dav1d_picture_unref(Some(NonNull::from(&mut prev)));
                    }
                }
            })();

            dav1d_data_unref(Some(NonNull::from(&mut data)));
            if let Err(e) = send_res {
                if let Some(mut p) = last_pic {
                    dav1d_picture_unref(Some(NonNull::from(&mut p)));
                }
                return Err(e);
            }

            loop {
                let mut pic = Dav1dPicture::default();
                let res = dav1d_get_picture(Some(ctx), Some(NonNull::from(&mut pic)));
                if res.0 != 0 {
                    dav1d_picture_unref(Some(NonNull::from(&mut pic)));
                    if let Some(final_pic) = last_pic {
                        return Ok(OwnedRav1dPicture(final_pic));
                    }
                    return Err(format!("rav1d produced no picture (code {})", res.0));
                }
                if let Some(mut prev) = last_pic.replace(pic) {
                    dav1d_picture_unref(Some(NonNull::from(&mut prev)));
                }
            }
        }
    }
}

impl Drop for Rav1dSession {
    fn drop(&mut self) {
        unsafe {
            dav1d_close(Some(NonNull::from(&mut self.ctx)));
        }
    }
}

struct OwnedRav1dPicture(Dav1dPicture);

impl Drop for OwnedRav1dPicture {
    fn drop(&mut self) {
        unsafe {
            dav1d_picture_unref(Some(NonNull::from(&mut self.0)));
        }
    }
}

/// Decodes an AVIF image into RGBA8 purely in Rust using `avif-parse` + `rav1d`.
pub fn decode_avif_pure_rust(bytes: &[u8]) -> Result<FastRasterOutput, String> {
    let mut cursor = Cursor::new(bytes);
    let avif = avif_parse::read_avif(&mut cursor)
        .map_err(|e| format!("AVIF container parse error: {e:?}"))?;

    let threads = std::thread::available_parallelism()
        .map(|n| n.get().clamp(2, 8))
        .unwrap_or(4);
    let mut session = Rav1dSession::new(threads)?;

    let color_pic = session.decode_item(&avif.primary_item)?;
    let w = color_pic.0.p.w.max(0) as u32;
    let h = color_pic.0.p.h.max(0) as u32;
    let bpc = color_pic.0.p.bpc.clamp(8, 16) as u8;
    if w == 0 || h == 0 || (w as u64).saturating_mul(h as u64) > 100_000_000 {
        return Err(format!("Unsupported AVIF dimensions: {w}x{h}"));
    }

    let mut rgba = picture_to_rgba8(&color_pic.0)?;
    let has_alpha = if let Some(alpha_obus) = &avif.alpha_item {
        let alpha_pic = session.decode_item(alpha_obus)?;
        apply_alpha_plane(&alpha_pic.0, &mut rgba, w, h, avif.premultiplied_alpha)?;
        true
    } else {
        false
    };

    Ok(FastRasterOutput {
        width: w,
        height: h,
        rgba,
        bit_depth: bpc,
        has_alpha,
        decoder_name: "rav1d-avif-rust",
    })
}

fn read_plane_sample(pic: &Dav1dPicture, plane_idx: usize, x: usize, y: usize) -> f32 {
    let Some(ptr) = pic.data[plane_idx] else {
        return 0.0;
    };
    let stride_bytes = pic.stride[usize::from(plane_idx != 0)];
    if stride_bytes <= 0 {
        return 0.0;
    }
    let bpc = pic.p.bpc;
    let max_val = ((1u32 << bpc.clamp(8, 16)) - 1) as f32;

    if bpc <= 8 {
        let stride = stride_bytes as usize;
        let sample = unsafe { *ptr.as_ptr().cast::<u8>().add(y * stride + x) };
        sample as f32 / max_val
    } else {
        let stride = stride_bytes as usize / 2;
        let sample = unsafe { *ptr.as_ptr().cast::<u16>().add(y * stride + x) };
        (sample as f32 / max_val).clamp(0.0, 1.0)
    }
}

fn picture_to_rgba8(pic: &Dav1dPicture) -> Result<Vec<u8>, String> {
    let w = pic.p.w as usize;
    let h = pic.p.h as usize;
    let layout = pic.p.layout;
    let bpc = pic.p.bpc.clamp(8, 16) as u32;

    let (ss_x, ss_y, is_mono) = match layout {
        DAV1D_PIXEL_LAYOUT_I400 => (0usize, 0usize, true),
        DAV1D_PIXEL_LAYOUT_I420 => (1, 1, false),
        DAV1D_PIXEL_LAYOUT_I422 => (1, 0, false),
        DAV1D_PIXEL_LAYOUT_I444 => (0, 0, false),
        _ => return Err(format!("Unsupported AV1 pixel layout: {layout}")),
    };

    if pic.data[0].is_none() || (!is_mono && (pic.data[1].is_none() || pic.data[2].is_none())) {
        return Err("AV1 frame missing required Y/U/V pixel planes".to_string());
    }

    let (full_range, matrix) = match pic.seq_hdr {
        Some(hdr_ptr) => {
            let hdr = unsafe { hdr_ptr.as_ref() };
            (hdr.color_range != 0, hdr.mtrx)
        }
        None => (false, DAV1D_MC_BT709),
    };

    // Matrix coefficients (Kr, Kb) for YCbCr -> RGB
    let (kr, kb) = match matrix {
        DAV1D_MC_BT601 | DAV1D_MC_BT470BG | DAV1D_MC_SMPTE240 => (0.299f32, 0.114f32),
        DAV1D_MC_BT2020_NCL | DAV1D_MC_BT2020_CL => (0.2627f32, 0.0593f32),
        DAV1D_MC_FCC => (0.30f32, 0.11f32),
        _ => (0.2126f32, 0.0722f32), // BT.709 default
    };
    let kg = 1.0 - kr - kb;
    let is_identity_gbr = matrix == DAV1D_MC_IDENTITY && !is_mono;

    // Bit-depth exact limited-range offsets (e.g. 16..235 and 16..240 for 8-bit)
    let scale_shift = (bpc - 8) as f32;
    let max_val = ((1u32 << bpc) - 1) as f32;
    let y_min = (16.0 * 2.0f32.powf(scale_shift)) / max_val;
    let y_span = (219.0 * 2.0f32.powf(scale_shift)) / max_val;
    let c_mid = (128.0 * 2.0f32.powf(scale_shift)) / max_val;
    let c_span = (224.0 * 2.0f32.powf(scale_shift)) / max_val;

    let cw = (w + ss_x) >> ss_x;
    let ch = (h + ss_y) >> ss_y;

    let mut rgba = vec![255u8; w.saturating_mul(h).saturating_mul(4)];

    for y in 0..h {
        let cy = (y >> ss_y).min(ch.saturating_sub(1));
        let row_off = y * w * 4;
        for x in 0..w {
            let y_raw = read_plane_sample(pic, 0, x, y);
            let (r, g, b) = if is_mono {
                let l = if full_range {
                    y_raw
                } else {
                    ((y_raw - y_min) / y_span).clamp(0.0, 1.0)
                };
                (l, l, l)
            } else if is_identity_gbr {
                // AV1 Identity matrix encodes planes in G, B, R order
                let cx = (x >> ss_x).min(cw.saturating_sub(1));
                let g_v = y_raw;
                let b_v = read_plane_sample(pic, 1, cx, cy);
                let r_v = read_plane_sample(pic, 2, cx, cy);
                (r_v, g_v, b_v)
            } else {
                let cx = (x >> ss_x).min(cw.saturating_sub(1));
                let u_raw = read_plane_sample(pic, 1, cx, cy);
                let v_raw = read_plane_sample(pic, 2, cx, cy);

                let y_n = if full_range {
                    y_raw
                } else {
                    (y_raw - y_min) / y_span
                };
                let cb = if full_range {
                    u_raw - c_mid
                } else {
                    (u_raw - c_mid) / c_span
                };
                let cr = if full_range {
                    v_raw - c_mid
                } else {
                    (v_raw - c_mid) / c_span
                };

                let r_v = y_n + 2.0 * (1.0 - kr) * cr;
                let b_v = y_n + 2.0 * (1.0 - kb) * cb;
                let g_v = y_n - (2.0 * kb * (1.0 - kb) * cb + 2.0 * kr * (1.0 - kr) * cr) / kg;
                (r_v, g_v, b_v)
            };

            let i = row_off + x * 4;
            rgba[i] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[i + 1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[i + 2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[i + 3] = 255;
        }
    }

    Ok(rgba)
}

fn apply_alpha_plane(
    alpha_pic: &Dav1dPicture,
    rgba: &mut [u8],
    w: u32,
    h: u32,
    premultiplied: bool,
) -> Result<(), String> {
    if alpha_pic.p.w as u32 != w || alpha_pic.p.h as u32 != h {
        return Err("AVIF alpha plane dimensions do not match primary image".to_string());
    }
    let full_range = alpha_pic
        .seq_hdr
        .map(|p| unsafe { p.as_ref().color_range != 0 })
        .unwrap_or(true);
    let bpc = alpha_pic.p.bpc.clamp(8, 16) as u32;
    let scale_shift = (bpc - 8) as f32;
    let max_val = ((1u32 << bpc) - 1) as f32;
    let a_min = (16.0 * 2.0f32.powf(scale_shift)) / max_val;
    let a_span = (219.0 * 2.0f32.powf(scale_shift)) / max_val;

    let wu = w as usize;
    let hu = h as usize;
    for y in 0..hu {
        let row_off = y * wu * 4;
        for x in 0..wu {
            let raw = read_plane_sample(alpha_pic, 0, x, y);
            let a = if full_range {
                raw.clamp(0.0, 1.0)
            } else {
                ((raw - a_min) / a_span).clamp(0.0, 1.0)
            };
            let i = row_off + x * 4;
            if premultiplied && a > 1e-4 && a < 0.999 {
                rgba[i] = ((rgba[i] as f32 / a).clamp(0.0, 255.0)).round() as u8;
                rgba[i + 1] = ((rgba[i + 1] as f32 / a).clamp(0.0, 255.0)).round() as u8;
                rgba[i + 2] = ((rgba[i + 2] as f32 / a).clamp(0.0, 255.0)).round() as u8;
            }
            rgba[i + 3] = (a * 255.0).round() as u8;
        }
    }
    Ok(())
}
