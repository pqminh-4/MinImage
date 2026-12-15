// GPU Non-Destructive Develop + AI Alpha Matting Decontamination & Bokeh Composite (wgpu DX12)

struct DevelopMatteUniforms {
    width: u32,
    height: u32,
    has_mask: u32,
    backdrop_mode: u32, // 0=Transparent, 1=Solid, 2=Gradient, 3=AI Bokeh Blur
    // Color adjustments
    exposure: f32,      // -3.0 .. +3.0 EV
    contrast: f32,      // -1.0 .. +1.0
    highlights: f32,    // -1.0 .. +1.0
    shadows: f32,       // -1.0 .. +1.0
    temperature: f32,   // -1.0 .. +1.0
    tint: f32,          // -1.0 .. +1.0
    saturation: f32,    // -1.0 .. +1.0
    vibrance: f32,      // -1.0 .. +1.0
    vignette: f32,      // 0.0 .. 1.0
    edge_feather: f32,  // 0.0 .. 1.0
    edge_shift: f32,    // -0.4 .. +0.4
    decontaminate: f32, // 0.0 .. 1.0
    backdrop_a: vec4<f32>, // Primary backdrop RGBA
    backdrop_b: vec4<f32>, // Secondary gradient RGBA
    bokeh_radius: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
};

@group(0) @binding(0) var<uniform> u: DevelopMatteUniforms;
@group(0) @binding(1) var<storage, read> src_rgba: array<u32>;
@group(0) @binding(2) var<storage, read> mask_packed: array<u32>; // 4x u8 alpha per u32
@group(0) @binding(3) var<storage, read_write> dst_rgba: array<u32>;

fn unpack_rgba(p: u32) -> vec4<f32> {
    return vec4<f32>(
        f32(p & 0xFFu) / 255.0,
        f32((p >> 8u) & 0xFFu) / 255.0,
        f32((p >> 16u) & 0xFFu) / 255.0,
        f32((p >> 24u) & 0xFFu) / 255.0,
    );
}

fn pack_rgba(c: vec4<f32>) -> u32 {
    let r = u32(round(clamp(c.x, 0.0, 1.0) * 255.0));
    let g = u32(round(clamp(c.y, 0.0, 1.0) * 255.0));
    let b = u32(round(clamp(c.z, 0.0, 1.0) * 255.0));
    let a = u32(round(clamp(c.w, 0.0, 1.0) * 255.0));
    return r | (g << 8u) | (b << 16u) | (a << 24u);
}

fn fetch_src(ix: i32, iy: i32) -> vec4<f32> {
    let x = u32(clamp(ix, 0, i32(u.width) - 1));
    let y = u32(clamp(iy, 0, i32(u.height) - 1));
    return unpack_rgba(src_rgba[y * u.width + x]);
}

fn fetch_mask(ix: i32, iy: i32) -> f32 {
    let x = u32(clamp(ix, 0, i32(u.width) - 1));
    let y = u32(clamp(iy, 0, i32(u.height) - 1));
    let idx = y * u.width + x;
    let word = mask_packed[idx >> 2u];
    let shift = (idx & 3u) * 8u;
    return f32((word >> shift) & 0xFFu) / 255.0;
}

fn srgb_to_linear_ch(s: f32) -> f32 {
    let c = clamp(s, 0.0, 1.0);
    if (c <= 0.04045) {
        return c / 12.92;
    }
    return pow((c + 0.055) / 1.055, 2.4);
}

fn srgb_to_linear(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        srgb_to_linear_ch(v.x),
        srgb_to_linear_ch(v.y),
        srgb_to_linear_ch(v.z),
    );
}

fn linear_to_srgb_ch(v: f32) -> f32 {
    let c = clamp(v, 0.0, 1.0);
    if (c <= 0.0031308) {
        return c * 12.92;
    }
    return 1.055 * pow(c, 1.0 / 2.4) - 0.055;
}

fn linear_to_srgb(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        linear_to_srgb_ch(v.x),
        linear_to_srgb_ch(v.y),
        linear_to_srgb_ch(v.z),
    );
}

fn contrast_pivot_ch(v: f32, k: f32) -> f32 {
    if (v <= 1e-6) {
        return 0.0;
    }
    return 0.18 * pow(v / 0.18, k);
}

// Unified Linear-Light Develop (100% parity with aero_viewport.wgsl & apply_develop_cpu)
fn apply_develop_linear(color_in: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    var c = max(color_in, vec3<f32>(0.0)) * exp2(u.exposure);

    // Temperature & Tint
    c.x = c.x * (1.0 + u.temperature * 0.14 + u.tint * 0.04);
    c.y = c.y * (1.0 - u.tint * 0.10);
    c.z = c.z * (1.0 - u.temperature * 0.14 + u.tint * 0.04);
    c = max(c, vec3<f32>(0.0));

    // Perceptual Shadows & Highlights tone recovery
    let luma_lin = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    let luma_p = linear_to_srgb_ch(luma_lin);
    let shadow_w = pow(clamp(1.0 - luma_p, 0.0, 1.0), 2.0);
    let high_w = pow(clamp(luma_p, 0.0, 1.0), 2.0);
    let tone_ev = u.shadows * 1.15 * shadow_w + u.highlights * 0.95 * high_w;
    c = c * exp2(tone_ev);

    // Photographic Contrast around 18% middle gray (0.18 linear)
    if (abs(u.contrast) > 0.0005) {
        let contrast_k = max(0.05, 1.0 + u.contrast * 0.85);
        c = vec3<f32>(
            contrast_pivot_ch(c.x, contrast_k),
            contrast_pivot_ch(c.y, contrast_k),
            contrast_pivot_ch(c.z, contrast_k),
        );
    }

    // Saturation + Vibrance
    let l2 = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    let max_ch = max(c.x, max(c.y, c.z));
    let min_ch = min(c.x, min(c.y, c.z));
    let cur_sat = clamp((max_ch - min_ch) / max(max_ch, 0.001), 0.0, 1.0);
    let sat_k = max(0.0, 1.0 + u.saturation + u.vibrance * (1.0 - cur_sat));
    c = mix(vec3<f32>(l2), c, sat_k);

    // Optical Vignette
    if (u.vignette > 0.001) {
        let d = distance(uv, vec2<f32>(0.5, 0.5)) * 1.4142;
        let vig = 1.0 - u.vignette * smoothstep(0.45, 1.05, d);
        c = c * vig;
    }

    return clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
}

@compute @workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= u.width || gid.y >= u.height) {
        return;
    }

    let ix = i32(gid.x);
    let iy = i32(gid.y);
    let uv = vec2<f32>(
        (f32(gid.x) + 0.5) / f32(u.width),
        (f32(gid.y) + 0.5) / f32(u.height)
    );

    let orig = fetch_src(ix, iy);
    var fg_lin = apply_develop_linear(srgb_to_linear(orig.rgb), uv);
    var out_lin = vec4<f32>(fg_lin, orig.a);

    if (u.has_mask != 0u) {
        // Optional subtle 3x3 edge feathering + edge shift
        var a = fetch_mask(ix, iy);
        if (u.edge_feather > 0.01) {
            let avg = (
                fetch_mask(ix - 1, iy - 1) + fetch_mask(ix, iy - 1) + fetch_mask(ix + 1, iy - 1) +
                fetch_mask(ix - 1, iy)     + a * 2.0                + fetch_mask(ix + 1, iy)     +
                fetch_mask(ix - 1, iy + 1) + fetch_mask(ix, iy + 1) + fetch_mask(ix + 1, iy + 1)
            ) * 0.1;
            a = mix(a, avg, clamp(u.edge_feather, 0.0, 1.0));
        }
        a = clamp((a + u.edge_shift - 0.5) * (1.0 + (1.0 - u.edge_feather) * 0.35) + 0.5, 0.0, 1.0);

        // Foreground Color Decontamination on semi-transparent hair/glass edges
        if (u.decontaminate > 0.01 && a > 0.02 && a < 0.96) {
            var acc = vec3<f32>(0.0);
            var wsum = 0.0;
            for (var dy = -2; dy <= 2; dy = dy + 1) {
                for (var dx = -2; dx <= 2; dx = dx + 1) {
                    let na = fetch_mask(ix + dx, iy + dy);
                    if (na > 0.88) {
                        let nc = srgb_to_linear(fetch_src(ix + dx, iy + dy).rgb);
                        acc = acc + nc * na;
                        wsum = wsum + na;
                    }
                }
            }
            if (wsum > 0.01) {
                let clean_fg = apply_develop_linear(acc / wsum, uv);
                fg_lin = mix(fg_lin, clean_fg, u.decontaminate * (1.0 - a));
            }
        }

        if (u.backdrop_mode == 0u) {
            // Transparent cutout
            out_lin = vec4<f32>(fg_lin, a);
        } else if (u.backdrop_mode == 1u) {
            // Solid color backdrop (linear blend)
            let bg_lin = srgb_to_linear(u.backdrop_a.rgb);
            let comp = mix(bg_lin, fg_lin, a);
            out_lin = vec4<f32>(comp, 1.0);
        } else if (u.backdrop_mode == 2u) {
            // Luxury diagonal studio gradient backdrop
            let t = clamp(uv.x * 0.45 + uv.y * 0.55, 0.0, 1.0);
            let bg_srgb = mix(u.backdrop_a.rgb, u.backdrop_b.rgb, t);
            let comp = mix(srgb_to_linear(bg_srgb), fg_lin, a);
            out_lin = vec4<f32>(comp, 1.0);
        } else {
            // AI Portrait Bokeh Blur: 25-tap Vogel disk background-weighted blur in linear light
            let radius = clamp(u.bokeh_radius, 2.0, 24.0);
            var blur_acc = vec3<f32>(0.0);
            var blur_w = 0.0;
            let golden_angle = 2.39996323;
            for (var i = 0; i < 25; i = i + 1) {
                let fi = f32(i);
                let r = sqrt((fi + 0.5) / 25.0) * radius;
                let ang = fi * golden_angle;
                let sx = ix + i32(round(cos(ang) * r));
                let sy = iy + i32(round(sin(ang) * r));
                let s_mask = fetch_mask(sx, sy);
                // Strongly prefer background pixels so foreground subject does not bleed halos!
                let bg_weight = mix(1.0, 0.04, smoothstep(0.35, 0.85, s_mask));
                let rad_weight = exp(-(fi / 25.0) * 0.65);
                let w = bg_weight * rad_weight;
                let s_lin = srgb_to_linear(fetch_src(sx, sy).rgb);
                blur_acc = blur_acc + s_lin * w;
                blur_w = blur_w + w;
            }
            let bg_bokeh = apply_develop_linear(blur_acc / max(blur_w, 0.001), uv);
            let comp = mix(bg_bokeh, fg_lin, a);
            out_lin = vec4<f32>(comp, 1.0);
        }
    }

    dst_rgba[gid.y * u.width + gid.x] = pack_rgba(vec4<f32>(linear_to_srgb(out_lin.rgb), out_lin.a));
}
