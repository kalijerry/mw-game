//! 显式 `version = 2` 三维矿脉生成阶段 [`VeinStageV2`] 与跨阶段只读查询接口。
//!
//! 执行严格遵循区块包围盒裁剪：无候选矿脉相交的区块直接跳过；
//! 仅置换宿主岩（`Palette::is_ore_host`），绝不覆盖空气、水、熔岩与基岩（`y <= 0`）。

use crate::access::{ChunkAccess, SIZE};
use crate::cave_mask::CaveMask;
use crate::climate::ClimateSource;
use crate::generator::{GenCtx, Stage};
use crate::palette::Palette;
use crate::province::{LayeredProvinces, ProvinceSource};
use crate::terrain::HeightSource;
use crate::vein_capsule::{capsule_ratio_q10, eval_capsule, inclusion_noise_q10};
use crate::vein_grade::grade_at;
use crate::vein_layout::veins_intersecting;
use crate::vein_paragenesis::{pick_vein_block, template_for_block};
use crate::vein_types::{Vec3i, VeinAabb, VeinArchetype, VeinCellQuery, VeinDescriptor, VeinHit};

/// 在给定体素坐标求值单条矿脉；未命中或超出 AABB 返回 `None`。
pub fn eval_vein(seed: i64, desc: &VeinDescriptor, p: Vec3i) -> Option<VeinHit> {
    if !desc.aabb.contains(p) {
        return None;
    }
    if desc.root.is_some_and(|(rp, _)| rp == p) {
        return Some(VeinHit {
            vein_id: desc.id,
            archetype: desc.archetype,
            ratio_q10: 0,
            is_stringer: false,
            main_ore: desc.main_ore,
            is_root: true,
        });
    }
    let sample = if desc.archetype == VeinArchetype::Stratiform
        && desc.fault_shift_y != 0
        && p.x >= desc.fault_plane_x
    {
        Vec3i::new(p.x, p.y.saturating_sub(desc.fault_shift_y), p.z)
    } else {
        p
    };
    let mut best: Option<(i64, bool)> = None;
    for s in &desc.capsules {
        if let Some(r) = capsule_ratio_q10(eval_capsule(sample, s, desc.scale_q10)) {
            if best.is_none_or(|(br, _)| r < br) {
                best = Some((r, s.is_stringer));
            }
        }
    }
    let (ratio_q10, is_stringer) = best?;
    if !is_stringer && ratio_q10 > 860 && inclusion_noise_q10(seed, p) < 220 {
        return None;
    }
    Some(VeinHit {
        vein_id: desc.id,
        archetype: desc.archetype,
        ratio_q10,
        is_stringer,
        main_ore: desc.main_ore,
        is_root: false,
    })
}

/// 供 S04/S05/S06 复用的区块候选矿脉查询（使用默认 `v2` 地貌省来源）。
pub fn query_chunk_veins(ctx: &GenCtx, ox: i64, oy: i64, oz: i64) -> VeinCellQuery {
    let prov = LayeredProvinces::default();
    query_chunk_veins_with(ctx, &prov, ox, oy, oz)
}

/// 指定地貌省来源的区块候选矿脉查询。
pub fn query_chunk_veins_with(
    ctx: &GenCtx,
    provinces: &dyn ProvinceSource,
    ox: i64,
    oy: i64,
    oz: i64,
) -> VeinCellQuery {
    let bounds = VeinAabb::from_chunk_origin(ox, oy, oz, SIZE);
    let veins = veins_intersecting(
        ctx.seed,
        bounds,
        ctx.height,
        ctx.climate,
        provinces,
        ctx.palette,
    );
    VeinCellQuery { bounds, veins }
}

/// 单点矿脉场只读查询（多个矿脉重叠时取距离轴最近者，保证与加载顺序无关）。
pub fn query_point(
    seed: i64,
    p: Vec3i,
    height: &dyn HeightSource,
    climate: &dyn ClimateSource,
    provinces: &dyn ProvinceSource,
    palette: &Palette,
) -> Option<VeinHit> {
    let box_aabb = VeinAabb::new(p, p);
    let veins = veins_intersecting(seed, box_aabb, height, climate, provinces, palette);
    eval_best(seed, &veins, p)
}

/// 在预筛选候选切片上求取最佳命中（先按 `ratio_q10` 升序，再按 `vein_id` 决平）。
pub fn eval_best(seed: i64, veins: &[VeinDescriptor], p: Vec3i) -> Option<VeinHit> {
    let mut best: Option<VeinHit> = None;
    for v in veins {
        let Some(hit) = eval_vein(seed, v, p) else {
            continue;
        };
        let take = match best {
            None => true,
            Some(prev) => {
                (hit.is_root && !prev.is_root)
                    || (hit.is_root == prev.is_root
                        && (hit.ratio_q10, hit.vein_id) < (prev.ratio_q10, prev.vein_id))
            }
        };
        if take {
            best = Some(hit);
        }
    }
    best
}

/// `version = 2` 三维矿脉生成阶段实现。
#[derive(Clone, Debug, Default)]
pub struct VeinStageV2 {
    provinces: LayeredProvinces,
}

impl VeinStageV2 {
    /// 以默认 `v2` 地貌省构造矿脉阶段。
    pub fn new() -> Self {
        Self::default()
    }

    /// 在可选 [`CaveMask`] 约束下执行矿脉骨架及断层/矿囊/热液烟囱耦合。
    pub fn apply_with_mask(
        &self,
        ctx: &GenCtx,
        mask: Option<&CaveMask>,
        chunk: &mut dyn ChunkAccess,
    ) {
        self.apply_skeleton(ctx, mask, chunk);
        crate::vein_fault::apply_fault_veins(ctx, mask, chunk);
        crate::vein_pocket::apply_pocket_coupling(ctx, mask, chunk);
        crate::vein_chimney::apply_chimney_coupling(ctx, mask, chunk);
    }

    fn apply_skeleton(&self, ctx: &GenCtx, mask: Option<&CaveMask>, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let query = query_chunk_veins_with(ctx, &self.provinces, ox, oy, oz);
        if query.veins.is_empty() {
            return;
        }
        for v in &query.veins {
            let x0 = v.aabb.min.x.max(ox);
            let x1 = v.aabb.max.x.min(ox + SIZE - 1);
            let y0 = v.aabb.min.y.max(oy).max(1);
            let y1 = v.aabb.max.y.min(oy + SIZE - 1);
            let z0 = v.aabb.min.z.max(oz);
            let z1 = v.aabb.max.z.min(oz + SIZE - 1);
            if x0 > x1 || y0 > y1 || z0 > z1 {
                continue;
            }
            for z in z0..=z1 {
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        let (lx, ly, lz) =
                            ((x - ox) as usize, (y - oy) as usize, (z - oz) as usize);
                        if mask.is_some_and(|m| m.is_protected(lx, ly, lz)) {
                            continue;
                        }
                        let Some(cur) = chunk.get(x, y, z) else {
                            continue;
                        };
                        if !ctx.palette.is_ore_host(cur) {
                            continue;
                        }
                        let p = Vec3i::new(x, y, z);
                        if let Some((rp, root_id)) = v.root {
                            if p == rp {
                                chunk.set(x, y, z, root_id);
                                continue;
                            }
                        }
                        if let Some(hit) = eval_vein(ctx.seed, v, p) {
                            let tier = grade_at(ctx.seed, p, hit.ratio_q10, hit.is_stringer);
                            let tmpl = template_for_block(ctx.palette, v.main_ore);
                            if let Some(block) =
                                pick_vein_block(ctx.seed, p, tier, tmpl, ctx.palette, v.main_ore)
                            {
                                chunk.set(x, y, z, block);
                            }
                        }
                    }
                }
            }
        }
    }
}

impl Stage for VeinStageV2 {
    fn name(&self) -> &'static str {
        "veins-v2"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        self.apply_with_mask(ctx, None, chunk);
    }
}
