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

// 逐切面累积被遮挡的余弦积分。只有地平线确实抬升才反解角度，平坦无遮挡时严格返回一。
fn gi_horizon(to: vec3<f32>, v: vec3<f32>, n: vec3<f32>, ahead: f32, at: vec2<f32>) -> f32 {
    if lens.planes.z != 0. { return 1.; }
    let size = vec2<f32>(textureDimensions(depth_map));
    let unit = size.y / length(lens.down.xyz) / ahead;
    let radius = min(unit * CONTACT_REACH, size.y * CONTACT_WIDE);
    if radius < 2. { return 1.; }
    let start = to + n * (0.004 + 0.0015 * ahead);
    let far = radius / unit;
    let across = normalize(lens.right.xyz);
    let below = normalize(lens.down.xyz);
    let jitter = fract(52.982919 * fract(dot(at, vec2(0.06711056, 0.00583715))));
    let turn = fract(tracing.turn * 0.618034) + 0.125 + (jitter - 0.5) * 0.12;
    var lost = 0.;
    var free = 0.;
    for (var i = 0; i < CONTACT_SLICES; i++) {
        let phi = 3.14159265 * (f32(i) + turn) / f32(CONTACT_SLICES);
        let way = vec2(cos(phi), sin(phi));
        let along = across * way.x + below * way.y;
        let side = normalize(along - v * dot(along, v));
        let nv = max(1e-5, dot(n, v));
        let ns = dot(n, side);
        let lean = atan2(ns, nv);
        // 投影长度已包含在 nv 和 ns 中。分母使用同切面无遮挡时的积分。
        free += nv + lean * ns;
        for (var j = 0; j < 2; j++) {
            let direction = f32(j) * 2. - 1.;
            let edge = lean + direction * 1.5707963;
            let initial = cos(edge);
            var best = initial;
            for (var k = 0; k < CONTACT_STEPS; k++) {
                let t = (f32(k) + 0.5 + (jitter - 0.5) * 0.4) / f32(CONTACT_STEPS);
                let q = vec2<i32>(at + way * direction * max(radius * t * t, f32(k) + 1.));
                if any(q < vec2(0)) || any(q >= vec2<i32>(size)) { break; }
                let d = from_eye((vec2<f32>(q) + 0.5) / size, textureLoad(depth_map, q, 0)) - start;
                if dot(d, n) <= 0. || dot(d, d) >= far * far { continue; }
                let len = max(1e-5, length(d));
                let w = 1. - smoothstep(far * 0.4, far, len);
                best = max(best, mix(initial, dot(d, v) / len, w));
            }
            if best > initial {
                let angle = direction * acos(clamp(best, -1., 1.));
                let blocked = nv * (1. + cos(2. * angle)) + ns * (sin(2. * angle) + 2. * (edge - angle));
                lost += max(0., 0.25 * blocked);
            }
        }
    }
    return clamp(1. - lost / max(free, 1e-4), CONTACT_LEAST, 1.);
}

fn gi_contact(to: vec3<f32>, v: vec3<f32>, face: vec3<f32>, ahead: f32, at: vec2<f32>) -> f32 {
    if g.origin.y < 0 { return 1.; }
    if g.origin.y == 1 { return gi_screen(to, face, ahead, at); }
    if g.origin.y == 2 { return gi_horizon(to, v, face, ahead, at); }
    return contact(to, v, face, ahead, at);
}
