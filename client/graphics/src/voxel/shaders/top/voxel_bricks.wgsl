// 替换倒影查询的占用检查。一个字节内包含 4³ 小块里的八个 2³ 细砖。
            let local = v & vec3<i32>(15);
            let coarse = local >> vec3<u32>(2u);
            let bit = coarse.x + coarse.z * 4 + coarse.y * 16;
            let masks = grid_cells[GRID_BRICK_START + slot * 16 + (bit >> 2u)];
            let mask = (masks >> (u32(bit & 3) * 8u)) & 255u;
            if mask == 0u {
                size = 4;
            } else if !grid_brick_occupied(mask, local) {
                let each = (vec3<f32>(v - base) + ahead - o) * inv;
                t = max(min(each.x, min(each.y, each.z)), t);
                if t > reach { break; }
                let next = base + vec3<i32>(floor(o + d * (t + GRID_STEP_EPS)));
                if i + 1 < limit && all(((v ^ next) & vec3<i32>(-2)) == vec3(0)) && any(next != lamp) {
                    // 第二次采样仍在同一块空细砖，复用外层边界步进，免读网格和重算槽位。
                    v = next;
                    i += 1;
                } else {
                    side = grid_step_side(each, d, t);
                    continue;
                }
            } else {
                let cell = grid_cells[slot * 4096 + local.x + local.z * 16 + local.y * 256];
