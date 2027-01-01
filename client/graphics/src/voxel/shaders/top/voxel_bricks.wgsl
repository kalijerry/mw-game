// 每个字装沿 X 相邻的两块 2³ 细砖。格内两位表示空气、整格实心或需查形状。


fn walk_grid_sparse_visibility(start: vec3<f32>, dir: vec3<f32>, reach: f32, lamp: vec3<i32>) -> Met {
    let brick_start = grid_volume(arrayLength(&grid_slots)) * 4096;
    let base = vec3<i32>(floor(g.eye_time.xyz));
    let o = start + fract(g.eye_time.xyz);
    let d = select(dir, vec3(1e-5), abs(dir) < vec3(1e-5));
    let inv = 1. / d;
    let ahead = vec3<f32>(d > vec3(0.));
    var met = Met(MET_NOTHING, vec3<i32>(0), vec3(0.), vec3(0.), vec3(0.), 0u, 0., false);
    var t = 0.;
    var each = vec3(0.);
    for (var i = 0; i < i32(tracing.steps); i++) {
        let v = base + vec3<i32>(floor(o + d * (t + GRID_STEP_EPS)));
        if all(v == lamp) { return met; }
        let chunk = v >> vec3<u32>(4u);
        let slot = grid_slot(chunk);
        let entry = grid_slots[slot];
        let known = all(entry.chunk == chunk);
        var size = 16;
        if known && entry.filled < 0 {
            size = 2;
            if t > 0. && !same_subbrick(v, lamp) {
                let id = grid_coarse(v, entry) & 0xffffu;
                if id != 0u && (grid_materials[id].x & 0xf000000u) == 0u {
                    met.end = MET_BLOCK;
                    return met;
                }
            }
        } else if known && entry.filled != 0 {
            let local = v & vec3(15);
            let coarse = local >> vec3<u32>(2u);
            let coarse_bit = u32(coarse.x + coarse.z * 4 + coarse.y * 16);
            size = 4;
            if (entry.mask[coarse_bit >> 5u] & (1u << (coarse_bit & 31u))) != 0u {
                let word = local.x / 4 + local.z / 2 * 4 + local.y / 2 * 32;
                let pair = grid_cells[brick_start + slot * 256 + word];
                let brick = (pair >> (u32(local.x & 2) * 8u)) & 65535u;
                // 抖动过的终点可能在灯格外。经过灯格之前仍须逐格检查。
                size = select(2, 1, all(((v ^ lamp) & vec3(-2)) == vec3(0)));
                if brick != 0u {
                    size = 1;
                    let p = local & vec3(1);
                    let kind = (brick >> (u32(p.x + p.z * 2 + p.y * 4) * 2u)) & 3u;
                    if kind == 1u && t > 0. {
                        met.end = MET_BLOCK;
                        return met;
                    }
                    if kind == 2u {
                        let cell = grid_cells[slot * 4096 + local.x + local.z * 16 + local.y * 256];
                        if sparse_visibility_detail(cell, v - base, o, d, inv, each, t) {
                            met.end = MET_BLOCK;
                            return met;
                        }
                    }
                }
            }
        } else {
            met.unsure = met.unsure || (known && entry.mask.z != 0u);
        }
        let low = vec3<f32>((v & vec3(-size)) - base);
        each = (low + ahead * f32(size) - o) * inv;
        t = max(min(each.x, min(each.y, each.z)), t);
        if t > reach { return met; }
    }
    met.end = MET_LIMIT;
    return met;
}

// 细砖只略过整格已知为空的区域。盒子及开孔贴图仍用原遮挡判定。
fn sparse_visibility_detail(cell: u32, local: vec3<i32>, o: vec3<f32>, d: vec3<f32>, inv: vec3<f32>, each: vec3<f32>, t: f32) -> bool {
    if (cell & GRID_SHAPED) == GRID_SHAPED {
        let part = shape_hit(cell, o - vec3<f32>(local), inv);
        if part.t < 0. { return false; }
        let face = face_from(part.side);
        let tile = (part.tiles[face / 2u] >> (16u * (face & 1u))) & 0xfffu;
        return grid_tile(fract(grid_uv(o + d * part.t, face)), tile, 0.).a >= 0.5;
    }
    if t <= 0. { return false; }
    let face = face_from(grid_step_side(each, d, t));
    let material = grid_materials[cell & 0xffffu];
    let tile = (material[1u + face / 2u] >> (16u * (face & 1u))) & 0xffffu;
    return grid_tile(fract(grid_uv(o + d * t, face)), tile, 0.).a >= 0.5;
}
