// MinImage — Unified DX12 Full-Bleed Darkroom Viewport + Sequoia Frosted Glass Shader
// Renders:
// 1. Calm 2-tone diagonal Plum Slate + Warm Silver Welcome Canvas (zero neon orbs / zero blue mountains)
//    OR 100% optically-neutral Photographic Darkroom / Gallery canvas around loaded photos
// 2. Catmull-Rom Bicubic upsampling (>115%), Crisp Nearest + Optical Pixel Grid (>=800%)
// 3. Live 9-parameter Develop color grading, Highlight/Shadow Clipping Warning, Before/After Split Curtain
// 4. Tactile Sequoia Real-Time Frosted Glass (20-tap Vogel Gaussian) + 1px Top Specular Hairline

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
    vignette_pad: vec4<f32>,   // vignette, blur_strength, modal_open, is_light_mode
    crop_rect: vec4<f32>,      // [left, top, right, bottom] in normalized image UV (0..1)
    crop_meta: vec4<f32>,      // [crop_editing (0/1), crop_active (0/1), 0, 0]
    // Up to 6 detached floating frosted-glass regions in PHYSICAL px: [x, y, w, h]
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

// Calm macOS Sequoia / Arc 2-Tone Diagonal Editorial Wash (Plum Slate + Warm Silver)
// Zero neon orbs, zero alpine silhouettes — pure studio photographic craft.
fn sample_welcome_atmosphere(uv: vec2<f32>, px: vec2<f32>) -> vec3<f32> {
    let diag = clamp(uv.x * 0.62 + uv.y * 0.38, 0.0, 1.0);
    let vert = clamp(uv.y, 0.0, 1.0);

    var col: vec3<f32>;
    if (u.vignette_pad.w > 0.5) {
        // Warm Gallery Porcelain + Soft Plum Mist (top-left) -> Warm Sand Silver (bottom-right) [linear RGB]
        let plum_mist = vec3<f32>(0.831, 0.784, 0.896);
        let alabaster = vec3<f32>(0.913, 0.905, 0.871);
        let warm_silver = vec3<f32>(0.888, 0.823, 0.745);
        col = mix(plum_mist, alabaster, smoothstep(0.0, 0.52, diag));
        col = mix(col, warm_silver, smoothstep(0.45, 1.0, diag));
        col = mix(col, alabaster, vert * 0.16);
    } else {
        // Darkroom Graphite + Deep Plum Slate (top-left) -> Warm Taupe-Silver (bottom-right)
        let plum_slate = vec3<f32>(0.155, 0.116, 0.205);
        let graphite = vec3<f32>(0.082, 0.080, 0.096);
        let warm_slate = vec3<f32>(0.152, 0.132, 0.120);
        col = mix(plum_slate, graphite, smoothstep(0.0, 0.52, diag));
        col = mix(col, warm_slate, smoothstep(0.46, 1.0, diag));
        col = mix(col, graphite, vert * 0.18);
    }

    // Ultra-subtle architectural hairline grid (64px pitch, < 2.2% contrast)
    let pitch = 64.0 * max(u.dpr, 1.0);
    let gx = abs(fract(px.x / pitch) - 0.5) * pitch;
    let gy = abs(fract(px.y / pitch) - 0.5) * pitch;
    let line = 1.0 - smoothstep(0.0, 1.15 * max(u.dpr, 1.0), min(gx, gy));
    let grid_col = select(vec3<f32>(0.17, 0.165, 0.20), vec3<f32>(0.76, 0.75, 0.73), u.vignette_pad.w > 0.5);
    col = mix(col, grid_col, line * 0.14);

    return clamp(col, vec3<f32>(0.0), vec3<f32>(1.0));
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
        return sample_welcome_atmosphere(uv_scr, px);
    }

    let uv = screen_px_to_img_uv(px);
    let outside_img = uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0;
    let outside_applied_crop = (u.crop_meta.x < 0.5)
        && (u.crop_meta.y > 0.5)
        && (uv.x < u.crop_rect.x || uv.x > u.crop_rect.z || uv.y < u.crop_rect.y || uv.y > u.crop_rect.w);
    if (outside_img || outside_applied_crop) {
        // Optically neutral photographic darkroom (#121215) / warm gallery surround — zero color cast!
        if (u.vignette_pad.w > 0.5) {
            return vec3<f32>(0.916, 0.910, 0.892);
        }
        return vec3<f32>(0.071, 0.071, 0.082);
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

    // Neutral transparency checkerboard behind transparent pixels (adapts to Darkroom / Warm Gallery Light)
    if (sampled.a < 0.998) {
        let cell = floor(px / (11.0 * max(u.dpr, 1.0)));
        let checker = (cell.x + cell.y) - 2.0 * floor((cell.x + cell.y) * 0.5);
        let c_a = select(vec3<f32>(0.11, 0.11, 0.122), vec3<f32>(0.77, 0.765, 0.75), u.vignette_pad.w > 0.5);
        let c_b = select(vec3<f32>(0.165, 0.165, 0.18), vec3<f32>(0.87, 0.865, 0.85), u.vignette_pad.w > 0.5);
        let bg = mix(c_a, c_b, checker);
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

    // Interactive Non-Destructive Crop & Straighten Overlay (Rule-of-Thirds + Corner Brackets)
    if (u.has_image > 0.5 && u.crop_meta.x > 0.5) {
        let uv_c = screen_px_to_img_uv(px);
        let in_img = uv_c.x >= 0.0 && uv_c.x <= 1.0 && uv_c.y >= 0.0 && uv_c.y <= 1.0;
        let in_crop = uv_c.x >= u.crop_rect.x
            && uv_c.x <= u.crop_rect.z
            && uv_c.y >= u.crop_rect.y
            && uv_c.y <= u.crop_rect.w;

        if (in_img && !in_crop) {
            let scrim_c = select(vec3<f32>(0.03, 0.03, 0.04), vec3<f32>(0.92, 0.91, 0.89), u.vignette_pad.w > 0.5);
            color = mix(color, scrim_c, 0.62);
        }

        let px_u = max(u.scale * u.img_size.x, 1.0);
        let px_v = max(u.scale * u.img_size.y, 1.0);
        let dl = abs(uv_c.x - u.crop_rect.x) * px_u;
        let dr = abs(uv_c.x - u.crop_rect.z) * px_u;
        let dt = abs(uv_c.y - u.crop_rect.y) * px_v;
        let db = abs(uv_c.y - u.crop_rect.w) * px_v;

        let tol_border = 1.25 * u.dpr;
        let near_x = uv_c.x >= u.crop_rect.x - tol_border / px_u && uv_c.x <= u.crop_rect.z + tol_border / px_u;
        let near_y = uv_c.y >= u.crop_rect.y - tol_border / px_v && uv_c.y <= u.crop_rect.w + tol_border / px_v;

        let on_v_edge = (min(dl, dr) <= tol_border) && near_y;
        let on_h_edge = (min(dt, db) <= tol_border) && near_x;
        if (on_v_edge || on_h_edge) {
            color = mix(color, vec3<f32>(0.95, 0.94, 0.96), 0.92);
        }

        // L-shaped tactile corner brackets (18px arms)
        let arm = 18.0 * u.dpr;
        let thick = 2.6 * u.dpr;
        let corner_h = (min(dt, db) <= thick) && near_x && (min(dl, dr) <= arm);
        let corner_v = (min(dl, dr) <= thick) && near_y && (min(dt, db) <= arm);
        if (corner_h || corner_v) {
            color = mix(color, vec3<f32>(0.98, 0.97, 0.99), 0.96);
        }

        // Subtle Rule-of-Thirds guide inside active crop frame
        if (in_crop) {
            let cw = max(u.crop_rect.z - u.crop_rect.x, 0.001);
            let ch = max(u.crop_rect.w - u.crop_rect.y, 0.001);
            let g1x = abs(uv_c.x - (u.crop_rect.x + cw * 0.33333)) * px_u;
            let g2x = abs(uv_c.x - (u.crop_rect.x + cw * 0.66667)) * px_u;
            let g1y = abs(uv_c.y - (u.crop_rect.y + ch * 0.33333)) * px_v;
            let g2y = abs(uv_c.y - (u.crop_rect.y + ch * 0.66667)) * px_v;
            if (min(min(g1x, g2x), min(g1y, g2y)) <= 0.75 * u.dpr) {
                color = mix(color, vec3<f32>(1.0, 1.0, 1.0), 0.30);
            }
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
        }
        // Center crystal drag handle circle
        let handle_d = distance(px, vec2<f32>(split_px, u.viewport.y * 0.5));
        let hr = 16.0 * u.dpr;
        if (handle_d < hr + 2.0 * u.dpr) {
            let rim = 1.0 - smoothstep(hr - 1.5 * u.dpr, hr + 1.5 * u.dpr, handle_d);
            let fill = 1.0 - smoothstep(hr - 2.0 * u.dpr, hr - 0.5 * u.dpr, handle_d);
            color = mix(color, vec3<f32>(0.96, 0.98, 1.0), rim * 0.85);
            color = mix(color, vec3<f32>(0.08, 0.11, 0.16), fill * 0.72);
        }
    }

    // Apply subtle background dimming BEFORE frosted glass regions when a modal is open
    if (u.vignette_pad.z > 0.5) {
        let scrim = select(vec3<f32>(0.006, 0.006, 0.010), vec3<f32>(0.18, 0.17, 0.21), u.vignette_pad.w > 0.5);
        let scrim_a = select(0.58, 0.28, u.vignette_pad.w > 0.5);
        color = mix(color, scrim, scrim_a);
    }

    // Apply macOS Sequoia / Arc Tactile Frosted Glass Regions (20-tap Gaussian + 1px Top Specular Edge)
    let blur_rad = 18.0 * max(u.dpr, 1.0);
    let is_light = u.vignette_pad.w > 0.5;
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

        // Natural soft physical drop shadow outside floating panel (continuous from card rim)
        let shadow_d = sd_rounded_box(rel - vec2<f32>(0.0, 4.5 * u.dpr), half_sz, gmeta.x);
        if (d > 0.0 && shadow_d < 26.0 * u.dpr) {
            let shadow_strength = select(0.32, 0.10, is_light);
            let falloff = exp(-max(shadow_d, 0.0) / (8.5 * u.dpr));
            let fade_tail = 1.0 - smoothstep(16.0 * u.dpr, 26.0 * u.dpr, shadow_d);
            let shadow = falloff * fade_tail * shadow_strength;
            color *= (1.0 - shadow);
        }

        // Inside panel -> Airy Frosted Glass (80-88% studio legibility) + Crisp 1px Hairline Border
        if (d <= 0.75 * u.dpr) {
            let aa = 1.0 - smoothstep(-0.75 * u.dpr, 0.75 * u.dpr, d);
            let blurred = sample_frosted_blur(px, blur_rad);

            let luma_b = dot(blurred, vec3<f32>(0.2126, 0.7152, 0.0722));
            let sat_blur = mix(vec3<f32>(luma_b), blurred, 1.12);

            var tint_col: vec3<f32>;
            var eff_alpha: f32;
            if (is_light) {
                tint_col = select(vec3<f32>(0.935, 0.928, 0.910), vec3<f32>(0.973, 0.965, 0.947), gmeta.w > 0.5);
                eff_alpha = clamp(max(gmeta.y, 0.84), 0.84, 0.94);
            } else {
                tint_col = select(vec3<f32>(0.108, 0.106, 0.126), vec3<f32>(0.132, 0.128, 0.154), gmeta.w > 0.5);
                eff_alpha = clamp(max(gmeta.y, 0.78), 0.78, 0.90);
            }
            var glass = mix(sat_blur, tint_col, eff_alpha);

            // Subtle vertical satin depth (~3% sheen, zero glare)
            let norm_y = clamp((rel.y / max(half_sz.y, 1.0)) * 0.5 + 0.5, 0.0, 1.0);
            if (!is_light) {
                glass += vec3<f32>(0.024, 0.022, 0.032) * pow(1.0 - norm_y, 2.2);
            } else {
                glass += vec3<f32>(0.014, 0.014, 0.014) * (1.0 - norm_y);
            }

            // Crisp 1px perimeter hairline + subtle 1px top specular edge (macOS Sequoia signature)
            let rim_band = smoothstep(-1.35 * u.dpr, -0.15 * u.dpr, d);
            let is_top_edge = smoothstep(0.0, -half_sz.y * 0.65, rel.y);
            if (is_light) {
                let border_c = mix(vec3<f32>(0.68, 0.67, 0.71), vec3<f32>(1.0, 1.0, 1.0), is_top_edge * 0.72);
                glass = mix(glass, border_c, rim_band * 0.55);
            } else {
                let border_alpha = 0.14 + is_top_edge * 0.18;
                glass = mix(glass, vec3<f32>(0.88, 0.86, 0.94), rim_band * border_alpha);
            }

            color = mix(color, glass, aa);
        }
    }

    return vec4<f32>(color, 1.0);
}
