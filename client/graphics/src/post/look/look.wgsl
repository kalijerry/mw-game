// 单遍合成增强：复用已有光晕金字塔（绝不叠两遍泛光）与曝光贴图，
// 依次执行雾化泛光、浦肯野暗视偏移、自适应锐化（CAS）、统一色调映射（SDR/HDR）、
// 映射前后三段调色、9 项 Look 调色、3D `.cube` LUT、输出 CDL、亮度加权胶片颗粒与暗角。
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var<uniform> params: LookParams;
@group(0) @binding(3) var glow: texture_2d<f32>;
@group(0) @binding(4) var exposure: texture_2d<f32>;
@group(0) @binding(5) var light: texture_2d<f32>;
@group(0) @binding(6) var lut_tex: texture_3d<f32>;

struct LookParams {
    bloom: f32,
    film: f32,
    gain: f32,
    vignette: f32,
    look_strength: f32,
    purkinje: f32,
    bloomy_fog: f32,
    hdr_mode: f32,       // 0 SDR, 1 HDR400, 2 HDR1000
    cas_sharpness: f32,
    film_grain: f32,
    lut_strength: f32,
    pad0: f32,
    contrast: f32,
    saturation: f32,
    vibrance: f32,
    temperature: f32,
    tint: f32,
    shoulder: f32,
    shadow_lift: f32,
    split_warmth: f32,
    bleach: f32,
    lut_min_r: f32,
    lut_min_g: f32,
    lut_min_b: f32,
    lut_inv_r: f32,
    lut_inv_g: f32,
    lut_inv_b: f32,
    pad7: f32,
    grade: Grade,
}

override to_linear: bool = false;

const CURVE_A = 1.6;
const CURVE_AD = 1.552;
const CURVE_B = 1.091526;
const CURVE_C = 0.338808;

struct Out { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32> }

@vertex fn vs(@builtin(vertex_index) k: u32) -> Out {
    let p = vec2(f32((k << 1u) & 2u), f32(k & 2u));
    return Out(vec4(p.x * 2. - 1., 1. - p.y * 2., 0., 1.), p);
}

fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }

fn edge(uv: vec2<f32>) -> f32 {
    let d = uv - 0.5;
    return 1. - params.vignette * smoothstep(0.15, 1., 2. * dot(d, d));
}

fn noise(p: vec2<u32>, k: u32) -> f32 {
    var h = p.x * 0x8da6b343u ^ p.y * 0xd8163841u ^ k * 0xcb1ab31fu;
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    return f32((h ^ (h >> 15u)) >> 8u) / 16777216.;
}

fn film_curve(seen: vec3<f32>) -> vec3<f32> {
    let x = mix(vec3(luma(seen)), seen, 0.95);
    let y = pow(x, vec3(CURVE_A)) / (pow(x, vec3(CURVE_AD)) * CURVE_B + CURVE_C);
    let grey = luma(y);
    let rgb = grey + (y - grey) / 0.95;
    // 最高通道过肩后整体压缩，保留高光梯度和通道比例。
    let peak = max(rgb.r, max(rgb.g, rgb.b));
    let over = max(peak - 0.90, 0.);
    let kept = over / (1. + over / (1. - 0.90));
    return clamp(rgb * (1. - (over - kept) / max(peak, 1e-4)), vec3(0.), vec3(1.));
}

fn tonemap_display(lin: vec3<f32>) -> vec3<f32> {
    let hdr = u32(params.hdr_mode + 0.5);
    if hdr == 1u || hdr == 2u {
        let peak = select(2.5, 5.0, hdr == 2u);
        let y = (lin * (1.0 + lin / (peak * peak))) / (1.0 + lin);
        return pow(clamp(y, vec3(0.0), vec3(1.0)), vec3(1.0 / 2.2));
    }
    if params.film > 0.5 {
        return pow(film_curve(lin), vec3(1.0 / 2.2));
    }
    return sqrt(1.0 - exp(-lin * 1.25));
}

fn apply_grade(base: vec3<f32>) -> vec3<f32> {
    var c = base;
    c *= vec3(
        1.0 + params.temperature * 0.14 + params.tint * 0.05,
        1.0 - params.tint * 0.08,
        1.0 - params.temperature * 0.14 + params.tint * 0.05,
    );
    let lum0 = luma(max(c, vec3(0.0)));
    c += vec3(params.shadow_lift * 0.16) * (1.0 - smoothstep(0.0, 0.55, lum0));
    c = (c - 0.5) * params.contrast + 0.5;
    let hi_w = smoothstep(0.55, 1.0, luma(clamp(c, vec3(0.0), vec3(1.0))));
    c -= params.shoulder * 0.18 * hi_w * (c - 0.55);
    let split_s = (1.0 - smoothstep(0.15, 0.6, lum0)) * params.split_warmth;
    let split_h = smoothstep(0.45, 0.9, lum0) * params.split_warmth;
    c += vec3(-0.08, 0.02, 0.09) * split_s + vec3(0.09, 0.02, -0.08) * split_h;
    if params.bleach > 0.0 {
        let bl = luma(clamp(c, vec3(0.0), vec3(1.0)));
        let bc = clamp(vec3((bl - 0.5) * 1.25 + 0.5), vec3(0.0), vec3(1.0));
        c = mix(c, bc, params.bleach * 0.65);
    }
    let gl = luma(clamp(c, vec3(0.0), vec3(1.0)));
    let mx = max(c.r, max(c.g, c.b));
    let mn = min(c.r, min(c.g, c.b));
    let vib = params.vibrance * (1.0 - clamp(mx - mn, 0.0, 1.0));
    c = vec3(gl) + (c - vec3(gl)) * max(params.saturation + vib, 0.0);
    return clamp(c, vec3(0.0), vec3(1.0));
}

@fragment fn finish(i: Out) -> @location(0) vec4<f32> {
    var c = max(textureSampleLevel(image, smooth_sampler, i.uv, 0.).rgb, vec3(0.));
    let spread = textureSampleLevel(glow, smooth_sampler, i.uv, 0.).rgb;
    let seen = textureLoad(exposure, vec2(0), 0).r * params.gain;
    let added = textureSampleLevel(light, smooth_sampler, i.uv, 0.).rgb;
    let is_film = params.film > 0.5;
    if is_film {
        if params.bloom > 0.0 || params.bloomy_fog > 0.0 {
            let amt = min(params.bloom * 0.12 + params.bloomy_fog * 0.35, 0.72);
            c = mix(c, spread / 5.0, amt);
        }
    } else {
        c += spread * (params.bloom + params.bloomy_fog * 0.18);
    }
    var lin = max((c + added) * seen, vec3(0.0));
    if params.purkinje > 0.0 {
        let lum = luma(lin);
        let scot = (1.0 - smoothstep(0.008, 0.09, lum)) * params.purkinje;
        let rod = dot(lin, vec3(0.03, 0.62, 0.35)) * vec3(0.68, 0.96, 1.32);
        lin = mix(lin, rod, scot * 0.85);
    }
    if params.cas_sharpness > 0.0 {
        let t = 1.0 / vec2<f32>(textureDimensions(image));
        let n = max(textureSampleLevel(image, smooth_sampler, i.uv + vec2(0.0, -t.y), 0.).rgb, vec3(0.0)) * seen;
        let s = max(textureSampleLevel(image, smooth_sampler, i.uv + vec2(0.0, t.y), 0.).rgb, vec3(0.0)) * seen;
        let e = max(textureSampleLevel(image, smooth_sampler, i.uv + vec2(t.x, 0.0), 0.).rgb, vec3(0.0)) * seen;
        let w = max(textureSampleLevel(image, smooth_sampler, i.uv + vec2(-t.x, 0.0), 0.).rgb, vec3(0.0)) * seen;
        let mn = min(min(n, s), min(e, min(w, lin)));
        let mx = max(max(n, s), max(e, max(w, lin)));
        let amp = clamp(min(luma(mn), max(0.0, 1.0 - luma(mx))) / max(luma(mx), 1e-4), 0.0, 1.0);
        let wt = -sqrt(amp) * (0.2 * params.cas_sharpness);
        lin = max((lin + (n + s + e + w) * wt) / max(1.0 + 4.0 * wt, 0.25), vec3(0.0));
    }
    let mask = u32(params.grade.balance.w);
    let mapped = tonemap_display(grade_scene(lin, mask));
    let base_disp = grade_display(mapped, mask);
    var out_c = base_disp;
    if params.look_strength > 0.0 {
        out_c = mix(base_disp, apply_grade(base_disp), params.look_strength);
    }
    if params.lut_strength > 0.0 {
        let dim = max(f32(textureDimensions(lut_tex).x), 2.0);
        let dmin = vec3(params.lut_min_r, params.lut_min_g, params.lut_min_b);
        let dinv = vec3(params.lut_inv_r, params.lut_inv_g, params.lut_inv_b);
        let norm = clamp((out_c - dmin) * dinv, vec3(0.0), vec3(1.0));
        let uvw = norm * ((dim - 1.0) / dim) + vec3(0.5 / dim);
        let lut_c = textureSampleLevel(lut_tex, smooth_sampler, uvw, 0.0).rgb;
        out_c = mix(out_c, lut_c, params.lut_strength);
    }
    if (mask & 64u) != 0u { out_c = grade_cdl(out_c); }
    let at = vec2<u32>(i.clip.xy);
    let tri = noise(at, 1u) + noise(at, 2u) - 1.0;
    let dither = select(0.0, tri / 255.0, is_film);
    let gl = luma(out_c);
    let extra = tri * params.film_grain * 0.08 * (0.35 + 0.65 * 4.0 * gl * (1.0 - gl));
    let shown = clamp(out_c + vec3(dither + extra), vec3(0.0), vec3(1.0)) * edge(i.uv);
    return vec4(select(shown, pow(shown, vec3(2.2)), to_linear), 1.0);
}
