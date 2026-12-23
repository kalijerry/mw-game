//! 超阈值局部塑性凹陷的碰撞体与净空反馈适配层。
//!
//! 仅当某格塑性凹陷跨越阈值（`dent_collision_threshold_ratio`）或已越阈格的凹陷变化量
//! 达到滞回步进（[`REBUILD_DELTA_Q`]）时才触发碰撞体更新，避免亚阈值微小抖动引发
//! 高频重建 Rapier 合并体素碰撞体。
//!
//! - 无越阈凹陷格时退回标准单一体素碰撞体，保持与既有 `mw-vehicle` 完全一致。
//! - 存在越阈凹陷格时构造 `Compound(合并体素, 局部退让/外凸立方体)`，使碰撞体自身位姿
//!   与刚体完全对齐，同时兼容 [`crate::grazing::GrazingContactHook`] 与既有撞击破坏判定。
use crate::armor::CraftArmor;
use crate::cell::Cell3;
use crate::grid::Grid;
use mw_armor::config::ArmorTuning;
use mw_armor::state::ArmorState;
use mw_armor::topology::ArmorTopology;
use mw_armor::types::LocalCell;
use rapier3d::prelude::{
    ActiveHooks, Collider, ColliderBuilder, IVector, Pose, SharedShape, Vector,
};
use std::collections::BTreeMap;

/// 已越阈凹陷格再次触发碰撞体更新所需的最小量化凹陷变化量（对应约 `0.05` 格）。
pub(crate) const REBUILD_DELTA_Q: u16 = 50;

/// 单格局部凹陷后的碰撞外形与净空描述。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DentShape {
    pub cell: LocalCell,
    pub center: Vector,
    pub half_extents: Vector,
    pub signed_ratio: f32,
}

/// 运行期已烘焙到碰撞体中的超阈值凹陷缓存与重建统计。
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ArmorColliderState {
    committed: BTreeMap<LocalCell, i16>,
    rebuild_count: u64,
}

impl ArmorColliderState {
    /// 返回已触发的碰撞体重建累计次数（供测试与诊断核对）。
    #[must_use]
    pub fn rebuild_count(&self) -> u64 {
        self.rebuild_count
    }

    /// 返回当前已烘焙进碰撞体的超阈值凹陷表（供只读查询）。
    #[must_use]
    pub fn committed(&self) -> &BTreeMap<LocalCell, i16> {
        &self.committed
    }

    /// 检查当前 `state` 相对上次烘焙快照是否需要重建碰撞体。
    ///
    /// 若需要重建，同步更新内部快照、递增重建计数并返回 `true`；否则零副作用返回 `false`。
    pub fn sync_if_needed(
        &mut self,
        state: &ArmorState,
        topo: &ArmorTopology,
        tuning: &ArmorTuning,
    ) -> bool {
        let thr_q = threshold_q(tuning);
        let next = collect_above_threshold(state, topo, thr_q);
        if !should_rebuild(&self.committed, &next) {
            return false;
        }
        self.committed = next;
        self.rebuild_count = self.rebuild_count.saturating_add(1);
        true
    }
}

/// 计算单格的有符号凹陷净空偏移比例（负值为向内凹陷退让，正值为向外鼓包凸出）。
#[must_use]
pub(crate) fn clearance_offset(cell: Cell3, state: &ArmorState, tuning: &ArmorTuning) -> f32 {
    let scale = safe_quant_scale(tuning);
    let max_ratio = tuning.max_plastic_dent_ratio.max(0.0);
    (f32::from(state.dent_q(cell)) / scale).clamp(-max_ratio, max_ratio)
}

/// 为载具构建融合了超阈值局部凹陷几何的 Rapier 碰撞体。
///
/// 无装甲或无越阈凹陷格时直接生成单一体素碰撞体（零额外开销）。
pub(crate) fn build_armor_collider(grid: &Grid, armor: Option<&CraftArmor>) -> Option<Collider> {
    let mut intact_voxels = Vec::new();
    let mut dented_shapes = Vec::new();
    let committed = armor.map(|a| a.collider_state.committed());

    for (cell, _) in grid.iter().filter(|(_, c)| c.solid) {
        if let (Some(arm), Some(map)) = (armor, committed) {
            if let Some(&dent_q) = map.get(&cell) {
                if let Some(shape) = dent_shape(cell, dent_q, &arm.topology, &arm.tuning) {
                    dented_shapes.push(shape);
                    continue;
                }
            }
        }
        intact_voxels.push(IVector::new(cell[0], cell[1], cell[2]));
    }

    if dented_shapes.is_empty() {
        return (!intact_voxels.is_empty()).then(|| {
            ColliderBuilder::voxels(Vector::splat(1.0), &intact_voxels)
                .friction(0.5)
                .density(0.0)
                .active_hooks(ActiveHooks::MODIFY_SOLVER_CONTACTS)
                .build()
        });
    }

    let mut parts: Vec<(Pose, SharedShape)> = Vec::with_capacity(dented_shapes.len() + 1);
    if !intact_voxels.is_empty() {
        parts.push((
            Pose::IDENTITY,
            SharedShape::voxels(Vector::splat(1.0), &intact_voxels),
        ));
    }
    for s in dented_shapes {
        parts.push((
            Pose::from_translation(s.center),
            SharedShape::cuboid(s.half_extents.x, s.half_extents.y, s.half_extents.z),
        ));
    }
    Some(
        ColliderBuilder::compound(parts)
            .friction(0.5)
            .density(0.0)
            .active_hooks(ActiveHooks::MODIFY_SOLVER_CONTACTS)
            .build(),
    )
}

/// 根据量化凹陷值与板面外法线计算单格退让/外凸立方体局部几何。
pub(crate) fn dent_shape(
    cell: LocalCell,
    dent_q: i16,
    topo: &ArmorTopology,
    tuning: &ArmorTuning,
) -> Option<DentShape> {
    let strip = topo.strip(topo.strip_at(cell)?)?;
    let scale = safe_quant_scale(tuning);
    let max_ratio = tuning.max_plastic_dent_ratio.max(0.0);
    let signed_ratio = (f32::from(dent_q) / scale).clamp(-max_ratio, max_ratio);
    let n = strip.plate_normal;
    let axis = (0..3).find(|&i| n[i] != 0)?;
    let mut center = [
        cell[0] as f32 + 0.5,
        cell[1] as f32 + 0.5,
        cell[2] as f32 + 0.5,
    ];
    let mut half = [0.5_f32; 3];
    half[axis] = 0.5 * (1.0 + signed_ratio).max(0.10);
    center[axis] += 0.5 * signed_ratio * f32::from(n[axis]);
    Some(DentShape {
        cell,
        center: Vector::new(center[0], center[1], center[2]),
        half_extents: Vector::new(half[0], half[1], half[2]),
        signed_ratio,
    })
}

fn threshold_q(tuning: &ArmorTuning) -> u16 {
    let raw = tuning.dent_collision_threshold_ratio.max(0.0) * safe_quant_scale(tuning);
    if !raw.is_finite() {
        return u16::MAX;
    }
    (raw + 0.5).clamp(1.0, f32::from(i16::MAX as u16)) as u16
}

fn safe_quant_scale(tuning: &ArmorTuning) -> f32 {
    if tuning.dent_quant_scale.is_finite() && tuning.dent_quant_scale > 0.0 {
        tuning.dent_quant_scale
    } else {
        1000.0
    }
}

fn collect_above_threshold(
    state: &ArmorState,
    topo: &ArmorTopology,
    thr_q: u16,
) -> BTreeMap<LocalCell, i16> {
    let mut out = BTreeMap::new();
    for (&cell, dmg) in state.cells() {
        if dmg.dent_q.unsigned_abs() >= thr_q && topo.strip_at(cell).is_some() {
            out.insert(cell, dmg.dent_q);
        }
    }
    out
}

fn should_rebuild(prev: &BTreeMap<LocalCell, i16>, next: &BTreeMap<LocalCell, i16>) -> bool {
    if prev.len() != next.len() {
        return true;
    }
    for (&cell, &new_q) in next {
        let Some(&old_q) = prev.get(&cell) else {
            return true;
        };
        if (i32::from(new_q) - i32::from(old_q)).unsigned_abs() >= u32::from(REBUILD_DELTA_Q) {
            return true;
        }
    }
    false
}
