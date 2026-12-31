// 分层画法的云步进、云图和水面倒影。公共部分见 clouds.wgsl。

// 沿视线看到的云：rgb 是已乘覆盖率的显示颜色，a 是覆盖率。`jitter` 0..1 错开起点。
fn march_clouds(at: vec3<f32>, dir: vec3<f32>, steps: i32, sun_steps: i32, jitter: f32) -> vec4<f32> {
    if abs(dir.y) < 0.015 { return vec4(0.); }
    let a = (CLOUD_LOW - at.y) / dir.y;
    let b = (CLOUD_HIGH - at.y) / dir.y;
    let near = max(min(a, b), 0.);
    let far = min(max(a, b), near + 1100.);
    if far <= near || near > 9000. { return vec4(0.); }

    let up = smoothstep(-0.10, 0.10, g.sun.y);
    let toward = max(dot(dir, g.sun.xyz), 0.);
    // 对着太阳的云边发亮。
    let silver = 0.85 + 1.1 * pow(toward, 12.);
    let sun = mix(vec3(2.1, 2.0, 1.86), vec3(2.6, 1.15, 0.62), g.zenith.w) * up * silver * sun_through();
    let sky = mix(g.horizon.rgb, g.zenith.rgb, 0.35);
    let grey = vec3(dot(sky, vec3(0.30, 0.59, 0.11)));
    let day = to_linear(mix(sky, grey, 0.45)) * mix(1.1, 1.0, g.shadow.w) + vec3(0.004, 0.005, 0.009);
    // 晨昏时四周都是霞光，背光面也带粉。
    let ambient = mix(day, vec3(0.46, 0.21, 0.27) * up, g.zenith.w * 0.75);

    let stride = (far - near) / f32(steps);
    var light = vec3(0.);
    var clear = 1.;
    for (var k = 0; k < steps; k++) {
        let p = at + dir * (near + (f32(k) + jitter) * stride);
        let amount = cloud_cover(p.xz);
        let d = cloud_density(p, amount);
        if d <= 0. { continue; }
        let depth = cloud_depth_to_sun(p, amount, sun_steps) * CLOUD_THICK;
        // 云里多次散射，深处不会全黑：用一条衰减更慢的曲线补上。
        let lit = max(exp(-depth), 0.32 * exp(-depth * 0.22));
        let h = clamp((p.y - CLOUD_LOW) / (CLOUD_HIGH - CLOUD_LOW), 0., 1.);
        let c = sun * lit + ambient * (0.55 + 0.65 * h);
        let through = exp(-d * stride * CLOUD_THICK);
        light += clear * (1. - through) * c;
        clear *= through;
        if clear < 0.02 { clear = 0.; break; }
    }
    let cover = 1. - clear;
    if cover <= 0. { return vec4(0.); }
    // 远处的云融进地平线的霭里。
    let seen = cover * exp(-near / 5200.) * smoothstep(0.015, 0.07, abs(dir.y));
    return vec4(tone(light / cover) * seen, seen);
}

// 三分之一分辨率的云图，区块渲染器在主通道之前画。
@fragment fn clouds_fs(s: Sky) -> @location(0) vec4<f32> {
    let far = g.inv_eye_proj * vec4(s.ndc, 1., 1.);
    let dir = normalize(far.xyz / far.w);
    // 相邻 2×2 格各差四分之一步，天空取样时正好平均掉。
    let cell = vec2<i32>(s.clip.xy) & vec2(1);
    let jitter = f32(cell.x) * 0.5 + f32(cell.y) * 0.25 + 0.125;
    return march_clouds(g.eye_time.xyz, dir, 24, 3, jitter);
}

// 波纹会打散细节，倒影少走几步就够。
fn mirrored_clouds(at: vec3<f32>, dir: vec3<f32>, back: vec3<f32>) -> vec3<f32> {
    if !on(FX_CLOUDS) { return back; }
    let s = march_clouds(at, dir, 8, 1, 0.5);
    return back * (1. - s.a) + s.rgb;
}
