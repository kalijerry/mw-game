// 光学镜头畸变（桶形/枕形/波浪）、等距/正射鱼眼、倍率色散、球差柔焦与 TAA 抖动重建。
@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var prev_hist: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@group(0) @binding(3) var<uniform> params: WarpParams;

struct WarpParams {
    aspect: f32,
    tan_half_fovy: f32,
    k1: f32,
    k2: f32,
    k3: f32,
    fit_scale: f32,
    lateral_ca: f32,
    fisheye_kind: f32,  // 0 none, 1 equidistant, 2 orthographic
    fisheye_crop: f32,  // 0 fill corners, 1 match width
    taa_blend: f32,
    jitter_x: f32,
    jitter_y: f32,
    soft_focus: f32,
    width: f32,
    height: f32,
    pad0: f32,
}

struct Out { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32> }

@vertex fn vs(@builtin(vertex_index) k: u32) -> Out {
    let p = vec2(f32((k << 1u) & 2u), f32(k & 2u));
    return Out(vec4(p.x * 2. - 1., 1. - p.y * 2., 0., 1.), p);
}

fn radial_factor(r2: f32) -> f32 {
    let r4 = r2 * r2;
    let r6 = r4 * r2;
    return max(1. - params.k1 * r2 - params.k2 * r4 - params.k3 * r6, 0.2);
}

fn map_uv(uv: vec2<f32>, ca_sign: f32) -> vec3<f32> {
    let aspect = max(params.aspect, 1e-3);
    let tan_half = max(params.tan_half_fovy, 1e-3);
    let p = vec2((uv.x - 0.5) * 2. * aspect, (uv.y - 0.5) * 2.);
    let r2 = dot(p, p);
    let r = sqrt(r2);
    let ca = 1. + params.lateral_ca * ca_sign * min(r2, 4.);
    var q = vec2(0.);
    if params.fisheye_kind < 0.5 {
        q = p * (radial_factor(r2) * params.fit_scale * ca);
    } else {
        let r_ref = select(sqrt(aspect * aspect + 1.), aspect, params.fisheye_crop > 0.5);
        let s = r / max(r_ref, 1e-4);
        let theta_max = min(atan(r_ref * tan_half), 1.48);
        let tan_max = max(tan(theta_max), 1e-4);
        var theta = s * theta_max;
        if params.fisheye_kind > 1.5 {
            if s > 1. { return vec3(0., 0., 0.); }
            theta = asin(clamp(s, 0., 1.)) * (theta_max / 1.5707963);
        }
        if theta >= 1.50 { return vec3(0., 0., 0.); }
        let r_src = (tan(theta) / tan_max) * r_ref * ca;
        q = p * select(1., r_src / r, r > 1e-6);
    }
    let su = q.x / (2. * aspect) + 0.5 - params.jitter_x / max(params.width, 1.);
    let sv = q.y / 2. + 0.5 - params.jitter_y / max(params.height, 1.);
    let inside = su >= 0. && su <= 1. && sv >= 0. && sv <= 1.;
    return vec3(su, sv, select(0., 1., inside));
}

fn sample_channel(uv: vec2<f32>, ch: i32, ca_sign: f32) -> f32 {
    let m = map_uv(uv, ca_sign);
    // 普通镜头在边缘沿用采样器的钳位，避免某一色道越界时冒出彩线。
    if params.fisheye_kind > 0.5 && m.z < 0.5 { return 0.; }
    let c = textureSampleLevel(src, samp, m.xy, 0.);
    if ch == 0 { return c.r; }
    if ch == 1 { return c.g; }
    return c.b;
}

fn sample_warped(uv: vec2<f32>) -> vec3<f32> {
    let mg = map_uv(uv, 0.);
    // 波浪畸变的最大倍率可能落在边中间，只有鱼眼投影需要裁黑。
    if params.fisheye_kind > 0.5 && mg.z < 0.5 { return vec3(0.); }
    var col = textureSampleLevel(src, samp, mg.xy, 0.).rgb;
    if params.lateral_ca > 1e-5 {
        col.r = sample_channel(uv, 0, 1.);
        col.b = sample_channel(uv, 2, -1.);
    }
    if params.soft_focus > 1e-4 {
        let t = vec2(2.5 / max(params.width, 1.), 2.5 / max(params.height, 1.));
        let halo = (
            textureSampleLevel(src, samp, clamp(mg.xy + vec2(t.x, 0.), vec2(0.), vec2(1.)), 0.).rgb
            + textureSampleLevel(src, samp, clamp(mg.xy - vec2(t.x, 0.), vec2(0.), vec2(1.)), 0.).rgb
            + textureSampleLevel(src, samp, clamp(mg.xy + vec2(0., t.y), vec2(0.), vec2(1.)), 0.).rgb
            + textureSampleLevel(src, samp, clamp(mg.xy - vec2(0., t.y), vec2(0.), vec2(1.)), 0.).rgb
        ) * 0.25;
        col = mix(col, halo, clamp(params.soft_focus * 0.5, 0., 0.6));
    }
    return col;
}

@fragment fn fs(i: Out) -> @location(0) vec4<f32> {
    let cur = sample_warped(i.uv);
    if params.taa_blend <= 0. {
        return vec4(cur, 1.);
    }
    let texel = vec2(1. / max(params.width, 1.), 1. / max(params.height, 1.));
    var lo = cur;
    var hi = cur;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            if dx == 0 && dy == 0 { continue; }
            let n = sample_warped(i.uv + vec2(f32(dx), f32(dy)) * texel);
            lo = min(lo, n);
            hi = max(hi, n);
        }
    }
    let hist = clamp(textureSampleLevel(prev_hist, samp, i.uv, 0.).rgb, lo, hi);
    return vec4(mix(cur, hist, params.taa_blend), 1.);
}

@fragment fn fs_copy(i: Out) -> @location(0) vec4<f32> {
    return textureSampleLevel(src, samp, i.uv, 0.);
}
