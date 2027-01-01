// 轻量画法的云。形状和浓度用 clouds.wgsl 的公式，沿视线少走几步，画进缩小的云图，
// 天空再从云图上取。水面倒影只取云图里已经有的部分，不另算。

// 沿视线看到的云：rgb 是已乘覆盖率的显示颜色，a 是覆盖率。`jitter` 0..1 错开起点。
fn march_clouds(at: vec3<f32>, dir: vec3<f32>, jitter: f32) -> vec4<f32> {
    if abs(dir.y) < 0.015 { return vec4(0.); }
    let a = (CLOUD_LOW - at.y) / dir.y;
    let b = (CLOUD_HIGH - at.y) / dir.y;
    let near = max(min(a, b), 0.);
    let far = min(max(a, b), near + 900.);
    if far <= near || near > 7000. { return vec4(0.); }

    let up = smoothstep(-0.10, 0.10, g.sun.y);
    let toward = max(dot(dir, g.sun.xyz), 0.);
    let grey = g.shadow.w;
    // 对着太阳的云边发亮。
    let silver = 0.9 + 1.2 * pow(toward, 10.);
    let sun = mix(vec3(1.45, 1.40, 1.32), vec3(1.45, 0.86, 0.40), g.zenith.w) * up * silver * mix(1., 0.13, grey);
    let sky = to_linear(mix(g.horizon.rgb, g.zenith.rgb, 0.35));
    let shade = mix(sky, vec3(dot(sky, vec3(0.30, 0.59, 0.11))), 0.35) * mix(vec3(1.), vec3(0.84, 1.05, 1.22), grey);
    // 晨昏时背光面带粉紫；夜里只剩一点月光。
    let ambient = mix(shade * mix(1.0, 0.95, grey), vec3(0.17, 0.14, 0.14) * up, g.zenith.w * 0.7)
        + vec3(0.006, 0.010, 0.020);

    // 阴天整层云都透光，薄的地方不该是一个个亮点；明暗改由大片的厚薄给出。
    let broad = mix(1., 1.55 - 1.1 * flat_grain(GRAIN_COVER_WIDE, (at + dir * near).xz * 0.8, 0.3).r, grey);
    let stride = (far - near) / f32(LITE_CLOUD_STEPS);
    var light = vec3(0.);
    var clear = 1.;
    for (var k = 0; k < LITE_CLOUD_STEPS; k++) {
        let p = at + dir * (near + (f32(k) + jitter) * stride);
        let amount = cloud_cover(p.xz);
        let d = cloud_density(p, amount);
        if d <= 0. { continue; }
        let h = clamp((p.y - CLOUD_LOW) / (CLOUD_HIGH - CLOUD_LOW), 0., 1.);
        let depth = cloud_depth_to_sun(p, amount, LITE_CLOUD_SUN_STEPS) * CLOUD_THICK;
        // 云里多次散射，深处不会全黑：用一条衰减更慢的曲线补上。
        let lit = mix(max(exp(-depth), 0.30 * exp(-depth * 0.2)), 0.3, 0.85 * grey);
        let through = exp(-d * stride * CLOUD_THICK);
        light += clear * (1. - through) * broad * (sun * lit + ambient * (0.45 + 0.8 * h));
        clear *= through;
        if clear < 0.03 { clear = 0.; break; }
    }
    let cover = 1. - clear;
    if cover <= 0. { return vec4(0.); }
    // 远处的云融进地平线的霭里。
    let seen = cover * exp(-near / 4600.) * smoothstep(0.015, 0.08, abs(dir.y));
    return vec4(grade(tone(light / cover)) * seen, seen);
}

@fragment fn clouds_fs(s: Sky) -> @location(0) vec4<f32> {
    let far = g.inv_eye_proj * vec4(s.ndc, 1., 1.);
    // 相邻 2×2 格各差四分之一步，天空取样时正好平均掉。
    let cell = vec2<i32>(s.clip.xy) & vec2(1);
    let jitter = f32(cell.x) * 0.5 + f32(cell.y) * 0.25 + 0.125;
    return march_clouds(g.eye_time.xyz, normalize(far.xyz / far.w), jitter);
}

// 水面里的云：倒影方向落在画面里才有，越靠边越淡。
fn mirrored_clouds(at: vec3<f32>, dir: vec3<f32>, back: vec3<f32>) -> vec3<f32> {
    if !on(FX_CLOUDS) { return back; }
    let c = on_film(g.eye_time.xyz + dir);
    if c.w <= 0. { return back; }
    let edge = max(abs(c.x), abs(c.y)) / c.w;
    if edge >= 1. { return back; }
    let s = cloud_seen(g.eye_time.xyz, dir) * smoothstep(1., 0.8, edge);
    return back * (1. - s.a) + s.rgb;
}
