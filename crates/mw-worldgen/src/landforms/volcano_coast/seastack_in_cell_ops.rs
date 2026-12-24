//! 从 `volcano_coast` 拆出：`seastack_in_cell`、`seastack_solid_at`、`apply` 等。

use super::*;

/// 计算单元 `(scx, scz)` 内的底切悬挑海蚀柱。
pub fn seastack_in_cell(ctx: &SurfaceCtx, scx: i64, scz: i64) -> Option<SeaStack> {
    let s = ctx.gen.seed;
    let hc = hash2_versioned(2, s, SALT_SEASTACK_CELL, scx, scz);
    let hp = hash2_versioned(2, s, SALT_SEASTACK_PARAM, scx, scz);
    let (height, sd) = (rnd(hp, 0, 23, 16), rnd(hp, 16, 21, 8));
    let (undercut, r_top) = (rnd(hp, 32, 2, 1), rnd(hp, 48, 3, 4));
    let sx = scx * CELL_STACK + rnd(hc, 0, 72, 12);
    let sz = scz * CELL_STACK + rnd(hc, 21, 72, 12);
    let rg = r_top + 2;
    let surf = |px, pz| ctx.gen.height.surface(s, px, pz);
    for oz in (-24..=24_i64).step_by(8) {
        for ox in (-24..=24_i64).step_by(8) {
            let (x, z) = (sx + ox, sz + oz);
            let bed_y = surf(x, z);
            if calm_weight(x, z) == 0
                || ctx.exclusions.excludes_surface(x, z, rg + 1)
                || !is_volc(ctx, x, z)
                || bed_y >= SEA_LEVEL - 1
                || bed_y + height > 228
            {
                continue;
            }
            let water = (-1..=1).all(|a| {
                (-1..=1).all(|b| (a == 0 && b == 0) || surf(x + a * rg, z + b * rg) < SEA_LEVEL)
            });
            let dirs = [(1, 0), (-1, 0), (0, 1), (0, -1)];
            let land = (8..=sd.max(20)).step_by(4).any(|d| {
                dirs.iter()
                    .any(|&(a, b)| surf(x + a * d, z + b * d) >= SEA_LEVEL)
            });
            let far = near_vols(ctx, x, z, 0)
                .iter()
                .all(|v| d2((x, z), v.center) > (v.r_out + 4).pow(2));
            if water && land && far {
                let (center, r_base) = ((x, z), r_top - undercut);
                return Some(SeaStack {
                    center,
                    height,
                    undercut,
                    r_top,
                    r_base,
                    bed_y,
                });
            }
        }
    }
    None
}

/// 判断 `(x, y, z)` 是否属于指定海蚀柱实体（含底部波蚀凹槽内收）。
pub fn seastack_solid_at(st: &SeaStack, s: i64, x: i64, y: i64, z: i64) -> bool {
    let (top, n) = (
        (SEA_LEVEL + st.height).min(MAX_VOLCANO_PEAK),
        (SEA_LEVEL - 1..=SEA_LEVEL + 2).contains(&y),
    );
    y >= st.bed_y - 2
        && y <= top
        && (n || y <= top - 4 + hex_column_step(s, x, z))
        && d2((x, z), st.center) <= (if n { st.r_base } else { st.r_top }).pow(2)
}

/// 使用默认回退方块写入火山海岸地貌，等同 `apply_with_blocks(ctx, None, chunk)`。
pub fn apply(ctx: &SurfaceCtx, chunk: &mut dyn ChunkAccess) {
    apply_with_blocks(ctx, None, chunk);
}

/// 使用可选 `6a` 玄武岩柱方块编号将火山海岸地貌写入 `chunk`。
pub fn apply_with_blocks(ctx: &SurfaceCtx, basalt_col: Option<BlockId>, ch: &mut dyn ChunkAccess) {
    let ((ox, oy, oz), p, s) = (ch.origin(), ctx.gen.palette, ctx.gen.seed);
    let bas = basalt_col.unwrap_or(p.lava.basalt);
    let (dp, yh) = (p.decor.deep_stone, oy + SIZE - 1);
    let ps = ctx.portals.portals_in(ctx.gen, ox, oz, ox + 15, oz + 15);
    let vols = near_vols(ctx, ox, oz, SIZE);
    let (x0, x1) = chunk_cell_range(ox, CELL_STACK, 32);
    let (z0, z1) = chunk_cell_range(oz, CELL_STACK, 32);
    let sts: Vec<_> = (z0..=z1)
        .flat_map(|z| (x0..=x1).filter_map(move |x| seastack_in_cell(ctx, x, z)))
        .collect();
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            let r_hit = |a: (i64, i64), r: i64| d2((x, z), a) <= r * r;
            let pv = ps
                .iter()
                .any(|q| r_hit((q.anchor.0, q.anchor.2), i64::from(q.radius)));
            if calm_weight(x, z) == 0 || ctx.exclusions.excludes_surface(x, z, 0) || pv {
                continue;
            }
            let base = ctx.gen.height.surface(s, x, z);
            if let Some((v, (cy, cr))) = vols
                .iter()
                .find_map(|v| volcano_column(v, s, x, z, base).map(|c| (v, c)))
            {
                let fl = [p.water, p.lava.source][usize::from(v.is_lava_pool)];
                let ceil = v.rim_y.max(base);
                let cap = [bas, p.lava.glass][usize::from(cr && v.is_lava_pool && cy <= v.fluid_y)];
                for y in oy.max(base.min(cy) - 4)..=yh.min(ceil + 2) {
                    let bl = match (y < cy - 2, y < cy, y == cy, cr && y <= v.fluid_y) {
                        (true, _, _, _) => dp,
                        (_, true, _, _) => bas,
                        (_, _, true, _) => cap,
                        (_, _, _, true) => fl,
                        _ if y <= ceil => p.air,
                        _ => continue,
                    };
                    ch.set(x, y, z, bl);
                }
                continue;
            }
            if is_volc(ctx, x, z) && (SEA_LEVEL - 8..=SEA_LEVEL + 6).contains(&base) {
                let tp = (base + hex_column_step(s, x, z)).min(MAX_VOLCANO_PEAK);
                for y in oy.max(base - 3)..=yh.min(tp) {
                    ch.set(x, y, z, [dp, bas][usize::from(y >= base)]);
                }
            }
            for st in sts.iter().filter(|st| r_hit(st.center, st.r_top + 1)) {
                let tp = (SEA_LEVEL + st.height).min(MAX_VOLCANO_PEAK);
                let rim = d2((x, z), st.center) >= st.r_base.pow(2);
                for y in oy.max(st.bed_y - 2)..=yh.min(tp) {
                    if seastack_solid_at(st, s, x, y, z) {
                        ch.set(x, y, z, [dp, bas][usize::from(rim || y > tp - 4)]);
                    } else if r_hit(st.center, st.r_top)
                        && (SEA_LEVEL - 1..=SEA_LEVEL + 2).contains(&y)
                    {
                        ch.set(x, y, z, [p.air, p.water][usize::from(y <= SEA_LEVEL)]);
                    }
                }
            }
        }
    }
}
