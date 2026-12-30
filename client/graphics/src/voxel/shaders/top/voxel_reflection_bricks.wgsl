// 细砖区紧接灯光位图。每个字有四个 4³ 小块，各用八位记录里面的 2³ 细砖。
const GRID_REFLECTION_BRICK_START = GRID_SPAN.x * GRID_SPAN.y * GRID_SPAN.z * (4096 + 256);

fn walk_grid_reflection_bricks(start: vec3<f32>, dir: vec3<f32>, wide: f32, reach: f32) -> Met {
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
        } else {
            let coarse = (v & vec3(15)) >> vec3<u32>(2u);
            let bit = u32(coarse.x + coarse.z * 4 + coarse.y * 16);
            size = 4;
            if (entry.mask[bit >> 5u] & (1u << (bit & 31u))) != 0u {
                let word = grid_cells[GRID_REFLECTION_BRICK_START + slot * 16 + i32(bit >> 2u)];
                let bricks = word >> ((bit & 3u) * 8u);
                let coarse_world = v & vec3(-4);
                loop {
                    let fine = (v >> vec3<u32>(1u)) & vec3(1);
                    let index = u32(fine.x + fine.z * 2 + fine.y * 4);
                    if (bricks & (1u << index)) != 0u {
                        let l = v & vec3(15);
                        let cell = select(grid_cells[slot * 4096 + l.x + l.z * 16 + l.y * 256], 15u << 16u, entry.mask.z != 0u);
                        let side = grid_step_side(each, d, t);
                        // REFLECTION_BRICK_HIT
                    }
                    // 沿用逐格边界，包括近棱时的 epsilon 取样、停滞和步数耗尽。
                    each = (vec3<f32>(v - base) + ahead - o) * inv;
                    t = max(min(each.x, min(each.y, each.z)), t);
                    i += 1;
                    if t > reach || i >= limit { break; }
                    v = base + vec3<i32>(floor(o + d * (t + GRID_STEP_EPS)));
                    if any((v & vec3(-4)) != coarse_world) { break; }
                    if all(v == lamp) { return met; }
                }
                if t > reach { break; }
                continue;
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
