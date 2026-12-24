//! 从 `bridge3d` 拆出：`bridge_in_cell`、`bridge_span_at`、`apply_bridge_envelope` 等。

use super::*;

/// 计算以中点归属桥跨格 `(bcx, bcz)` 的 3D 天生石桥；不满足配对约束时返回 `None`。
pub fn bridge_in_cell(ctx: &SurfaceCtx, bcx: i64, bcz: i64) -> Option<Bridge3D> {
    let seed = ctx.gen.seed;
    let h_anc = hash2_versioned(BRIDGE_VERSION, seed, SALT_BRIDGE_ANCHOR, bcx, bcz);
    let h_par = hash2_versioned(BRIDGE_VERSION, seed, SALT_BRIDGE_PARAM, bcx, bcz);
    let (base_tx, base_tz) = (
        bcx * (CELL_BRIDGE / CELL_KARST),
        bcz * (CELL_BRIDGE / CELL_KARST),
    );
    let (start, ledge) = (below(h_anc, 16) as usize, ledge_layer());
    for step in 0..16 {
        let idx = (start + step) % 16;
        let (ax, az) = (base_tx + (idx % 4) as i64, base_tz + (idx / 4) as i64);
        let Some(a) = tower_in_cell(ctx, ax, az) else {
            continue;
        };
        for dz in -2..=2_i64 {
            for dx in -2..=2_i64 {
                let Some(b) = (dx != 0 || dz != 0)
                    .then(|| tower_in_cell(ctx, ax + dx, az + dz))
                    .flatten()
                else {
                    continue;
                };
                if let Some(br) = try_pair(ctx, (bcx, bcz), &a, &b, h_par, &ledge) {
                    return Some(br);
                }
            }
        }
    }
    None
}

/// 查询列 `(x, z)` 处的天生石桥垂直跨度与表面方块，供 [`ColumnEnvelope::bridge_span`] 使用。
pub fn bridge_span_at(ctx: &SurfaceCtx, x: i64, z: i64) -> Option<(i64, i64, BlockId)> {
    let bx =
        (x - REACH_BRIDGE).div_euclid(CELL_BRIDGE)..=(x + REACH_BRIDGE).div_euclid(CELL_BRIDGE);
    let bz =
        (z - REACH_BRIDGE).div_euclid(CELL_BRIDGE)..=(z + REACH_BRIDGE).div_euclid(CELL_BRIDGE);
    let mut span: Option<(i64, i64)> = None;
    for bcz in bz {
        for bcx in bx.clone() {
            let Some(col) =
                bridge_in_cell(ctx, bcx, bcz).and_then(|br| bridge_span_for_column(&br, x, z))
            else {
                continue;
            };
            span = Some(span.map_or(col, |(a, b)| (a.min(col.0), b.max(col.1))));
        }
    }
    span.map(|(lo, hi)| (lo, hi, ctx.gen.palette.decor.moss_stone))
}

/// 将 `(x, z)` 处的天生石桥跨度同步写入 [`ColumnEnvelope::bridge_span`]。
pub fn apply_bridge_envelope(ctx: &SurfaceCtx, x: i64, z: i64, env: &mut ColumnEnvelope) {
    if let Some(span) = bridge_span_at(ctx, x, z) {
        env.bridge_span = Some(span);
    }
}

/// 将覆盖当前区块的 3D 天生石桥写入 `chunk`（顶部苔石，其余石灰岩）。
pub fn apply(ctx: &SurfaceCtx, chunk: &mut dyn ChunkAccess) {
    let (ox, oy, oz) = chunk.origin();
    let (p, seed, warps) = (ctx.gen.palette, ctx.gen.seed, warp_layer());
    let (bx0, bx1) = chunk_cell_range(ox, CELL_BRIDGE, REACH_BRIDGE);
    let (bz0, bz1) = chunk_cell_range(oz, CELL_BRIDGE, REACH_BRIDGE);
    for bcz in bz0..=bz1 {
        for bcx in bx0..=bx1 {
            let Some(br) = bridge_in_cell(ctx, bcx, bcz) else {
                continue;
            };
            let min_y = br.p0.1.min(br.p2.1) - br.r_end - 1;
            let max_y = br.p0.1.max(br.p1.1).max(br.p2.1) + br.r_end + 1;
            if oy > max_y || oy + SIZE <= min_y {
                continue;
            }
            for z in oz..oz + SIZE {
                for x in ox..ox + SIZE {
                    let Some((lo, hi)) = bridge_span_for_column(&br, x, z) else {
                        continue;
                    };
                    for y in oy.max(lo - 1)..=(oy + SIZE - 1).min(hi + 1) {
                        if !bridge_solid_at(&br, x, y, z, warps.sample3(seed, x, y, z)) {
                            continue;
                        }
                        let up = warps.sample3(seed, x, y + 1, z);
                        let block = if !bridge_solid_at(&br, x, y + 1, z, up) {
                            p.decor.moss_stone
                        } else {
                            p.decor.limestone
                        };
                        chunk.set(x, y, z, block);
                    }
                }
            }
        }
    }
}
