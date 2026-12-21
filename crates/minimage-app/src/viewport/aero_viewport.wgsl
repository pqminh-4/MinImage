// Aero Prism — Unified DX12 Full-Bleed Optical Viewport + Real-Time VisionOS Frosted Glass Shader
// Renders:
// 1. Atmospheric misty alpine Welcome Stage (when no photo loaded) OR 100% Full-Bleed Photo
// 2. Catmull-Rom Bicubic upsampling (>115%), Crisp Nearest + Optical Pixel Grid (>=800%)
// 3. Live 9-parameter Develop color grading, Highlight/Shadow Clipping Warning, Before/After Split Curtain
// 4. Authentic VisionOS Real-Time Frosted Glass Blur (20-tap Vogel disk Gaussian) + Specular Rim Light
//    directly over the live photo behind up to 6 detached floating glass capsules/cards!

struct Uniforms {
    viewport: vec2<f32>,       // Physical canvas px
    img_size: vec2<f32>,       // Photo dimensions px
    pan: vec2<f32>,            // Pan offset in physical px
    scale: f32,                // Zoom scale (physical px per image pixel)
    rotation: f32,             // Radians
    flip_h: f32,               // 1.0 or -1.0
    has_image: f32,            // 1.0 when photo loaded, 0.0 for Welcome atmospheric stage
    has_after: f32,            // 1.0 when AI/compression comparison frame active
    split_active: f32,         // 1.0 when split curtain active
    split_x: f32,              // 0..1 split curtain screen X ratio
    clipping_warn: f32,        // 1.0 when highlight/shadow clipping overlay active
    dpr: f32,                  // Window DPI scale factor
    time: f32,                 // Subtle ambient drift on welcome stage
    dev_a: vec4<f32>,          // exposure, contrast, highlights, shadows
    dev_b: vec4<f32>,          // temperature, tint, saturation, vibrance
    vignette_pad: vec4<f32>,   // vignette, backdrop_alpha (0.14..1.0), modal_open, panel_alpha (0.74..0.96)
    // Up to 6 detached VisionOS floating frosted-glass regions in PHYSICAL px: [x, y, w, h]
    glass_rects: array<vec4<f32>, 6>,
    // [corner_radius_px, tint_alpha, active (0/1), style (0=dark crystal, 1=bright frosted)]
    glass_meta: array<vec4<f32>, 6>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var base_tex: texture_2d<f32>;
@group(0) @binding(2) var after_tex: texture_2d<f32>;
@group(0) @binding(3) var img_sampler: sampler;

struct VertexOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv_screen: vec2<f32>, // 0..1 top-left origin
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VertexOut {
    var pos = array<vec2<f32>, 4>(
        vec2<f32>(-1.0,  1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
    );
    var uvs = array<vec2<f32>, 4>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 1.0),
    );
    var out: VertexOut;
    out.pos = vec4<f32>(pos[vid], 0.0, 1.0);
    out.uv_screen = uvs[vid];
    return out;
}

fn cubic_weight(v: f32) -> vec4<f32> {
    let n = vec4<f32>(1.0, 2.0, 3.0, 4.0) - v;
    let s = n * n * n;
    let x = s.x;
    let y = s.y - 4.0 * s.x;
    let z = s.z - 4.0 * s.y + 6.0 * s.x;
    let w = 6.0 - x - y - z;
    return vec4<f32>(x, y, z, w) * (1.0 / 6.0);
}

fn sample_bicubic(use_after: bool, uv: vec2<f32>, tex_size: vec2<f32>) -> vec4<f32> {
    let tc_raw = uv * tex_size - 0.5;
    let fxy = fract(tc_raw);
    let tc = tc_raw - fxy;

    let xc = cubic_weight(fxy.x);
    let yc = cubic_weight(fxy.y);

    let c = tc.xxyy + vec2<f32>(-0.5, 1.5).xyxy;
    let s = vec4<f32>(xc.x + xc.y, xc.z + xc.w, yc.x + yc.y, yc.z + yc.w);
    let inv = vec2<f32>(1.0 / tex_size.x, 1.0 / tex_size.y);
    let offset = (c + vec4<f32>(xc.y, xc.w, yc.y, yc.w) / s) * inv.xxyy;

    var s0: vec4<f32>;
    var s1: vec4<f32>;
    var s2: vec4<f32>;
    var s3: vec4<f32>;
    if (use_after) {
        s0 = textureSampleLevel(after_tex, img_sampler, offset.xz, 0.0);
        s1 = textureSampleLevel(after_tex, img_sampler, offset.yz, 0.0);
        s2 = textureSampleLevel(after_tex, img_sampler, offset.xw, 0.0);
        s3 = textureSampleLevel(after_tex, img_sampler, offset.yw, 0.0);
    } else {
        s0 = textureSampleLevel(base_tex, img_sampler, offset.xz, 0.0);
        s1 = textureSampleLevel(base_tex, img_sampler, offset.yz, 0.0);
        s2 = textureSampleLevel(base_tex, img_sampler, offset.xw, 0.0);
        s3 = textureSampleLevel(base_tex, img_sampler, offset.yw, 0.0);
    }

    let sx = s.x / (s.x + s.y);
    let sy = s.z / (s.z + s.w);
    return mix(mix(s3, s2, sx), mix(s1, s0, sx), sy);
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

// Unified Linear-Light Develop (pixel-identical to develop_and_matte.wgsl & apply_develop_cpu)
fn apply_develop(col_in: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    // 1. Physical Exposure in linear light (+1 EV = 2x light)
    var c = max(col_in, vec3<f32>(0.0)) * exp2(u.dev_a.x);

    // 2. White balance Temperature & Tint
    c.x *= (1.0 + u.dev_b.x * 0.14 + u.dev_b.y * 0.04);
    c.y *= (1.0 - u.dev_b.y * 0.10);
    c.z *= (1.0 - u.dev_b.x * 0.14 + u.dev_b.y * 0.04);
    c = max(c, vec3<f32>(0.0));

    // 3. Perceptual Shadows & Highlights tone recovery
    let luma_lin = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    let luma_p = linear_to_srgb_ch(luma_lin);
    let sh_w = pow(clamp(1.0 - luma_p, 0.0, 1.0), 2.0);
    let hi_w = pow(clamp(luma_p, 0.0, 1.0), 2.0);
    let tone_ev = u.dev_a.w * 1.15 * sh_w + u.dev_a.z * 0.95 * hi_w;
    c *= exp2(tone_ev);

    // 4. Photographic Contrast around 18% middle gray (0.18 linear)
    if (abs(u.dev_a.y) > 0.0005) {
        let contrast_k = max(0.05, 1.0 + u.dev_a.y * 0.85);
        c = vec3<f32>(
            contrast_pivot_ch(c.x, contrast_k),
            contrast_pivot_ch(c.y, contrast_k),
            contrast_pivot_ch(c.z, contrast_k),
        );
    }

    // 5. Saturation & Vibrance in Rec.709 linear luminance
    let l2 = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    let max_ch = max(c.x, max(c.y, c.z));
    let min_ch = min(c.x, min(c.y, c.z));
    let cur_sat = clamp((max_ch - min_ch) / max(max_ch, 0.001), 0.0, 1.0);
    let sat_k = max(0.0, 1.0 + u.dev_b.z + u.dev_b.w * (1.0 - cur_sat));
    c = mix(vec3<f32>(l2), c, sat_k);

    // 6. Optical Vignette
    if (u.vignette_pad.x > 0.001) {
        let d = distance(uv, vec2<f32>(0.5, 0.5)) * 1.4142;
        c *= 1.0 - u.vignette_pad.x * smoothstep(0.45, 1.05, d);
    }
    return clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
}

// Serene Aero Prism Blue-Hour Alpine Atmosphere (used on Welcome stage & around non-full-bleed edges)
fn sample_welcome_atmosphere(uv: vec2<f32>) -> vec3<f32> {
    // Deep sapphire dusk sky transitioning to misty horizon & dark alpine lake mirror
    let sky_top = vec3<f32>(0.045, 0.075, 0.135);
    let sky_mid = vec3<f32>(0.115, 0.165, 0.255);
    let horizon = vec3<f32>(0.220, 0.285, 0.375);
    let lake_dark = vec3<f32>(0.028, 0.048, 0.072);

    let y = uv.y;
    var col: vec3<f32>;
    if (y < 0.56) {
        let t = y / 0.56;
        col = mix(sky_top, mix(sky_mid, horizon, smoothstep(0.35, 1.0, t)), t);
    } else {
        let t = (y - 0.56) / 0.44;
        col = mix(horizon * 0.48, lake_dark, smoothstep(0.0, 0.9, t));
    }

    // Subtle soft atmospheric light bloom near upper center
    let glow_d = distance(uv, vec2<f32>(0.52, 0.38));
    col += vec3<f32>(0.22, 0.30, 0.42) * exp(-glow_d * glow_d * 4.2) * 0.35;

    // Gentle distant mountain ridge silhouette (smooth procedural wave)
    let ridge_far = 0.50 - 0.10 * sin(uv.x * 5.2 + 0.6) - 0.055 * cos(uv.x * 11.4 - 0.8) - 0.025 * sin(uv.x * 23.0);
    let ridge_near = 0.55 - 0.07 * sin(uv.x * 3.8 + 2.1) - 0.045 * cos(uv.x * 9.2 + 0.5) - 0.015 * sin(uv.x * 19.0);

    if (y > ridge_far && y < 0.60) {
        let mist = smoothstep(ridge_far, 0.60, y);
        col = mix(vec3<f32>(0.085, 0.125, 0.185), col * 0.85, mist * 0.45);
    }
    if (y > ridge_near && y < 0.62) {
        col = mix(vec3<f32>(0.045, 0.072, 0.105), vec3<f32>(0.06, 0.09, 0.13), smoothstep(ridge_near, 0.62, y));
    }
    // Soft lake water reflection of ridges
    if (y >= 0.59) {
        let refl_y = 0.59 - (y - 0.59) * 0.72;
        if (refl_y > ridge_near) {
            col = mix(col, vec3<f32>(0.035, 0.058, 0.082), 0.55);
        }
        // Gentle water ripple sheen
        let ripple = sin(uv.y * 220.0 + uv.x * 14.0) * 0.5 + 0.5;
        col += vec3<f32>(0.06, 0.10, 0.14) * ripple * exp(-abs(uv.x - 0.5) * 3.2) * (1.0 - (y - 0.59) * 1.8) * 0.18;
    }

    // Subtle film vignette
    let vig = 1.0 - 0.34 * smoothstep(0.45, 1.15, distance(uv, vec2<f32>(0.5, 0.5)) * 1.4);
    return clamp(col * vig, vec3<f32>(0.0), vec3<f32>(1.0));
}

fn screen_px_to_img_uv(px: vec2<f32>) -> vec2<f32> {
    let screen_centered = px - u.viewport * 0.5;
    var rel = (screen_centered - u.pan) / max(u.scale, 0.0001);
    rel.x *= u.flip_h;
    let cs = cos(-u.rotation);
    let sn = sin(-u.rotation);
    let rot = vec2<f32>(rel.x * cs - rel.y * sn, rel.x * sn + rel.y * cs);
    return (rot / u.img_size) + vec2<f32>(0.5, 0.5);
}

fn eval_scene_color(px: vec2<f32>, crisp_mode: bool) -> vec3<f32> {
    let uv_scr = px / max(u.viewport, vec2<f32>(1.0, 1.0));

    if (u.has_image < 0.5) {
        return sample_welcome_atmosphere(uv_scr);
    }

    let uv = screen_px_to_img_uv(px);
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
        // Pure Aero Prism darkroom canvas — zero edge-pixel sampling so text/invoices never streak
        let center_d = distance(uv_scr, vec2<f32>(0.5, 0.46));
        let radial_lift = exp(-center_d * center_d * 2.4) * 0.014;
        let vig = 1.0 - 0.36 * smoothstep(0.38, 1.10, center_d * 1.28);
        let base_slate = vec3<f32>(0.016, 0.022, 0.034)
            + vec3<f32>(0.009, 0.014, 0.024) * (1.0 - uv_scr.y);
        return clamp(
            (base_slate + vec3<f32>(radial_lift * 0.72, radial_lift * 0.88, radial_lift * 1.15)) * vig,
            vec3<f32>(0.0),
            vec3<f32>(1.0),
        );
    }

    let use_after = (u.has_after > 0.5) && (u.split_active < 0.5 || uv_scr.x >= u.split_x);
    let active_tex_size = select(
        vec2<f32>(textureDimensions(base_tex)),
        vec2<f32>(textureDimensions(after_tex)),
        use_after
    );
    let texel_scale = u.scale * (u.img_size.x / max(active_tex_size.x, 1.0));

    var sampled: vec4<f32>;
    if (crisp_mode && texel_scale >= 8.0) {
        let snapped = (floor(uv * active_tex_size) + 0.5) / active_tex_size;
        if (use_after) {
            sampled = textureSampleLevel(after_tex, img_sampler, snapped, 0.0);
        } else {
            sampled = textureSampleLevel(base_tex, img_sampler, snapped, 0.0);
        }
    } else if (crisp_mode && texel_scale > 1.15) {
        sampled = sample_bicubic(use_after, uv, active_tex_size);
    } else {
        if (use_after) {
            sampled = textureSampleLevel(after_tex, img_sampler, uv, 0.0);
        } else {
            sampled = textureSampleLevel(base_tex, img_sampler, uv, 0.0);
        }
    }

    let apply_dev = (u.split_active < 0.5) || (u.has_after > 0.5) || (uv_scr.x >= u.split_x);
    var rgb = select(sampled.rgb, apply_develop(sampled.rgb, uv), apply_dev);

    if (crisp_mode && u.clipping_warn > 0.5) {
        // Evaluate highlight/shadow clipping in sRGB space matching 8-bit Histogram bins 0 & 255
        let srgb_col = linear_to_srgb(rgb);
        if (srgb_col.x >= 0.996 && srgb_col.y >= 0.996 && srgb_col.z >= 0.996) {
            rgb = vec3<f32>(0.90, 0.05, 0.11);
        } else if (srgb_col.x <= 0.004 && srgb_col.y <= 0.004 && srgb_col.z <= 0.004) {
            rgb = vec3<f32>(0.04, 0.50, 0.94);
        }
    }

    // Subtle darkroom transparency checkerboard behind transparent pixels
    if (sampled.a < 0.998) {
        let cell = floor(px / (11.0 * max(u.dpr, 1.0)));
        let checker = (cell.x + cell.y) - 2.0 * floor((cell.x + cell.y) * 0.5);
        let bg = mix(vec3<f32>(0.10, 0.12, 0.16), vec3<f32>(0.16, 0.19, 0.24), checker);
        rgb = mix(bg, rgb, sampled.a);
    }

    // Optical pixel grid fades in gently at >= 800% zoom per active texture texel
    if (crisp_mode && texel_scale >= 8.0) {
        let frac_p = fract(uv * active_tex_size);
        let edge = min(min(frac_p.x, 1.0 - frac_p.x), min(frac_p.y, 1.0 - frac_p.y));
        let line_a = (1.0 - smoothstep(0.0, 1.2 / texel_scale, edge)) * clamp((texel_scale - 8.0) / 8.0, 0.0, 0.28);
        rgb = mix(rgb, vec3<f32>(0.92, 0.95, 1.0), line_a);
    }

    return rgb;
}

fn sd_rounded_box(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let rad = min(r, min(b.x, b.y));
    let q = abs(p) - b + vec2<f32>(rad, rad);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0, 0.0))) - rad;
}

// 20-tap Vogel-disk Gaussian frosted glass blur directly over the live DX12 photo
fn sample_frosted_blur(px: vec2<f32>, radius_px: f32) -> vec3<f32> {
    var acc = eval_scene_color(px, false) * 0.16;
    var wsum = 0.16;
    let golden_angle = 2.39996323;
    for (var i = 1; i <= 20; i = i + 1) {
        let fi = f32(i);
        let r = sqrt(fi / 20.0) * radius_px;
        let ang = fi * golden_angle;
        let off = vec2<f32>(cos(ang), sin(ang)) * r;
        let w = exp(-(fi / 20.0) * 1.45);
        acc += eval_scene_color(px + off, false) * w;
        wsum += w;
    }
    return acc / wsum;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let px = in.uv_screen * u.viewport;
    var color = eval_scene_color(px, true);

    // See-through frosted alpha:
    // - Live photo pixels ALWAYS stay 100% opaque (photographic darkroom fidelity!)
    // - Welcome stage & outer non-photo surround honor user's VisionOS Backdrop Frost slider
    let backdrop_a = clamp(u.vignette_pad.y, 0.14, 1.0);
    let panel_a = clamp(u.vignette_pad.w, 0.74, 0.96);
    var out_alpha = 1.0;
    if (u.has_image < 0.5) {
        out_alpha = backdrop_a;
    } else {
        let img_uv = screen_px_to_img_uv(px);
        let outside_photo = img_uv.x < 0.0 || img_uv.x > 1.0 || img_uv.y < 0.0 || img_uv.y > 1.0;
        if (outside_photo && backdrop_a < 0.99) {
            out_alpha = clamp(backdrop_a * 0.85 + 0.14, 0.22, 1.0);
        }
    }

    // Hardware Before/After Split Curtain Divider Line + Handle
    if (u.has_image > 0.5 && u.split_active > 0.5) {
        let split_px = u.split_x * u.viewport.x;
        let dx = abs(px.x - split_px);
        let line_w = 1.25 * u.dpr;
        if (dx < line_w + 1.0) {
            let a = 1.0 - smoothstep(line_w * 0.5, line_w + 1.0, dx);
            color = mix(color, vec3<f32>(1.0, 1.0, 1.0), a * 0.88);
            out_alpha = max(out_alpha, a * 0.92);
        }
        // Center crystal drag handle circle
        let handle_d = distance(px, vec2<f32>(split_px, u.viewport.y * 0.5));
        let hr = 16.0 * u.dpr;
        if (handle_d < hr + 2.0 * u.dpr) {
            let rim = 1.0 - smoothstep(hr - 1.5 * u.dpr, hr + 1.5 * u.dpr, handle_d);
            let fill = 1.0 - smoothstep(hr - 2.0 * u.dpr, hr - 0.5 * u.dpr, handle_d);
            color = mix(color, vec3<f32>(0.96, 0.98, 1.0), rim * 0.85);
            color = mix(color, vec3<f32>(0.08, 0.11, 0.16), fill * 0.72);
            out_alpha = max(out_alpha, max(rim, fill) * 0.92);
        }
    }

    // Apply subtle background dimming BEFORE frosted glass regions when a modal is open
    // so the modal's own VisionOS frosted crystal card stays 100% luminous and clear!
    if (u.vignette_pad.z > 0.5) {
        color = mix(color, vec3<f32>(0.015, 0.025, 0.045), 0.52);
        out_alpha = max(out_alpha, 0.62);
    }

    // Apply VisionOS Real-Time Frosted Crystal Glass Regions (SDF + Golden-Angle Blur + Specular Rim)
    let blur_rad = 22.0 * max(u.dpr, 1.0);
    for (var i = 0; i < 6; i = i + 1) {
        let gmeta = u.glass_meta[i];
        if (gmeta.z < 0.5) {
            continue;
        }
        let rect = u.glass_rects[i];
        let half_sz = rect.zw * 0.5;
        let center = rect.xy + half_sz;
        let rel = px - center;
        let d = sd_rounded_box(rel, half_sz, gmeta.x);

        // Soft downward-offset ambient drop shadow just outside glass capsule
        let shadow_d = sd_rounded_box(rel - vec2<f32>(0.0, 4.5 * u.dpr), half_sz, gmeta.x);
        if (d > 0.0 && shadow_d > 0.0 && shadow_d < 24.0 * u.dpr) {
            let shadow = exp(-shadow_d / (8.5 * u.dpr)) * 0.26;
            color *= (1.0 - shadow);
        }

        // Inside glass capsule -> Real-time GPU Frosted Blur + VisionOS Satin Tint + Specular Edge Rim
        if (d <= 0.75 * u.dpr) {
            let aa = 1.0 - smoothstep(-0.75 * u.dpr, 0.75 * u.dpr, d);
            let blurred = sample_frosted_blur(px, blur_rad);

            // Subtle VisionOS frosted saturation lift + luminous crystal satin tint
            let luma_b = dot(blurred, vec3<f32>(0.2126, 0.7152, 0.0722));
            let sat_blur = mix(vec3<f32>(luma_b), blurred, 1.22);
            let tint_col = select(vec3<f32>(0.075, 0.105, 0.155), vec3<f32>(0.135, 0.175, 0.235), gmeta.w > 0.5);
            var glass = mix(sat_blur, tint_col, clamp(gmeta.y, 0.20, 0.84));

            // Gentle top-down luminous VisionOS inner sheen
            let norm_y = clamp((rel.y / max(half_sz.y, 1.0)) * 0.5 + 0.5, 0.0, 1.0);
            glass += vec3<f32>(0.22, 0.28, 0.36) * pow(1.0 - norm_y, 2.6) * 0.20;

            // Directional 1.15px specular crystal rim light + luminous top-center glint (Demo 3 signature!)
            let rim_band = smoothstep(-1.75 * u.dpr, -0.2 * u.dpr, d);
            let top_light = clamp(0.68 - (rel.y / max(half_sz.y, 1.0)) * 0.44 - (rel.x / max(half_sz.x, 1.0)) * 0.14, 0.24, 1.0);
            let top_glint = exp(-pow(rel.x / max(half_sz.x * 0.45, 1.0), 2.0)) * smoothstep(0.0, -half_sz.y * 0.85, rel.y);
            glass = mix(glass, vec3<f32>(0.94, 0.97, 1.0), clamp(rim_band * (top_light * 0.46 + top_glint * 0.38), 0.0, 0.88));

            color = mix(color, glass, aa);
            out_alpha = max(out_alpha, mix(out_alpha, panel_a, aa));
        }
    }

    return vec4<f32>(color, out_alpha);
}
