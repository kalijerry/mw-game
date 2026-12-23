//! 槽位 `5c`（A8）：双子封闭穹室（向心晶簇晶洞与阶梯层纹盐丘穹顶）。
//!
//! 全部散列显式绑定 `version = 2`（salt `0xEC0..=0xEC4`），纯整数运算。

use crate::access::{ChunkAccess, SIZE};
use crate::cave_geode_spec::{crystal_pts, VER};
use crate::cave_graph::{region_nodes, REGION};
use crate::cave_mask::{CaveKind, CaveMask};
use crate::cave_pipeline::can_carve_at;
use crate::generator::GenCtx;
use crate::hash::{below, hash2_versioned};
use crate::portals::NoPortals;
use crate::v2_dispatch::CaveBlocksV2;

pub use crate::cave_geode_spec::{
    geode_for_node, GeodeChamber, GeodeKind, SALT_A8_CRYSTAL_DIR, SALT_A8_CRYSTAL_LEN,
    SALT_A8_RADIUS, SALT_A8_SALT_BAND, SALT_A8_VARIANT,
};

fn can_write(mask: &CaveMask, (lx, ly, lz): (usize, usize, usize), k: CaveKind) -> bool {
    !mask.is_protected(lx, ly, lz)
        && mask.flags(lx, ly, lz) & CaveMask::FLAG_FLOODED == 0
        && mask.kind(lx, ly, lz).priority() <= k.priority()
}

fn apply_geode(
    ctx: &GenCtx,
    g: &GeodeChamber,
    bl: &CaveBlocksV2,
    mask: &mut CaveMask,
    chunk: &mut dyn ChunkAccess,
) {
    let ((ox, oy, oz), p, (cx, cy, cz)) = (chunk.origin(), ctx.palette, g.center);
    let GeodeKind::Geode {
        inner: (r, ry),
        door,
        ref crystals,
    } = g.kind
    else {
        return;
    };
    let pts = crystal_pts(g.center, (r, ry), crystals);
    let (rind, crys) = (bl.geode_rind_or(p), bl.crystal_cluster_or(p));
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            let surf = ctx.height.surface(ctx.seed, x, z);
            let (dx, dz, lx, lz) = (x - cx, z - cz, (x - ox) as usize, (z - oz) as usize);
            for y in oy.max(2)..=(oy + SIZE - 1).min(surf - 4) {
                let (dy, ly) = (y - cy, (y - oy) as usize);
                if !GeodeChamber::in_ellip(dx, dy, dz, r + 2, ry + 2) {
                    continue;
                }
                let is_door = door.is_some_and(|(ux, uz)| {
                    dx * ux + dz * uz > 0 && (dx * -uz + dz * ux).abs() <= 1 && dy.abs() <= 1
                });
                if GeodeChamber::in_ellip(dx, dy, dz, r, ry) {
                    if !mask.is_protected(lx, ly, lz) {
                        mask.set_kind_if_higher(lx, ly, lz, CaveKind::A8Geode);
                        if mask.kind(lx, ly, lz) == CaveKind::A8Geode {
                            let b = if pts.contains(&(x, y, z)) {
                                crys
                            } else {
                                p.air
                            };
                            chunk.set(x, y, z, b);
                        }
                    }
                } else if is_door {
                    if can_write(mask, (lx, ly, lz), CaveKind::A8Geode) {
                        mask.set_kind_if_higher(lx, ly, lz, CaveKind::A8Geode);
                        chunk.set(x, y, z, p.air);
                    }
                } else {
                    chunk.set(x, y, z, rind);
                    mask.set_kind(lx, ly, lz, CaveKind::Solid);
                    mask.add_flags(lx, ly, lz, CaveMask::FLAG_LINED);
                }
            }
        }
    }
}

fn apply_salt(
    ctx: &GenCtx,
    g: &GeodeChamber,
    bl: &CaveBlocksV2,
    mask: &mut CaveMask,
    chunk: &mut dyn ChunkAccess,
) {
    let ((ox, oy, oz), p, (cx, fy, cz)) = (chunk.origin(), ctx.palette, g.center);
    let GeodeKind::SaltDome {
        radii: (rx, ry, rz),
    } = g.kind
    else {
        return;
    };
    let (halite, lime, pool_r) = (bl.halite_or(p), p.decor.limestone, rx.min(rz) / 3);
    let (pr2, pr1_2) = (pool_r * pool_r, (pool_r + 1) * (pool_r + 1));
    let ell = |dx: i64, qy: i64, dz: i64, a: i64, b: i64, c: i64| {
        dx * dx * b * b * c * c + dz * dz * a * a * c * c + qy * qy * a * a * b * b
            <= a * a * b * b * c * c
    };
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            let (surf, dx, dz) = (ctx.height.surface(ctx.seed, x, z), x - cx, z - cz);
            let d2 = dx * dx + dz * dz;
            let warp = below(hash2_versioned(VER, ctx.seed, SALT_A8_SALT_BAND, x, z), 3) as i64;
            let (lx, lz) = ((x - ox) as usize, (z - oz) as usize);
            for y in oy.max(2)..=(oy + SIZE - 1).min(surf - 4) {
                let ly = (y - oy) as usize;
                if y == fy - 1 && d2 <= pr2 {
                    if can_write(mask, (lx, ly, lz), CaveKind::A8Halite) {
                        chunk.set(x, y, z, p.water);
                        mask.set_kind_if_higher(lx, ly, lz, CaveKind::A8Halite);
                        mask.add_flags(lx, ly, lz, CaveMask::FLAG_FLOODED);
                    }
                } else if (y == fy - 2 && d2 <= pr2) || (y == fy - 1 && d2 > pr2 && d2 <= pr1_2) {
                    if can_write(mask, (lx, ly, lz), CaveKind::A8Halite) {
                        chunk.set(x, y, z, lime);
                        mask.set_kind(lx, ly, lz, CaveKind::Solid);
                        mask.add_flags(lx, ly, lz, CaveMask::FLAG_LINED);
                    }
                } else if y >= fy && can_carve_at(ctx, &NoPortals, x, y, z, surf) {
                    let qy = (y - fy) / 5 * 5;
                    let cur = chunk.get(x, y, z);
                    if ell(dx, qy, dz, rx, ry, rz) && !mask.is_protected(lx, ly, lz) {
                        mask.set_kind_if_higher(lx, ly, lz, CaveKind::A8Halite);
                        let ok = cur.is_some_and(|b| b == p.air || p.is_rock(b));
                        if mask.kind(lx, ly, lz) == CaveKind::A8Halite && ok {
                            chunk.set(x, y, z, p.air);
                        }
                    } else if ell(dx, qy, dz, rx + 2, ry + 2, rz + 2)
                        && cur.is_some_and(|b| p.is_rock(b))
                    {
                        let mat = if (y + warp).rem_euclid(5) <= 2 {
                            halite
                        } else {
                            lime
                        };
                        chunk.set(x, y, z, mat);
                    }
                }
            }
        }
    }
}

/// 在单个区块上应用 3×3 邻域内命中的全部 A8 晶洞与盐丘实例。
pub fn apply_a8(ctx: &GenCtx, bl: &CaveBlocksV2, mask: &mut CaveMask, chunk: &mut dyn ChunkAccess) {
    let (ox, oy, oz) = chunk.origin();
    let (lo, hi) = ((ox, oy, oz), (ox + SIZE - 1, oy + SIZE - 1, oz + SIZE - 1));
    let (cx, cz) = ((ox + 8).div_euclid(REGION), (oz + 8).div_euclid(REGION));
    for rz in cz - 1..=cz + 1 {
        for rx in cx - 1..=cx + 1 {
            for node in region_nodes(ctx.seed, rx, rz) {
                if let Some(g) = geode_for_node(ctx.seed, &node).filter(|g| g.in_aabb(lo, hi)) {
                    match g.kind {
                        GeodeKind::Geode { .. } => apply_geode(ctx, &g, bl, mask, chunk),
                        GeodeKind::SaltDome { .. } => apply_salt(ctx, &g, bl, mask, chunk),
                    }
                }
            }
        }
    }
}
