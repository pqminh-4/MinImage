use rayon::prelude::*;

use crate::decoder::fast_raster::FastRasterOutput;
use crate::decoder::types::PsdLayerSummary;

fn read_be_u16(b: &[u8], off: usize) -> Option<u16> {
    let s = b.get(off..off + 2)?;
    Some(u16::from_be_bytes([s[0], s[1]]))
}

fn read_be_u32(b: &[u8], off: usize) -> Option<u32> {
    let s = b.get(off..off + 4)?;
    Some(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_be_u64(b: &[u8], off: usize) -> Option<u64> {
    let s = b.get(off..off + 8)?;
    Some(u64::from_be_bytes([
        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
    ]))
}

fn decode_packbits_row(src: &[u8], dst: &mut [u8]) {
    let mut si = 0usize;
    let mut di = 0usize;
    let slen = src.len();
    let dlen = dst.len();

    while si < slen && di < dlen {
        let header = src[si] as i8;
        si += 1;
        if header >= 0 {
            let count = (header as usize) + 1;
            let copy_n = count.min(slen.saturating_sub(si)).min(dlen.saturating_sub(di));
            dst[di..di + copy_n].copy_from_slice(&src[si..si + copy_n]);
            si += copy_n;
            di += copy_n;
        } else if header != -128 {
            let count = (1 - header as i32) as usize;
            if si >= slen {
                break;
            }
            let val = src[si];
            si += 1;
            let fill_n = count.min(dlen.saturating_sub(di));
            dst[di..di + fill_n].fill(val);
            di += fill_n;
        }
    }
}

/// Ultra-fast Stage-1 PSD/PSB open (< 10 ms):
/// Jumps directly over Sections 2–4 to Section 5 (Flattened Composite Image Data)
/// and decodes PackBits RLE scanlines across all channels in parallel with `rayon`.
pub fn decode_psd_stage1(bytes: &[u8]) -> Result<FastRasterOutput, String> {
    if let Ok(fast) = decode_psd_section5_fast(bytes) {
        return Ok(fast);
    }

    // Fallback to full `psd` crate layer compositing if saved without Maximize Compatibility
    let psd_doc = psd::Psd::from_bytes(bytes).map_err(|e| format!("PSD decode error: {e:?}"))?;
    let w = psd_doc.width();
    let h = psd_doc.height();
    let rgba = psd_doc.rgba();
    Ok(FastRasterOutput {
        width: w,
        height: h,
        rgba,
        decoder_name: "psd-layer-composite",
        bit_depth: 8,
        has_alpha: true,
    })
}

fn decode_psd_section5_fast(bytes: &[u8]) -> Result<FastRasterOutput, String> {
    if bytes.len() < 26 || &bytes[0..4] != b"8BPS" {
        return Err("Not a valid PSD/PSB header".to_string());
    }
    let version = read_be_u16(bytes, 4).ok_or("Missing PSD version")?;
    if version != 1 && version != 2 {
        return Err(format!("Unsupported PSD version: {version}"));
    }
    let is_psb = version == 2;
    let channels = read_be_u16(bytes, 12).ok_or("Missing channels")? as usize;
    let height = read_be_u32(bytes, 14).ok_or("Missing height")? as usize;
    let width = read_be_u32(bytes, 18).ok_or("Missing width")? as usize;
    let depth = read_be_u16(bytes, 22).ok_or("Missing depth")? as usize;
    let color_mode = read_be_u16(bytes, 24).ok_or("Missing color mode")?;

    if width == 0 || height == 0 || channels == 0 || (depth != 8 && depth != 16) {
        return Err("Unsupported PSD dimensions or bit depth for fast path".to_string());
    }
    // Supported color modes on fast path: 1=Grayscale, 3=RGB, 4=CMYK
    if !matches!(color_mode, 1 | 3 | 4) {
        return Err(format!("Unsupported PSD color mode {color_mode} for fast path"));
    }

    // Skip Section 2: Color Mode Data
    let mut off = 26usize;
    let color_len = read_be_u32(bytes, off).ok_or("Truncated PSD color mode section")? as usize;
    off = off.checked_add(4 + color_len).ok_or("PSD offset overflow")?;

    // Skip Section 3: Image Resources
    let res_len = read_be_u32(bytes, off).ok_or("Truncated PSD image resources")? as usize;
    off = off.checked_add(4 + res_len).ok_or("PSD offset overflow")?;

    // Skip Section 4: Layer & Mask Information (u32 in PSD, u64 in PSB)
    let layer_len = if is_psb {
        let v = read_be_u64(bytes, off).ok_or("Truncated PSB layer section")? as usize;
        off = off.checked_add(8).ok_or("PSB offset overflow")?;
        v
    } else {
        let v = read_be_u32(bytes, off).ok_or("Truncated PSD layer section")? as usize;
        off = off.checked_add(4).ok_or("PSD offset overflow")?;
        v
    };
    off = off.checked_add(layer_len).ok_or("PSD offset overflow")?;

    // Section 5: Flattened Composite Image Data
    let compression = read_be_u16(bytes, off).ok_or("Missing PSD Section 5 compression")?;
    off += 2;
    if compression != 0 && compression != 1 {
        return Err(format!("Unsupported PSD Section 5 compression {compression}"));
    }

    let bytes_per_sample = depth / 8;
    let row_bytes = width
        .checked_mul(bytes_per_sample)
        .ok_or("PSD row_bytes overflow")?;
    let px_count = width.checked_mul(height).ok_or("PSD pixel count overflow")?;
    let rgba_bytes = px_count.checked_mul(4).ok_or("PSD RGBA size overflow")?;
    if rgba_bytes > 2 * 1024 * 1024 * 1024 {
        return Err("PSD image dimensions exceed 2 GB RGBA limit".to_string());
    }
    let needed_channels = match color_mode {
        1 => channels.min(2),
        3 => channels.min(4),
        4 => channels.min(5),
        _ => channels.min(4),
    };

    let planes: Vec<Vec<u8>> = if compression == 0 {
        // Uncompressed planar image data
        let plane_len = row_bytes.checked_mul(height).ok_or("PSD plane overflow")?;
        let total_raw = plane_len
            .checked_mul(needed_channels)
            .ok_or("PSD total raw overflow")?;
        if off.checked_add(total_raw).is_none_or(|end| end > bytes.len()) {
            return Err("Truncated raw PSD composite data".to_string());
        }
        (0..needed_channels)
            .into_par_iter()
            .map(|c| {
                let start = off + c * plane_len;
                bytes[start..start + plane_len].to_vec()
            })
            .collect()
    } else {
        // PackBits RLE: row byte count table for ALL channels * height
        let total_rows = channels
            .checked_mul(height)
            .ok_or("PSD total_rows overflow")?;
        let entry_sz = if is_psb { 4 } else { 2 };
        let table_bytes = total_rows
            .checked_mul(entry_sz)
            .ok_or("PSD RLE table overflow")?;
        if off.checked_add(table_bytes).is_none_or(|end| end > bytes.len()) {
            return Err("Truncated PSD RLE row table".to_string());
        }

        let needed_rows = needed_channels
            .checked_mul(height)
            .ok_or("PSD needed_rows overflow")?;
        let mut row_offsets = Vec::with_capacity(needed_rows);
        let mut cur_data_off = off + table_bytes;
        for row_idx in 0..needed_rows {
            let count = if is_psb {
                read_be_u32(bytes, off + row_idx * 4).ok_or("Bad PSB row count")? as usize
            } else {
                read_be_u16(bytes, off + row_idx * 2).ok_or("Bad PSD row count")? as usize
            };
            if cur_data_off.checked_add(count).is_none_or(|end| end > bytes.len()) {
                return Err("Truncated PSD RLE scanline data".to_string());
            }
            row_offsets.push((cur_data_off, count));
            cur_data_off += count;
        }

        let plane_len = row_bytes.checked_mul(height).ok_or("PSD plane overflow")?;
        // Parallel decode every plane & scanline with rayon!
        (0..needed_channels)
            .into_par_iter()
            .map(|c| {
                let mut plane = vec![0u8; plane_len];
                let base_row = c * height;
                plane
                    .par_chunks_exact_mut(row_bytes)
                    .enumerate()
                    .for_each(|(y, dst_row)| {
                        let (src_off, src_len) = row_offsets[base_row + y];
                        decode_packbits_row(&bytes[src_off..src_off + src_len], dst_row);
                    });
                plane
            })
            .collect()
    };

    let sample8 = |plane: &[u8], idx: usize| -> u8 {
        if depth == 16 {
            plane[idx * 2] // MSB of big-endian u16
        } else {
            plane[idx]
        }
    };

    let mut rgba = vec![255u8; width * height * 4];
    rgba.par_chunks_exact_mut(width * 4)
        .enumerate()
        .for_each(|(y, out_row)| {
            let row_px = y * width;
            match color_mode {
                3 => {
                    let has_a = planes.len() >= 4;
                    for x in 0..width {
                        let p = row_px + x;
                        let d = x * 4;
                        out_row[d] = sample8(&planes[0], p);
                        out_row[d + 1] = sample8(&planes[1], p);
                        out_row[d + 2] = sample8(&planes[2], p);
                        out_row[d + 3] = if has_a { sample8(&planes[3], p) } else { 255 };
                    }
                }
                1 => {
                    let has_a = planes.len() >= 2;
                    for x in 0..width {
                        let p = row_px + x;
                        let d = x * 4;
                        let g = sample8(&planes[0], p);
                        out_row[d] = g;
                        out_row[d + 1] = g;
                        out_row[d + 2] = g;
                        out_row[d + 3] = if has_a { sample8(&planes[1], p) } else { 255 };
                    }
                }
                4 => {
                    // Photoshop inverted CMYK (255 = 0% ink, 0 = 100% ink)
                    let has_a = planes.len() >= 5;
                    for x in 0..width {
                        let p = row_px + x;
                        let d = x * 4;
                        let c = sample8(&planes[0], p) as u32;
                        let m = sample8(&planes[1], p) as u32;
                        let yk = sample8(&planes[2], p) as u32;
                        let k = sample8(&planes[3], p) as u32;
                        out_row[d] = ((c * k) / 255) as u8;
                        out_row[d + 1] = ((m * k) / 255) as u8;
                        out_row[d + 2] = ((yk * k) / 255) as u8;
                        out_row[d + 3] = if has_a { sample8(&planes[4], p) } else { 255 };
                    }
                }
                _ => {}
            }
        });

    Ok(FastRasterOutput {
        width: width as u32,
        height: height as u32,
        rgba,
        decoder_name: if is_psb {
            "psb-rle-rayon"
        } else {
            "psd-rle-rayon"
        },
        bit_depth: depth as u8,
        has_alpha: (color_mode == 3 && planes.len() >= 4)
            || (color_mode == 1 && planes.len() >= 2)
            || (color_mode == 4 && planes.len() >= 5),
    })
}

/// Lazy Stage-2 PSD Layer Tree inspection.
pub fn inspect_psd_layers(bytes: &[u8]) -> Result<Vec<PsdLayerSummary>, String> {
    let psd_doc = psd::Psd::from_bytes(bytes).map_err(|e| format!("PSD layer parse error: {e:?}"))?;
    let layers = psd_doc
        .layers()
        .iter()
        .enumerate()
        .map(|(index, layer)| PsdLayerSummary {
            index,
            name: layer.name().to_string(),
            width: layer.width() as u32,
            height: layer.height() as u32,
            x: layer.layer_left(),
            y: layer.layer_top(),
            opacity: layer.opacity(),
            visible: layer.visible(),
            blend_mode: format!("{:?}", layer.blend_mode()),
        })
        .collect();
    Ok(layers)
}

/// Re-composites a PSD with custom visibility flags when user toggles layers in the Inspector.
pub fn render_psd_with_visibility(
    bytes: &[u8],
    visible_indices: &[usize],
) -> Result<FastRasterOutput, String> {
    let psd_doc = psd::Psd::from_bytes(bytes).map_err(|e| format!("PSD layer render error: {e:?}"))?;
    let w = psd_doc.width();
    let h = psd_doc.height();
    let mut canvas = vec![0u8; (w as usize) * (h as usize) * 4];

    // Blend bottom-to-top using Porter-Duff source-over
    for &idx in visible_indices {
        let Some(layer) = psd_doc.layers().get(idx) else {
            continue;
        };
        let layer_rgba = layer.rgba();
        let lw = layer.width() as usize;
        let lh = layer.height() as usize;
        let lx = layer.layer_left();
        let ly = layer.layer_top();
        let opacity = (layer.opacity() as f32) / 255.0;

        for y in 0..lh {
            let cy = ly + y as i32;
            if cy < 0 || cy >= h as i32 {
                continue;
            }
            for x in 0..lw {
                let cx = lx + x as i32;
                if cx < 0 || cx >= w as i32 {
                    continue;
                }
                let s = (y * lw + x) * 4;
                if s + 3 >= layer_rgba.len() {
                    continue;
                }
                let sa = (layer_rgba[s + 3] as f32 / 255.0) * opacity;
                if sa <= 0.001 {
                    continue;
                }
                let d = ((cy as usize) * (w as usize) + (cx as usize)) * 4;
                let da = canvas[d + 3] as f32 / 255.0;
                let out_a = sa + da * (1.0 - sa);
                if out_a > 0.0001 {
                    for c in 0..3 {
                        let sc = layer_rgba[s + c] as f32 / 255.0;
                        let dc = canvas[d + c] as f32 / 255.0;
                        let oc = (sc * sa + dc * da * (1.0 - sa)) / out_a;
                        canvas[d + c] = (oc.clamp(0.0, 1.0) * 255.0).round() as u8;
                    }
                    canvas[d + 3] = (out_a.clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            }
        }
    }

    Ok(FastRasterOutput {
        width: w,
        height: h,
        rgba: canvas,
        decoder_name: "psd-custom-layers",
        bit_depth: 8,
        has_alpha: true,
    })
}
