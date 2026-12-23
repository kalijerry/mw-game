//! 原型 G（深部热液烟囱柱群与底部母脉平台）与 A9 地热室耦合。
//!
//! 全部实现为独立模块，不修改 `cave_thermal.rs`（`#3158` 边界）；
//! 底部母脉平台体量目标 `3,000–12,000` 格，顶部 `2–4` 条烟囱柱汇聚于母脉节点，
//! 严格跳过 `FLAG_PROTECT`、`FLAG_LINED` 与 `vent_sinter` 等保护方块。

use crate::access::{ChunkAccess, SIZE};
use crate::cave_graph::{region_nodes, CaveNode, REGION};
use crate::cave_mask::{CaveKind, CaveMask};
use crate::generator::GenCtx;
use crate::hash::{below, hash3_versioned};
use crate::palette::Palette;
use crate::v2_dispatch::CaveBlocksV2;
use crate::vein_capsule::{union_aabb_scaled, Q10};
use crate::vein_host::can_replace_host;
use crate::vein_stage::eval_vein;
use crate::vein_types::{
    Vec3i, VeinAabb, VeinArchetype, VeinCapsule, VeinDescriptor, VEIN_VERSION,
};

/// 深部热液烟囱盐值（落于 ADR-0014 D2 扩展预留段 `0xEF0..=0xEFF`，避免与 `0xE79` 冲突）。
pub const SALT_VEIN_CHIMNEY: u32 = 0xEF0;

fn seg(a: Vec3i, b: Vec3i, ra: i64, rb: i64) -> VeinCapsule {
    VeinCapsule {
        a,
        b,
        r_a_q10: ra,
        r_b_q10: rb,
        is_stringer: false,
        pinch_amp_q10: Q10 / 2,
        pinch_cycles: 2,
        pinch_phase: 0,
    }
}

/// 由单个 `A9Geothermal` 节点生成底部母脉平台与 `2..=4` 条热液烟囱柱描述符。
pub fn chimney_for_node(seed: i64, node: &CaveNode, p: &Palette) -> Option<VeinDescriptor> {
    if node.kind != CaveKind::A9Geothermal {
        return None;
    }
    let h = hash3_versioned(
        VEIN_VERSION,
        seed,
        SALT_VEIN_CHIMNEY,
        node.x,
        node.y,
        node.z,
    );
    let base_y = (node.y - 6).max(6);
    let half = 16 + below(h, 6) as i64; // 母脉跨度 32..=42 格
    let a = Vec3i::new(node.x - half, base_y, node.z);
    let b = Vec3i::new(node.x + half, base_y, node.z);
    // 水平拓宽、垂向压缩的母脉平台胶囊（目标 3,000–12,000 格）。
    let scale = [Q10 / 2, Q10 * 2, Q10 / 2];
    let mut caps = vec![seg(a, b, 9 * Q10, 9 * Q10)];
    let chimneys = 2 + below(h.rotate_left(16), 3) as usize;
    for i in 0..chimneys {
        let ox = below(h.rotate_left(20 + i as u32 * 5), 15) as i64 - 7;
        let oz = below(h.rotate_left(31 + i as u32 * 5), 15) as i64 - 7;
        let h_up = 16 + below(h.rotate_left(40 + i as u32 * 3), 12) as i64;
        let bot = Vec3i::new(node.x + ox, base_y, node.z + oz);
        let top = Vec3i::new(node.x + ox, base_y + h_up, node.z + oz);
        caps.push(seg(bot, top, 2 * Q10, Q10));
    }
    let ore = match below(h.rotate_left(7), 4) {
        0 => p.ore[6], // sulfur
        1 => p.ore[5], // nickel
        2 => p.extended_ores.get("ore_iridium").unwrap_or(p.ore[5]),
        _ => p.extended_ores.get("ore_silver").unwrap_or(p.ore[7]),
    };
    let root_pos = Vec3i::new(node.x, base_y, node.z);
    let aabb = union_aabb_scaled(&caps, scale, 2);
    Some(VeinDescriptor {
        id: h,
        archetype: VeinArchetype::ThermalChimney,
        anchor: root_pos,
        main_ore: ore,
        root: Some((root_pos, p.root[4])),
        aabb,
        capsules: caps,
        scale_q10: scale,
        fault_shift_y: 0,
        fault_plane_x: 0,
    })
}

/// 枚举与 `bounds` 相交的全部活跃 A9 热液烟囱母脉。
pub fn chimneys_in_aabb(seed: i64, bounds: VeinAabb, palette: &Palette) -> Vec<VeinDescriptor> {
    let (cx, cz) = (
        (bounds.min.x + (bounds.max.x - bounds.min.x) / 2).div_euclid(REGION),
        (bounds.min.z + (bounds.max.z - bounds.min.z) / 2).div_euclid(REGION),
    );
    (-1..=1)
        .flat_map(|dz| (-1..=1).map(move |dx| (cx + dx, cz + dz)))
        .flat_map(|(rx, rz)| region_nodes(seed, rx, rz))
        .filter_map(|n| chimney_for_node(seed, &n, palette))
        .filter(|v| v.aabb.intersects(&bounds))
        .collect()
}

/// 在给定可选 [`CaveMask`] 与 [`CaveBlocksV2`] 约束下写入热液烟囱与底部母脉。
pub fn apply_chimney_coupling_with(
    ctx: &GenCtx,
    mask: Option<&CaveMask>,
    opt: Option<&CaveBlocksV2>,
    chunk: &mut dyn ChunkAccess,
) {
    let (ox, oy, oz) = chunk.origin();
    let bounds = VeinAabb::from_chunk_origin(ox, oy, oz, SIZE);
    let list = chimneys_in_aabb(ctx.seed, bounds, ctx.palette);
    if list.is_empty() {
        return;
    }
    let p = ctx.palette;
    for v in &list {
        let (x0, x1) = (v.aabb.min.x.max(ox), v.aabb.max.x.min(ox + SIZE - 1));
        let (y0, y1) = (v.aabb.min.y.max(oy).max(1), v.aabb.max.y.min(oy + SIZE - 1));
        let (z0, z1) = (v.aabb.min.z.max(oz), v.aabb.max.z.min(oz + SIZE - 1));
        if x0 > x1 || y0 > y1 || z0 > z1 {
            continue;
        }
        for z in z0..=z1 {
            let lz = (z - oz) as usize;
            for y in y0..=y1 {
                let ly = (y - oy) as usize;
                for x in x0..=x1 {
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
                    if let Some(hit) = eval_vein(ctx.seed, v, Vec3i::new(x, y, z)) {
                        if hit.is_root {
                            if let Some((_, rid)) = v.root {
                                chunk.set(x, y, z, rid);
                            }
                        } else {
                            chunk.set(x, y, z, v.main_ore);
                        }
                    }
                }
            }
        }
    }
}

/// 使用默认 `CaveBlocksV2` 缺省槽位执行原型 G 热液烟囱耦合。
pub fn apply_chimney_coupling(ctx: &GenCtx, mask: Option<&CaveMask>, chunk: &mut dyn ChunkAccess) {
    apply_chimney_coupling_with(ctx, mask, None, chunk);
}
