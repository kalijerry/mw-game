// 快速接触遮蔽只看六个方向。按表面法线和实际距离加权，避免在远处轮廓背后画黑边。
fn gi_screen(to: vec3<f32>, n: vec3<f32>, ahead: f32, at: vec2<f32>) -> f32 {
    if lens.planes.z != 0. { return 1.; }
    let size = vec2<f32>(textureDimensions(depth_map));
    let unit = size.y / length(lens.down.xyz) / ahead;
    let radius = min(unit * CONTACT_REACH, size.y * CONTACT_WIDE);
    if radius < 2. { return 1.; }
    let start = to + n * (0.004 + 0.0015 * ahead);
    // 单帧用小角度抖动打散等距纹理，跨帧才旋转整组方向。
    let jitter = fract(52.982919 * fract(dot(at, vec2(0.06711056, 0.00583715))));
    let turn = fract(tracing.turn * 0.618034) + 0.03 * (jitter - 0.5);
    let angle = turn * 6.2831853;
    var delta = vec2(cos(angle), sin(angle));
    var shade = 0.;
    for (var i = 0; i < 6; i++) {
        let q = vec2<i32>(at + delta * max(1., radius * (0.12 + 0.14 * f32(i))));
        delta = mat2x2<f32>(vec2(-0.737369, 0.675490), vec2(-0.675490, -0.737369)) * delta;
        if any(q < vec2(0)) || any(q >= vec2<i32>(size)) { continue; }
        let d = from_eye((vec2<f32>(q) + 0.5) / size, textureLoad(depth_map, q, 0)) - start;
        let d2 = max(1e-6, dot(d, d));
        let facing = max(0., dot(d, n) * inverseSqrt(d2) - 0.035);
        shade += facing * max(0., 1. - d2 / (CONTACT_REACH * CONTACT_REACH));
    }
    return max(CONTACT_LEAST, 1. - shade * (2. / 6.));
}

fn gi_contact(to: vec3<f32>, v: vec3<f32>, face: vec3<f32>, ahead: f32, at: vec2<f32>) -> f32 {
    if g.origin.y < 0 { return 1.; }
    if g.origin.y == 1 { return gi_screen(to, face, ahead, at); }
    // 随档和地平线模式共用已有的余弦积分，采样步数由画质档位决定。
    return contact(to, v, face, ahead, at);
}
