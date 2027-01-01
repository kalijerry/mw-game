// 细砖区紧接灯光位图。每个字有四个 4³ 小块，各用八位记录里面的 2³ 细砖。


fn walk_grid_reflection_bricks(start: vec3<f32>, dir: vec3<f32>, wide: f32, reach: f32) -> Met {
    let brick_start = grid_volume(arrayLength(&grid_slots)) * (4096 + 256);
    let base = vec3<i32>(floor(g.eye_time.xyz));
    let o = start + fract(g.eye_time.xyz);
    let d = select(dir, vec3(1e-5), abs(dir) < vec3(1e-5));
    let inv = 1. / d;
    let ahead = vec3<f32>(d > vec3(0.));
    let limit = i32(tracing.steps);
    let lamp = NO_LAMP;
    let visibility_only = false;
    var met = Met(MET_NOTHING, vec3<i32>(0), vec3(0.), vec3(0.), vec3(0.), 0u, 0., false);
    var i = 0;
    var t = 0.;
    var each = vec3(1.);
    var v = base + vec3<i32>(floor(o + d * GRID_STEP_EPS));
    while i < limit {
        if all(v == lamp) { return met; }
        let chunk = v >> vec3<u32>(4u);
        let slot = grid_slot(chunk);
        let entry = grid_slots[slot];
        let known = all(entry.chunk == chunk);
        var size = 16;
        if !known || entry.filled == 0 {
            met.unsure = met.unsure || (known && entry.mask.z != 0u);
        } else if entry.filled < 0 {
            size = 2;
            if t > 0. {
                let hit = distant_hit(grid_coarse(v, entry), v, grid_step_side(each, d, t), o + d * t, false, met);
                if hit.end == MET_BLOCK { return hit; }
            }
        } else {
            let coarse = (v & vec3(15)) >> vec3<u32>(2u);
            let bit = u32(coarse.x + coarse.z * 4 + coarse.y * 16);
            let word = grid_cells[brick_start + slot * 16 + i32(bit >> 2u)];
            let bricks = (word >> ((bit & 3u) * 8u)) & 255u;
            // 字节是否为空等价于原 4³ 摘要。非空小块仍按逐格边界和预算推进。
            size = select(1, 4, bricks == 0u);
            let index = u32((v.x >> 1) & 1) | u32(v.z & 2) | u32((v.y & 2) << 1);
            if (bricks & (1u << index)) != 0u {
                let l = v & vec3(15);
                let cell = select(grid_cells[slot * 4096 + l.x + l.z * 16 + l.y * 256], 15u << 16u, entry.mask.z != 0u);
                let side = grid_step_side(each, d, t);
                // REFLECTION_BRICK_HIT
            }
        }
        let low = vec3<f32>((v & vec3(-size)) - base);
        each = (low + ahead * f32(size) - o) * inv;
        t = max(min(each.x, min(each.y, each.z)), t);
        if t > reach { break; }
        i += 1;
        v = base + vec3<i32>(floor(o + d * (t + GRID_STEP_EPS)));
    }
    if t <= reach { met.end = MET_LIMIT; }
    return met;
}
