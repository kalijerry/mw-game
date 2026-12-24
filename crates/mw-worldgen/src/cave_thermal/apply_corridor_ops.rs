//! 从 `cave_thermal` 拆出：`apply_corridor`、`apply_a9`、`new` 等。

use super::*;

pub(super) fn apply_corridor(
    ctx: &GenCtx,
    tc: &ThermalCorridor,
    bl: &CaveBlocksV2,
    mask: &mut CaveMask,
    chunk: &mut dyn ChunkAccess,
) {
    let ((ox, oy, oz), p, (_, fy, _)) = (chunk.origin(), ctx.palette, tc.center);
    let (sinter, trav) = (bl.vent_sinter_or(p), bl.travertine_or(p));
    let (len, hw, height) = tc.dims;
    let (y0, y1) = (oy.max(fy - 5).max(2), (oy + SIZE - 1).min(fy + height + 4));
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            let (s, perp) = tc.project(x, z);
            if s.abs() > len / 2 + 4 || perp.abs() > hw + 4 {
                continue;
            }
            let surf = ctx.height.surface(ctx.seed, x, z);
            let (lx, lz) = ((x - ox) as usize, (z - oz) as usize);
            for y in y0..=y1 {
                if !can_carve_at(ctx, &NoPortals, x, y, z, surf) {
                    continue;
                }
                let ly = (y - oy) as usize;
                let inside = s.abs() <= len / 2 && tc.in_arch(perp, y, 0);
                let under =
                    s.abs() <= len / 2 && tc.in_arch(perp, fy, 0) && (fy - 2..fy).contains(&y);
                let locked = mask.flags(lx, ly, lz)
                    & (CaveMask::FLAG_FLOODED | CaveMask::FLAG_LINED | CaveMask::FLAG_PROTECT)
                    != 0;
                if inside || under {
                    let hit = tc
                        .vents
                        .iter()
                        .find_map(|v| vent_cell(v, (s, perp, y - fy), (p, sinter, trav)));
                    if let Some((b, k, f)) = hit {
                        if locked {
                            continue;
                        }
                        chunk.set(x, y, z, b);
                        if k == CaveKind::Solid {
                            mask.set_kind(lx, ly, lz, k);
                        } else {
                            mask.set_kind_if_higher(lx, ly, lz, k);
                        }
                        mask.add_flags(lx, ly, lz, f);
                    } else if inside && !locked {
                        mask.set_kind_if_higher(lx, ly, lz, CaveKind::A9Geothermal);
                        let ok = chunk
                            .get(x, y, z)
                            .is_some_and(|b| b == p.air || p.is_rock(b));
                        if mask.kind(lx, ly, lz) == CaveKind::A9Geothermal && ok {
                            chunk.set(x, y, z, p.air);
                        }
                    }
                } else if chunk.get(x, y, z).is_some_and(|b| p.is_rock(b)) {
                    let hit =
                        (1..=tc.shell).find(|&k| s.abs() <= len / 2 + k && tc.in_arch(perp, y, k));
                    if let Some(k) = hit {
                        let rock = if k <= (tc.shell + 1) / 2 {
                            p.lava.basalt
                        } else {
                            p.decor.deep_stone
                        };
                        chunk.set(x, y, z, rock);
                    }
                }
            }
        }
    }
}

/// 在单个区块上应用 3×3 邻域内命中的全部 A9 地热烟囱廊道实例。
pub fn apply_a9(ctx: &GenCtx, bl: &CaveBlocksV2, mask: &mut CaveMask, chunk: &mut dyn ChunkAccess) {
    let (ox, oy, oz) = chunk.origin();
    let (lo, hi) = ((ox, oy, oz), (ox + SIZE - 1, oy + SIZE - 1, oz + SIZE - 1));
    let (cx, cz) = ((ox + 8).div_euclid(REGION), (oz + 8).div_euclid(REGION));
    for rz in cz - 1..=cz + 1 {
        for rx in cx - 1..=cx + 1 {
            for node in region_nodes(ctx.seed, rx, rz) {
                if let Some(tc) = thermal_for_node(ctx.seed, &node).filter(|t| t.in_aabb(lo, hi)) {
                    apply_corridor(ctx, &tc, bl, mask, chunk);
                }
            }
        }
    }
}

impl CavePass for DeepChamberPass {
    fn name(&self) -> &'static str {
        "cave-deep-5c"
    }

    fn apply_pass(
        &self,
        ctx: &GenCtx,
        _: ZoneParams,
        bl: &CaveBlocksV2,
        mask: &mut CaveMask,
        chunk: &mut dyn ChunkAccess,
    ) {
        apply_a8(ctx, bl, mask, chunk);
        apply_a9(ctx, bl, mask, chunk);
    }
}

impl DeepChamberPass {
    /// 创建默认的 `5c` 子阶段。
    pub const fn new() -> Self {
        Self
    }
}
