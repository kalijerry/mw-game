// 中云：低云和高处丝状云之间一层有厚度的高积云，小团一排排，团之间露出蓝缝；阴天是薄的云幕。
// 只在新云层打开时画，取代原来当一张纸的鳞片云。
const MID_LOW = 720.;
const MID_TALL = 160.;
// 每格的消光系数，最厚处从下到上的光学厚度约 2.5。
const MID_THICK = 0.026;

fn mid_base() -> f32 { return MID_LOW + cloud_lift(); }

// 平面上一点中云有多少，0..1。高云少的日子整天没有。`amount` 是当地的云量偏移。
fn mid_field(p: vec2<f32>, amount: f32) -> f32 {
    let veils = day.weather.z;
    let any_at_all = smoothstep(0.28, 0.40, veils);
    if any_at_all <= 0. { return 0.; }
    let wide = flat_grain(GRAIN_MID_FIELD, p, 0.6);
    // 同一片里也有疏有密，小团才不会大小一律。
    let bank = smoothstep(0.40, 0.66, wide.r) + (wide.g - 0.5) * 0.7;
    return clamp(bank + (veils - 0.6) * 0.9 + 0.3 * amount, 0., 1.) * any_at_all;
}

// 云里一点的浓度。`blur` 的 x 抹平碎边，y 把小团抹成一片：步子或距离比它们大时看不准。
fn mid_density(p: vec3<f32>, field: f32, blur: vec2<f32>) -> f32 {
    let h = (p.y - mid_base()) / MID_TALL;
    let shape = smoothstep(0., 0.35, h) * (1. - smoothstep(0.55, 1., h));
    if field * shape <= 0. { return 0.; }
    let roll = mix(deep_grain(GRAIN_MID_ROLL, p, 340.).r, 0.52, blur.y);
    let solid = roll - mix(0.74, 0.36, field) - (1. - shape) * 0.10;
    var cell = 0.;
    if solid > 0. {
        var puff = 0.5;
        if blur.x < 1. { puff = mix(deep_grain(GRAIN_MID_PUFF, p, 210.).g, 0.5, blur.x); }
        cell = clamp((solid - (1. - puff) * 0.16) * 5., 0., 1.) * smoothstep(0., 0.25, field);
    }
    let grey = day.cloud.w;
    if grey > 0. { cell = mix(cell, field * (0.08 + 0.3 * roll), grey); }
    return cell * shape;
}

// 中云挡住的部分按距离的倒数累加，给 cloud_pace。
var<private> mid_nearness: f32;

fn mid_clouds(at: vec3<f32>, dir: vec3<f32>, c: f32, above: vec3<f32>, steps: i32, sun_steps: i32, jitter: f32) -> vec4<f32> {
    mid_nearness = 0.;
    let steep = abs(dir.y);
    if steep < select(0.01, 0.0001, styled_clouds()) { return vec4(0.); }
    let base = mid_base();
    let a = (base - at.y) / dir.y;
    let b = (base + MID_TALL - at.y) / dir.y;
    let near = max(min(a, b), 0.);
    var far = min(max(a, b), near + 1600.);
    if styled_clouds() { far = style_span(near, max(a, b), 1600.); }
    if far <= near || (near > 9000. && !styled_clouds()) { return vec4(0.); }
    // 穿过去的一刻淡出，不会闪一下。
    var seen = exp(-near / 8000.) * smoothstep(0.01, 0.09, steep) * sheet_near(base + 0.5 * MID_TALL, at.y);
    if styled_clouds() { seen = style_fade(near) * sheet_near(base + 0.5 * MID_TALL, at.y); }
    if seen <= 0. { return vec4(0.); }
    let amount = weather_at(at.xz + dir.xz * mix(near, far, 0.5)).x;
    let stride = (far - near) / f32(steps);
    let blur = vec2(smoothstep(30., 110., stride), max(smoothstep(100., 220., stride), smoothstep(3000., 8500., near)));
    let sun = cloud_sun() * sheet_light();
    var light = vec3(0.);
    var clear = 1.;
    for (var k = 0; k < steps; k++) {
        let away = near + (f32(k) + jitter) * stride;
        let p = at + dir * away;
        let field = mid_field(p.xz, amount);
        let d = mid_density(p, field, blur);
        if d <= 0. { continue; }
        let through = exp(-d * stride * MID_THICK);
        let weight = clear * (1. - through);
        var depth = 0.;
        var gone = 0.;
        var reach = 12.;
        for (var j = 0; j < sun_steps; j++) {
            depth += mid_density(p + g.sun.xyz * (gone + reach * 0.5), field, vec2(1., blur.y)) * reach;
            gone += reach;
            reach *= 2.;
        }
        let h = clamp((p.y - base) / MID_TALL, 0., 1.);
        light += weight * (sun * cloud_glow(depth * MID_THICK, c) * 0.9 + above * mix(0.38, 0.6, h));
        mid_nearness += weight / max(away, 1.);
        clear *= through;
        if clear < 0.02 { clear = 0.; break; }
    }
    mid_nearness *= seen;
    return vec4(light, 1. - clear) * seen;
}

// 低云以上的几层合在一起。往上看中云挡着丝状云，往下看反过来。
fn upper_clouds(at: vec3<f32>, dir: vec3<f32>, c: f32, above: vec3<f32>, steps: i32, jitter: f32) -> vec4<f32> {
    let thin = high_clouds(at, dir, c, above);
    if !layered_sky() { return thin; }
    let few = steps <= 10;
    let mid = mid_clouds(at, dir, c, above, select(10, 4, few), select(3, 1, few), jitter);
    let pace = vec2(1., 1.7) * mid_nearness;
    if dir.y < 0. {
        cloud_pace += pace * (1. - thin.a);
        return thin + mid * (1. - thin.a);
    }
    cloud_pace = pace + cloud_pace * (1. - mid.a);
    return mid + thin * (1. - mid.a);
}

// 日光到云底平面上 `at` 这条路上穿过中云的光学厚度，一次取样近似。
fn mid_shadow(at: vec2<f32>) -> f32 {
    let height = mid_base() + 0.45 * MID_TALL;
    let q = at + g.sun.xz * ((height - CLOUD_LOW - cloud_lift()) / g.sun.y);
    let field = mid_field(q, sky_weather.x);
    return mid_density(vec3(q.x, height, q.y), field, vec2(1., 0.)) * 0.6 * MID_TALL * MID_THICK;
}
