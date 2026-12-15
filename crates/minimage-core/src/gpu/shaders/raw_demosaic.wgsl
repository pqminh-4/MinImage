// High-Quality Malvar-He-Cutler 5x5 Bayer RAW Demosaic Compute Shader (wgpu DX12)

struct RawParams {
    width: u32,
    height: u32,
    cfa_pattern: u32, // 0=RGGB, 1=BGGR, 2=GRBG, 3=GBRG
    _pad: u32,
    black_level: vec4<f32>,
    white_level: vec4<f32>,
    wb_coeffs: vec4<f32>,
    cam_to_srgb_r: vec4<f32>,
    cam_to_srgb_g: vec4<f32>,
    cam_to_srgb_b: vec4<f32>,
    exposure_mult: f32,
    _pad1: f32,
    _pad2: f32,
    _pad3: f32,
};

@group(0) @binding(0) var<uniform> params: RawParams;
@group(0) @binding(1) var<storage, read> raw_packed: array<u32>; // 2x u16 per u32
@group(0) @binding(2) var<storage, read_write> out_rgba: array<u32>;

fn fetch_raw(ix: i32, iy: i32) -> f32 {
    let x = u32(clamp(ix, 0, i32(params.width) - 1));
    let y = u32(clamp(iy, 0, i32(params.height) - 1));
    let idx = y * params.width + x;
    let word = raw_packed[idx >> 1u];
    let shift = (idx & 1u) * 16u;
    let val = f32((word >> shift) & 0xFFFFu);
    let phase = ((y & 1u) << 1u) | (x & 1u);
    let bl = params.black_level[phase];
    let wl = max(params.white_level[phase] - bl, 1.0);
    return clamp((val - bl) / wl, 0.0, 1.0);
}

fn cfa_color(x: u32, y: u32) -> u32 {
    let p = ((y & 1u) << 1u) | (x & 1u);
    if (params.cfa_pattern == 1u) {
        // BGGR
        if (p == 0u) { return 2u; }
        if (p == 3u) { return 0u; }
        return 1u;
    } else if (params.cfa_pattern == 2u) {
        // GRBG
        if (p == 1u) { return 0u; }
        if (p == 2u) { return 2u; }
        return 1u;
    } else if (params.cfa_pattern == 3u) {
        // GBRG
        if (p == 1u) { return 2u; }
        if (p == 2u) { return 0u; }
        return 1u;
    }
    // RGGB (default)
    if (p == 0u) { return 0u; }
    if (p == 3u) { return 2u; }
    return 1u;
}

fn linear_to_srgb(v: f32) -> f32 {
    let c = clamp(v, 0.0, 1.0);
    if (c <= 0.0031308) {
        return c * 12.92;
    }
    return 1.055 * pow(c, 1.0 / 2.4) - 0.055;
}

@compute @workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= params.width || gid.y >= params.height) {
        return;
    }

    let ix = i32(gid.x);
    let iy = i32(gid.y);
    let color = cfa_color(gid.x, gid.y);

    let c = fetch_raw(ix, iy);
    let n1 = fetch_raw(ix, iy - 1);
    let s1 = fetch_raw(ix, iy + 1);
    let w1 = fetch_raw(ix - 1, iy);
    let e1 = fetch_raw(ix + 1, iy);

    let nw = fetch_raw(ix - 1, iy - 1);
    let ne = fetch_raw(ix + 1, iy - 1);
    let sw = fetch_raw(ix - 1, iy + 1);
    let se = fetch_raw(ix + 1, iy + 1);

    let n2 = fetch_raw(ix, iy - 2);
    let s2 = fetch_raw(ix, iy + 2);
    let w2 = fetch_raw(ix - 2, iy);
    let e2 = fetch_raw(ix + 2, iy);

    var r = 0.0;
    var g = 0.0;
    var b = 0.0;

    if (color == 0u) {
        // Red center
        r = c;
        g = (4.0 * c + 2.0 * (n1 + s1 + w1 + e1) - (n2 + s2 + w2 + e2)) * 0.125;
        b = (6.0 * c + 2.0 * (nw + ne + sw + se) - 1.5 * (n2 + s2 + w2 + e2)) * 0.125;
    } else if (color == 2u) {
        // Blue center
        b = c;
        g = (4.0 * c + 2.0 * (n1 + s1 + w1 + e1) - (n2 + s2 + w2 + e2)) * 0.125;
        r = (6.0 * c + 2.0 * (nw + ne + sw + se) - 1.5 * (n2 + s2 + w2 + e2)) * 0.125;
    } else {
        // Green center
        g = c;
        let left_is_red = (cfa_color(gid.x ^ 1u, gid.y) == 0u);
        let h_interp = (5.0 * c + 4.0 * (w1 + e1) - (w2 + e2 + nw + ne + sw + se) + 0.5 * (n2 + s2)) * 0.125;
        let v_interp = (5.0 * c + 4.0 * (n1 + s1) - (n2 + s2 + nw + ne + sw + se) + 0.5 * (w2 + e2)) * 0.125;
        if (left_is_red) {
            r = h_interp;
            b = v_interp;
        } else {
            r = v_interp;
            b = h_interp;
        }
    }

    // White balance + exposure + soft highlight shoulder
    var rgb = vec3<f32>(
        max(r, 0.0) * params.wb_coeffs.x,
        max(g, 0.0) * params.wb_coeffs.y,
        max(b, 0.0) * params.wb_coeffs.z
    ) * params.exposure_mult;

    // Camera-to-sRGB color matrix
    let srgb_lin = vec3<f32>(
        dot(rgb, params.cam_to_srgb_r.xyz),
        dot(rgb, params.cam_to_srgb_g.xyz),
        dot(rgb, params.cam_to_srgb_b.xyz)
    );

    // White-preserving soft highlight shoulder (maps 0->0 and 1.0->1.0 cleanly, gently rolling off >1.0)
    let pos_lin = max(srgb_lin, vec3<f32>(0.0));
    let mapped = (pos_lin * 1.12) / (1.0 + 0.12 * pos_lin);

    let ru = u32(round(linear_to_srgb(mapped.x) * 255.0));
    let gu = u32(round(linear_to_srgb(mapped.y) * 255.0));
    let bu = u32(round(linear_to_srgb(mapped.z) * 255.0));
    out_rgba[gid.y * params.width + gid.x] = ru | (gu << 8u) | (bu << 16u) | (255u << 24u);
}
