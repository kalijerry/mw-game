// 轻量画法的天空：一条渐变、太阳周围的光、晚霞、月亮和星星。雾也取这里的颜色，
// 远处地形因此直接融进它背后的天空。云由 cloud_layer 给出。返回分级之后的显示颜色。

fn sky_glow(dir: vec3<f32>) -> vec3<f32> {
    let up = clamp(dir.y, 0., 1.);
    // 地平线附近一层亮而淡，很快转深。
    let rise = 1. - exp(-3.4 * up);
    let deep = g.zenith.rgb * mix(vec3(1.), vec3(0.74, 0.88, 1.04), g.sun.w * (1. - g.shadow.w));
    var c = mix(g.horizon.rgb, deep, rise);
    let toward = dot(dir, g.sun.xyz);
    let s = max(toward, 0.);
    if on(FX_SKY) && g.zenith.w > 0. {
        // 只看水平方向上离太阳多近，决定地平线偏橙还是偏粉。
        let side = dot(normalize(dir.xz + vec2(1e-4, 0.)), normalize(g.sun.xz + vec2(1e-4, 0.))) * 0.5 + 0.5;
        let near = side * side * side;
        let low = mix(vec3(0.74, 0.50, 0.62), vec3(1.0, 0.60, 0.30), near);
        let mid = mix(vec3(0.46, 0.38, 0.62), vec3(0.86, 0.50, 0.46), near);
        let dusk = mix(mix(low, mid, smoothstep(0., 0.25, up)), vec3(0.22, 0.25, 0.52), smoothstep(0.10, 0.70, up));
        // 太阳落到地平线下以后，晚霞跟着暗下去。
        let lit = smoothstep(-0.20, 0.08, g.sun.y);
        c = mix(c, dusk * lit, g.zenith.w * 0.88 * lit);
    }
    // 夜里天边留一层深蓝，山和海才分得开。
    c += vec3(0.010, 0.026, 0.066) * (1. - smoothstep(-0.2, 0.05, g.sun.y)) * (1. - 0.6 * g.shadow.w) * exp(-3. * up);
    // 阴天头顶沉，太阳那边透亮。
    c *= mix(1., 0.80 + 0.22 * exp(-4. * up) + 0.24 * s * s, g.shadow.w);
    let s4 = s * s * s * s;
    let s16 = s4 * s4 * s4 * s4;
    let halo = s4 * 0.07 + s16 * 0.12 + s16 * s16 * s16 * s16 * 0.16;
    c += vec3(1., 0.76, 0.46) * halo * g.sun.w * sun_through();
    return grade(c);
}

// 太阳和月亮的圆面。月亮在太阳正对面。
fn discs(dir: vec3<f32>) -> vec3<f32> {
    let toward = dot(dir, g.sun.xyz);
    let clear = max(1. - g.shadow.w * 1.25, 0.);
    let sun = vec3(1., 0.88, 0.66) * smoothstep(0.9993, 0.9996, toward) * 1.5;
    let night = 1. - smoothstep(-0.1, 0.12, g.sun.y);
    let moon = vec3(0.78, 0.84, 0.95) * smoothstep(0.99968, 0.99980, -toward)
        + vec3(0.10, 0.14, 0.22) * pow(max(-toward, 0.), 180.);
    return (sun + moon * night) * clear;
}

// 按方向分格，每格至多一颗。
fn stars(dir: vec3<f32>) -> f32 {
    let night = (1. - smoothstep(-0.18, 0.02, g.sun.y)) * max(1. - g.shadow.w * 1.4, 0.);
    if LITE_STARS == 0 || night <= 0. || dir.y <= 0.02 { return 0.; }
    let at = dir.xz / (dir.y + 0.45) * 85.;
    let cell = vec2<i32>(floor(at));
    let pick = cell_hash(cell);
    if pick < 0.93 { return 0.; }
    let spot = vec2(cell_hash(cell + vec2(173, 59)), cell_hash(cell + vec2(37, 211))) * 0.6 + 0.2;
    let size = mix(0.10, 0.20, (pick - 0.93) / 0.07);
    return smoothstep(size, 0., distance(fract(at), spot)) * night * smoothstep(0.02, 0.3, dir.y) * 0.9;
}

struct Sky { @builtin(position) clip: vec4<f32>, @location(0) ndc: vec2<f32> }

@vertex fn sky_vs(@builtin(vertex_index) k: u32) -> Sky {
    let p = vec2(f32((k << 1u) & 2u), f32(k & 2u)) * 2. - 1.;
    return Sky(vec4(p, 1., 1.), p);
}

@fragment fn sky_fs(s: Sky) -> @location(0) vec4<f32> {
    let far = g.inv_eye_proj * vec4(s.ndc, 1., 1.);
    let dir = normalize(far.xyz / far.w);
    let above = (discs(dir) + stars(dir)) * step(0., dir.y);
    let c = cloud_layer(g.eye_time.xyz, dir, sky_glow(dir) + above);
    // 不到一级灰度的抖动，消掉缓慢渐变里的色带。
    let grain = fract(52.9829189 * fract(dot(s.clip.xy, vec2(0.06711056, 0.00583715)))) - 0.5;
    return encode(c + grain / 255.);
}
