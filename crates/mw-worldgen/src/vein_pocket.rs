//! 原型 F（特色稀有矿囊）洞穴耦合：A1/A2 岩溶矿囊、A8 晶洞/盐丘分带、A7 暗河砂矿与夕卡岩。
//!
//! 全部实现为新建独立模块，不修改 `#3158` 洞穴基础文件；严格跳过 `FLAG_PROTECT`、`FLAG_LINED`
//! 与晶洞外壳/喷口烧结岩等保护方块。使用盐槽 `0xE7F`（绑定 `version = 2`）。

use crate::access::{ChunkAccess, SIZE};
use crate::cave_graph::{region_nodes, CaveNode, REGION};
use crate::cave_mask::{CaveKind, CaveMask};
use crate::generator::GenCtx;
use crate::hash::{below, hash3_versioned};
use crate::palette::{BlockId, Palette};
use crate::v2_dispatch::CaveBlocksV2;
use crate::vein_capsule::{union_aabb_scaled, Q10};
use crate::vein_host::{can_replace_host, is_skarn_contact};
use crate::vein_stage::eval_vein;
use crate::vein_types::{
    Vec3i, VeinAabb, VeinArchetype, VeinCapsule, VeinDescriptor, VEIN_VERSION,
};

/// 洞穴特色矿囊参数盐值（落于 `0xE70..=0xE7F`）。
pub const SALT_VEIN_POCKET: u32 = 0xE7F;

fn pocket_capsule(a: Vec3i, b: Vec3i, r_q10: i64) -> VeinCapsule {
    VeinCapsule {
        a,
        b,
        r_a_q10: r_q10,
        r_b_q10: r_q10 * 3 / 4,
        is_stringer: false,
        pinch_amp_q10: Q10 / 4,
        pinch_cycles: 2,
        pinch_phase: 0,
    }
}

/// 由单个洞穴节点构造关联特色矿囊（仅响应 A1/A2/A7/A8）。
pub fn pocket_for_node(seed: i64, node: &CaveNode, p: &Palette) -> Option<VeinDescriptor> {
    let h = hash3_versioned(VEIN_VERSION, seed, SALT_VEIN_POCKET, node.x, node.y, node.z);
    let ox = (below(h, 9) as i64 - 4) + if node.radius >= 8 { 6 } else { 4 };
    let oz = below(h.rotate_left(13), 9) as i64 - 4;
    let anchor = Vec3i::new(node.x + ox, node.y.max(8), node.z + oz);
    let (ore, root, cap, scale) = match node.kind {
        // A1/A2 岩溶灰岩矿囊（80–600 块，铅-锌-银/铝土）。
        CaveKind::A1Sinkhole | CaveKind::A2Travertine => {
            let ore = match below(h.rotate_left(21), 3) {
                0 => p.ore[4],
                1 => p.extended_ores.get("ore_lead").unwrap_or(p.ore[4]),
                _ => p.extended_ores.get("ore_bauxite").unwrap_or(p.ore[0]),
            };
            let r = (3 + below(h.rotate_left(29), 3) as i64) * Q10;
            let b = Vec3i::new(anchor.x + 4, anchor.y - 2, anchor.z - 2);
            (
                ore,
                Some((anchor, p.root[1])),
                pocket_capsule(anchor, b, r),
                [Q10; 3],
            )
        }
        // A8 晶洞/盐丘外侧分带矿囊（石英/稀有矿，严守外壳保护）。
        CaveKind::A8Geode | CaveKind::A8Halite => {
            let ore = if node.kind == CaveKind::A8Geode {
                p.ore[7] // quartz
            } else {
                p.extended_ores.get("ore_silver").unwrap_or(p.ore[7])
            };
            let r = (2 + below(h.rotate_left(29), 3) as i64) * Q10;
            let b = Vec3i::new(anchor.x, anchor.y + 4, anchor.z + 2);
            (ore, None, pocket_capsule(anchor, b, r), [Q10; 3])
        }
        // A7 暗河内弯砾滩冲积砂矿（扁平、无矿根）。
        CaveKind::A7Aquifer => {
            let ore = match below(h.rotate_left(21), 2) {
                0 => p.extended_ores.get("ore_gold").unwrap_or(p.ore[1]),
                _ => p.ore[3], // tin
            };
            let r = (3 + below(h.rotate_left(29), 3) as i64) * Q10;
            let b = Vec3i::new(anchor.x + 8, anchor.y, anchor.z + 2);
            (ore, None, pocket_capsule(anchor, b, r), [Q10, Q10 * 3, Q10])
        }
        _ => return None,
    };
    let caps = vec![cap];
    let aabb = union_aabb_scaled(&caps, scale, 2);
    Some(VeinDescriptor {
        id: h,
        archetype: VeinArchetype::SpecialtyPocket,
        anchor,
        main_ore: ore,
        root,
        aabb,
        capsules: caps,
        scale_q10: scale,
        fault_shift_y: 0,
        fault_plane_x: 0,
    })
}

/// 枚举包围盒内全部活跃 A1/A2/A7/A8 耦合矿囊。
pub fn pockets_in_aabb(seed: i64, bounds: VeinAabb, palette: &Palette) -> Vec<VeinDescriptor> {
    let (cx, cz) = (
        (bounds.min.x + (bounds.max.x - bounds.min.x) / 2).div_euclid(REGION),
        (bounds.min.z + (bounds.max.z - bounds.min.z) / 2).div_euclid(REGION),
    );
    (-1..=1)
        .flat_map(|dz| (-1..=1).map(move |dx| (cx + dx, cz + dz)))
        .flat_map(|(rx, rz)| region_nodes(seed, rx, rz))
        .filter_map(|n| pocket_for_node(seed, &n, palette))
        .filter(|v| v.aabb.intersects(&bounds))
        .collect()
}

fn skarn_ore(p: &Palette, seed: i64, x: i64, y: i64, z: i64) -> BlockId {
    match below(
        hash3_versioned(VEIN_VERSION, seed, SALT_VEIN_POCKET, x, y, z),
        4,
    ) {
        0 => p.ore[0], // iron
        1 => p.ore[1], // copper
        2 => p.extended_ores.get("ore_tungsten").unwrap_or(p.ore[0]),
        _ => p.ore[3], // tin
    }
}

/// 在给定可选 [`CaveMask`] 与 [`CaveBlocksV2`] 约束下写入矿囊与接触交代夕卡岩。
pub fn apply_pocket_coupling_with(
    ctx: &GenCtx,
    mask: Option<&CaveMask>,
    opt: Option<&CaveBlocksV2>,
    chunk: &mut dyn ChunkAccess,
) {
    let (ox, oy, oz) = chunk.origin();
    let bounds = VeinAabb::from_chunk_origin(ox, oy, oz, SIZE);
    let pockets = pockets_in_aabb(ctx.seed, bounds, ctx.palette);
    let p = ctx.palette;
    for z in oz..oz + SIZE {
        let lz = (z - oz) as usize;
        for y in oy.max(1)..oy + SIZE {
            let ly = (y - oy) as usize;
            for x in ox..ox + SIZE {
                let lx = (x - ox) as usize;
                if mask.is_some_and(|m| m.is_protected(lx, ly, lz)) {
                    continue;
                }
                let Some(cur) = chunk.get(x, y, z) else {
                    continue;
                };
                if !can_replace_host(p, opt, cur) {
                    continue;
                }
                // 夕卡岩接触带优先于常规矿囊。
                if is_skarn_contact(chunk, p, opt, x, y, z) {
                    chunk.set(x, y, z, skarn_ore(p, ctx.seed, x, y, z));
                    continue;
                }
                let pt = Vec3i::new(x, y, z);
                for v in &pockets {
                    if let Some(hit) = eval_vein(ctx.seed, v, pt) {
                        if hit.is_root {
                            if let Some((_, rid)) = v.root {
                                chunk.set(x, y, z, rid);
                            }
                        } else {
                            chunk.set(x, y, z, v.main_ore);
                        }
                        break;
                    }
                }
            }
        }
    }
}

/// 使用默认 `CaveBlocksV2` 缺省槽位执行原型 F 耦合。
pub fn apply_pocket_coupling(ctx: &GenCtx, mask: Option<&CaveMask>, chunk: &mut dyn ChunkAccess) {
    apply_pocket_coupling_with(ctx, mask, None, chunk);
}
