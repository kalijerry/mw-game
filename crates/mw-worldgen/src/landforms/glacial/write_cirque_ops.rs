//! 从 `glacial` 拆出：`write_cirque`、`apply`。

use super::*;

pub(super) fn write_cirque(ctx: &SurfaceCtx, c: &GlacialCirque, chunk: &mut dyn ChunkAccess) {
    let ((ox, oy, oz), p, seed) = (chunk.origin(), ctx.gen.palette, ctx.gen.seed);
    let ((_, (cx, cz)), (rad, lr), (fy, _, wh)) = (c.cell_center, c.radii, c.levels);
    for z in oz.max(cz - rad - 3)..=(oz + SIZE - 1).min(cz + rad + 3) {
        for x in ox.max(cx - rad - 3)..=(ox + SIZE - 1).min(cx + rad + 3) {
            let (dx, dz) = (x - cx, z - cz);
            let d = (dx * dx + dz * dz).isqrt();
            if d > rad + 3 {
                continue;
            }
            let dot = (dx * c.open_dir_q8.0 + dz * c.open_dir_q8.1) * 4 / d.max(1);
            let top = if d > lr + 2 && dot >= 587 {
                fy
            } else if d <= lr {
                fy + 1
            } else if d <= lr + 2 {
                fy + 2
            } else {
                let u = ((d - lr - 2) * 1024 / (rad - lr).max(1)).clamp(0, 1024);
                fy + 2 + wh * u * u / (1024 * 1024)
            };
            let hi = (oy + SIZE - 1).min(top.max(ctx.gen.height.surface(seed, x, z) + 2));
            for y in oy.max(fy - 2)..=hi {
                let b = if d <= lr {
                    [p.stone, p.decor.permafrost, p.decor.ice]
                        .get((y - fy + 1).max(0) as usize)
                        .copied()
                        .unwrap_or(p.air)
                } else if y > top {
                    p.air
                } else if y < top || (d <= lr + 2 && y <= fy + 2) {
                    p.stone
                } else {
                    p.decor.permafrost
                };
                chunk.set(x, y, z, b);
            }
        }
    }
}

/// 将覆盖当前区块的 U 形谷、冰斗冰湖与受控悬谷瀑布写入 `chunk`。
pub fn apply(ctx: &SurfaceCtx, chunk: &mut dyn ChunkAccess) {
    let ((ox, oy, oz), p, seed) = (chunk.origin(), ctx.gen.palette, ctx.gen.seed);
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            if let Some(fy) = u_valley_floor(ctx, x, z) {
                chunk.set(x, fy, z, p.stone);
                for y in
                    oy.max(fy + 1)..=(oy + SIZE - 1).min(ctx.gen.height.surface(seed, x, z) + 2)
                {
                    chunk.set(x, y, z, p.air);
                }
            }
        }
    }
    let ((cx0, cx1), (cz0, cz1)) = (
        chunk_cell_range(ox, CELL_CIRQUE, REACH_CIRQUE),
        chunk_cell_range(oz, CELL_CIRQUE, REACH_CIRQUE),
    );
    for cz in cz0..=cz1 {
        for cx in cx0..=cx1 {
            if let Some(c) = cirque_in_cell(ctx, cx, cz) {
                write_cirque(ctx, &c, chunk);
            }
        }
    }
    let ((hx0, hx1), (hz0, hz1)) = (
        chunk_cell_range(ox, CELL_HANG, REACH_HANG),
        chunk_cell_range(oz, CELL_HANG, REACH_HANG),
    );
    for hz in hz0..=hz1 {
        for hx in hx0..=hx1 {
            let Some(hf) = hanging_in_cell(ctx, hx, hz) else {
                continue;
            };
            let ((_, dir), (lx, ly, lz), (_, py), (pr, pd)) =
                (hf.cell_dir, hf.lip, hf.heights, hf.pool_rd);
            for z in oz.max(lz - pr - 4)..=(oz + SIZE - 1).min(lz + pr + 4) {
                for x in ox.max(lx - pr - 4)..=(ox + SIZE - 1).min(lx + pr + 4) {
                    let (a, c) = (
                        (x - lx) * dir.0 + (z - lz) * dir.1,
                        (x - lx) * (-dir.1) + (z - lz) * dir.0,
                    );
                    if (-8..=pr + 3).contains(&a) && c.abs() <= pr + 2 {
                        for y in oy.max(py - pd)..=(oy + SIZE - 1).min(ly + 4) {
                            if let Some(b) = fall_block(&hf, p, a, c, y) {
                                chunk.set(x, y, z, b);
                            }
                        }
                    }
                }
            }
        }
    }
}
