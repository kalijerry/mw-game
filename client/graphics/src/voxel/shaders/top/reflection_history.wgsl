// 静止时将散射方向分层轮换，由已有时域超分累积各层的贡献。每四帧仍有一帧完整取样。
fn reflection_phase(s: Skin, face: vec3<f32>, to: vec3<f32>, v: vec3<f32>, p: vec2<i32>, solid: bool, rays: f32) -> f32 {
    if tracing.stable_reflection == 0. || tracing.turn == 0. || rays != 2. { return -1.; }
    let turn = u32(tracing.turn) - 1u;
    if turn % 4u == 0u || !solid || s.metal < 0.9 || s.thin > 0. || dot(face, v) < 0.5 { return -1.; }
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

// 按粗糙度散开几条射线取平均。light 已乘上照到东西的比例。`room` 是四周大致多亮。
// 磨砂的面一个像素只有几条射线，偶尔有一条碰上灯，那个像素就亮成一颗黄点。灯在磨砂面上的光斑
// 已经由逐盏灯的高光算过，这里碰上特别亮的东西只取到四周的几倍。
fn trace_lobe(s: Skin, face: vec3<f32>, to: vec3<f32>, v: vec3<f32>, flat_side: bool, room: f32, no_seek: bool) -> Traced {
    // 画面里找到的倒影不散开，光滑的面这边也不散，不然同一盏灯一半清楚一半是光斑。
    // 散开的程度要平缓地变：拉丝金属相邻两行粗糙度差一点，陡了就一行清楚一行全糊。
    let alpha = s.rough * s.rough * BRUSHED * smoothstep(0.1, 0.25, s.rough);
    let pixel = pixel_of(to);
    let start = to + face * (0.01 + length(to) * 0.001);
    let wide = select(alpha, alpha * 0.25, tracing.turn > 0.) + 0.002;
    let rays = select(1., tracing.rays, alpha > 0.004);
    let most = mix(64., 0.5 + 3.5 * room, smoothstep(0.02, 0.06, alpha));
    let lobe = PathLobe(start, alpha, wide, most);
    if flat_side && no_seek && rays == 2. {
        let reused = path_lobe(s, face, to, v, pixel, lobe);
        if reused.found >= 0. { return reused; }
    }
    let phase = reflection_phase(s, face, to, v, vec2<i32>(pixel), flat_side && no_seek, rays);
    var count = rays;
    var sum = Traced(vec3(0.), 0., 0.);
    for (var i = 0.; i < count; i += 1.) {
        let k = select(i, 1. - i, phase == 1.);
        var ray = above(reflect(-v, scattered(s.n, alpha * MOVER_SPREAD, pixel, k, rays)), face, flat_side);
        let seen = mover_ahead(start, ray, wide, tracing.reach);
        if alpha > 0. && seen.body.t < 0. { ray = above(reflect(-v, scattered(s.n, alpha, pixel, k, rays)), face, flat_side); }
        if phase >= 0. && i == 0. && !mover_brushed && seen.body.t < 0. {
            if clear_other_layer(s.n, alpha, pixel, k, start, face, v, wide) { count = 1.; }
        }
        let one = trace_grid(start, ray, wide, seen);
        if one.found > 0. { sum.light += one.light * min(1., most / max(bright_of(one.light), 1e-4)) / count; }
        sum.found += one.found / count;
        sum.open += one.open / count;
    }
    return sum;
}
