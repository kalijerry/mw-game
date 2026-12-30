// 静止时将散射方向分层轮换，由已有时域超分累积各层的贡献。每四帧仍有一帧完整取样。
fn reflection_phase(s: Skin, face: vec3<f32>, to: vec3<f32>, v: vec3<f32>, p: vec2<i32>, solid: bool, no_seek: bool, rays: f32) -> f32 {
    if PATH_REUSE { return path_phase(s, face, to, v, solid, rays); }
    if tracing.stable_reflection == 0. || tracing.turn == 0. || rays != 2. { return -1.; }
    let turn = u32(tracing.turn) - 1u;
    if turn % 4u == 0u || !solid || !no_seek || s.metal < 0.9 || s.thin > 0. || dot(face, v) < 0.5 { return -1.; }
    let size = vec2<i32>(textureDimensions(depth_map));
    if any(p <= vec2(0)) || any(p >= size - 1) { return -1.; }
    let albedo = textureLoad(albedo_map, p, 0);
    if albedo.a * 255. + 0.5 >= f32(BRUSH_TURNED) { return -1.; }
    let material = textureLoad(material_map, p, 0);
    if material.w > 0. { return -1.; }

    // 拒绝轮廓和材质接缝：子像素抖动也可能在这两种地方揭开背景。
    let offsets = array<vec2<i32>, 4>(vec2(-1, 0), vec2(1, 0), vec2(0, -1), vec2(0, 1));
    let epsilon = max(0.006, length(to) * 0.0005);
    for (var k = 0u; k < 4u; k++) {
        let q = p + offsets[k];
        let d = textureLoad(depth_map, q, 0);
        if d >= 1. { return -1.; }
        let there = from_eye((vec2<f32>(q) + 0.5) / vec2<f32>(size), d);
        if abs(dot(face, there - to)) > epsilon { return -1.; }
        let adjacent = textureLoad(material_map, q, 0);
        if adjacent.x != material.x || adjacent.w != material.w || textureLoad(albedo_map, q, 0).a != albedo.a { return -1.; }
    }
    // 每八帧交换内外层，避免同一轮八相抖动总落在同一层。
    return f32((turn + turn / 4u + turn / 8u) % 2u);
}

// 第一人称自身也会入镜。省掉网格步进前仍检查另一层的动态模型，擦过时两层都追踪。
fn clear_other_layer(n: vec3<f32>, alpha: f32, pixel: vec2<f32>, k: f32, start: vec3<f32>, face: vec3<f32>, v: vec3<f32>, wide: f32) -> bool {
    if !any_movers() { return true; }
    let other = scattered(n, alpha * MOVER_SPREAD, pixel, 1. - k, 2.);
    let omitted = mover_ahead(start, above(reflect(-v, other), face, true), wide, tracing.reach);
    return !mover_brushed && omitted.body.t < 0.;
}
