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
    let phase = reflection_phase(s, face, to, v, vec2<i32>(pixel), flat_side, no_seek, rays);
    var hits = NO_HIT_PLAN;
    if HIT_REUSE && flat_side && rays == 2. && tracing.turn > 0. {
        hits = hit_plan(s, face, v, phase);
    }
    var count = rays;
    var sum = Traced(vec3(0.), 0., 0.);
    for (var i = 0.; i < count; i += 1.) {
        let k = select(i, 1. - i, phase == 1. || (HIT_REUSE && hits.previous_layer == 0.));
        var replay = NO_HIT_REPLAY;
        if HIT_REUSE && i == 1. && hits.read_slot != HIT_NO_SLOT && !mover_brushed && sum.found + sum.open > 0. {
            replay = hit_read(hits.read_slot, start, wide);
        }
        var ray = replay.ray;
        var seen = BodySeen(NO_BODY, vec3(0.));
        if !HIT_REUSE || !replay.valid {
            ray = above(reflect(-v, scattered(s.n, alpha * MOVER_SPREAD, pixel, k, rays)), face, flat_side);
            seen = mover_ahead(start, ray, wide, tracing.reach);
            if alpha > 0. && seen.body.t < 0. { ray = above(reflect(-v, scattered(s.n, alpha, pixel, k, rays)), face, flat_side); }
            if phase >= 0. && i == 0. && !mover_brushed && seen.body.t < 0. {
                if clear_other_layer(s.n, alpha, pixel, k, start, face, v, wide) { count = 1.; }
            }
        }
        let record = select(HIT_NO_SLOT, hits.write_slot, i == 0.);
        let one = trace_grid(start, ray, wide, seen, replay, record, k);
        // 未就绪区块或步数耗尽时补另一层，保留该像素原本能够找到的亮度。
        if PATH_REUSE && count == 1. && rays == 2. && one.found + one.open == 0. { count = 2.; }
        if one.found > 0. { sum.light += one.light * min(1., most / max(bright_of(one.light), 1e-4)) / count; }
        sum.found += one.found / count;
        sum.open += one.open / count;
    }
    if PATH_REUSE { path_single = phase >= 0. && count == 1.; }
    return sum;
}
