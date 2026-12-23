//! 空间内重力方块待查队列、按真实加速度失稳判定与列级脱离聚类。
use crate::math::{
    dominant_axis_dir, dot, len, local_accel_at, sample_changed, scale, sub, to_ring_cell,
};
use crate::types::{
    BodyCell, BrokenBlock, FallingBody, SpaceEnv, StepOutcome, MAX_BODIES_PER_SPACE,
    MAX_CLUSTER_CELLS, MIN_TRIGGER_ACCEL,
};
use mw_physics::contact::resolve_material_pair;
use mw_physics::{FrameSample, MaterialDef, MaterialId};
use mw_space::Grid;
use mw_space_store::{Space, SpaceKey};
use mw_world::support::supports;
use mw_world::{BlockId, BlockPos, BlockRegistry, Face, AIR};
use std::collections::BTreeSet;

/// 单步最多检查的待查格数，防止大型空间变更瞬间卡顿。
const TRIGGER_BUDGET: usize = 256;

/// 单个附着空间的重力方块待查与休眠集合。
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct SpaceQueue {
    /// 需立即核对支撑状态的格子。
    pub(crate) pending: BTreeSet<BlockPos>,
    /// 已检查过且当前保持静止/失重的重力方块格子；参考系变化时自动唤醒。
    pub(crate) dormant: BTreeSet<BlockPos>,
    /// 上一次采样时的参考系样本（不写入存档）。
    pub(crate) last_sample: Option<FrameSample>,
}

impl SpaceQueue {
    /// 通知某格变化：该格与 6 个邻格入待查队列。
    pub(crate) fn notice(&mut self, space: Option<&Space>, pos: BlockPos) {
        let norm = |p: BlockPos| space.map_or(p, |s| s.normalize(p));
        self.pending.insert(norm(pos));
        for f in Face::ALL {
            self.pending.insert(norm(pos.neighbor(f)));
        }
    }

    /// 将全部休眠重力方块移入待查队列。
    pub(crate) fn wake_all(&mut self) {
        self.pending.extend(std::mem::take(&mut self.dormant));
    }

    /// 参考系发生变化时自动唤醒休眠方块。
    pub(crate) fn sync_sample(&mut self, sample: FrameSample) {
        if let Some(prev) = self.last_sample {
            if sample_changed(&prev, &sample) && !self.dormant.is_empty() {
                self.wake_all();
            }
        }
        self.last_sample = Some(sample);
    }
}

/// 该格在宿主空间中是否为实心（含大环不可建骨架）。
pub(crate) fn is_solid_at(
    space: &Space,
    grid: &Grid,
    reg: &dyn BlockRegistry,
    pos: BlockPos,
) -> bool {
    if let Grid::Ring(shape) = grid {
        if shape.is_frame(to_ring_cell(pos)) {
            return true;
        }
    }
    let id = space.get(pos);
    reg.is_solid(id) && !reg.is_liquid(id)
}

/// 该格是否能完整承托重力方块（整格实心方块或大环不可建骨架）。
pub(crate) fn is_full_support_at(
    space: &Space,
    grid: &Grid,
    reg: &dyn BlockRegistry,
    pos: BlockPos,
) -> bool {
    if let Grid::Ring(shape) = grid {
        if shape.is_frame(to_ring_cell(pos)) {
            return true;
        }
    }
    supports(reg, space.get(pos))
}

/// 解析宿主空间某格支撑面的材质标识与参数。
pub(crate) fn surface_material_at(
    space: &Space,
    reg: &dyn BlockRegistry,
    env: &SpaceEnv<'_>,
    pos: BlockPos,
) -> (MaterialId, MaterialDef) {
    let id = space.get(pos);
    if let Some(phys) = env.physics {
        if let Some(def) = reg.def(id) {
            let mat_id = phys.block_material_or_default(&def.name);
            let mat_def = phys.material_or_default(&mat_id);
            return (mat_id, mat_def);
        }
    }
    (MaterialId("base:plain".to_owned()), env.surface_material)
}

/// 检查重力方块 `pos` 在当前有效加速度 `a_local` 下的支撑状态。
enum SupportCheck {
    /// 失重或受支撑稳定，留在休眠集。
    Stable,
    /// 直接压在非整格实心方块上（如半砖），原地碎裂。
    BreakInPlace,
    /// 失去支撑或静摩擦被击穿，沿 `fall_dir`（主支撑法线反方向）脱离为下落体。
    Detach { stack_axis: [i32; 3] },
}

fn check_support(
    space: &Space,
    reg: &dyn BlockRegistry,
    env: &SpaceEnv<'_>,
    pos: BlockPos,
) -> SupportCheck {
    let center = [pos.x as f64 + 0.5, pos.y as f64 + 0.5, pos.z as f64 + 0.5];
    let a = local_accel_at(&env.placed.grid, &env.sample, center, [0.0; 3]);
    if len(a) < MIN_TRIGGER_ACCEL {
        return SupportCheck::Stable;
    }
    let Some(dir) = dominant_axis_dir(a) else {
        return SupportCheck::Stable;
    };
    let under = space.normalize(pos.offset(dir));
    if !is_solid_at(space, &env.placed.grid, reg, under) {
        return SupportCheck::Detach { stack_axis: dir };
    }
    if !is_full_support_at(space, &env.placed.grid, reg, under) {
        return SupportCheck::BreakInPlace;
    }
    // 支撑面为整格实心时，检查切向有效加速度是否击穿库仑静摩擦锥（如急加速甲板或大倾角）。
    let n = [-f64::from(dir[0]), -f64::from(dir[1]), -f64::from(dir[2])];
    let a_n = (-dot(a, n)).max(0.0);
    let a_t = sub(a, scale(n, dot(a, n)));
    let a_t_mag = len(a_t);
    if a_t_mag > 1e-6 {
        let block_id = MaterialId("base:falling_block".to_owned());
        let (surf_id, surf_def) = surface_material_at(space, reg, env, under);
        let eff = resolve_material_pair(&block_id, env.block_material, &surf_id, surf_def, &[])
            .unwrap_or(env.block_material);
        if a_t_mag > f64::from(eff.static_friction) * a_n + 1e-6 {
            if let Some(slip_dir) = dominant_axis_dir(a_t) {
                let side = space.normalize(pos.offset(slip_dir));
                if !is_solid_at(space, &env.placed.grid, reg, side) {
                    return SupportCheck::Detach { stack_axis: dir };
                }
            }
        }
    }
    SupportCheck::Stable
}

fn is_falling_block(space: &Space, reg: &dyn BlockRegistry, pos: BlockPos) -> Option<BlockId> {
    let id = space.get(pos);
    (id != AIR && reg.def(id).is_some_and(|d| d.falling)).then_some(id)
}

/// 从 `start` 沿 `-stack_axis` 收集连续堆叠的重力方块列（不包含超过上限的格）。
fn collect_column(
    space: &Space,
    reg: &dyn BlockRegistry,
    start: BlockPos,
    stack_axis: [i32; 3],
) -> Vec<(BlockPos, BlockId)> {
    let up = [-stack_axis[0], -stack_axis[1], -stack_axis[2]];
    let mut out = Vec::new();
    let mut cur = space.normalize(start);
    let mut seen = BTreeSet::new();
    while out.len() < MAX_CLUSTER_CELLS && seen.insert(cur) {
        let Some(block) = is_falling_block(space, reg, cur) else {
            break;
        };
        out.push((cur, block));
        cur = space.normalize(cur.offset(up));
    }
    out
}

/// 触发检测上下文：汇总当前空间活动体数量、编号分配器与输出缓冲。
pub(crate) struct TriggerState<'a> {
    pub(crate) queue: &'a mut SpaceQueue,
    pub(crate) active_count: usize,
    pub(crate) next_id: &'a mut u64,
    pub(crate) out_bodies: &'a mut Vec<FallingBody>,
    pub(crate) outcome: &'a mut StepOutcome,
}

/// 处理空间待查队列，将失稳重力方块列转为 [`FallingBody`]。
pub(crate) fn process_triggers(
    host: SpaceKey,
    space: &mut Space,
    reg: &dyn BlockRegistry,
    env: &SpaceEnv<'_>,
    st: &mut TriggerState<'_>,
) {
    st.queue.sync_sample(env.sample);
    let mut current_count = st.active_count;
    let mut checked = 0;
    while checked < TRIGGER_BUDGET {
        let Some(raw) = st.queue.pending.pop_first() else {
            break;
        };
        checked += 1;
        let pos = space.normalize(raw);
        let Some(block) = is_falling_block(space, reg, pos) else {
            st.queue.dormant.remove(&pos);
            continue;
        };
        match check_support(space, reg, env, pos) {
            SupportCheck::Stable => {
                st.queue.dormant.insert(pos);
            }
            SupportCheck::BreakInPlace => {
                space.set(pos, AIR);
                st.queue.dormant.remove(&pos);
                st.queue.notice(Some(space), pos);
                st.outcome.removed_cells.push((host, pos));
                st.outcome.broken.push(BrokenBlock {
                    host,
                    at: [pos.x as f64 + 0.5, pos.y as f64 + 0.5, pos.z as f64 + 0.5],
                    cell: pos,
                    block,
                });
            }
            SupportCheck::Detach { stack_axis } => {
                if current_count >= MAX_BODIES_PER_SPACE {
                    st.queue.pending.insert(pos);
                    break;
                }
                let col = collect_column(space, reg, pos, stack_axis);
                if col.is_empty() {
                    continue;
                }
                let anchor = col[0].0;
                let mut cells = Vec::with_capacity(col.len());
                let up = [-stack_axis[0], -stack_axis[1], -stack_axis[2]];
                for (idx, &(cell_pos, b)) in col.iter().enumerate() {
                    space.set(cell_pos, AIR);
                    st.queue.dormant.remove(&cell_pos);
                    st.queue.pending.remove(&cell_pos);
                    st.outcome.removed_cells.push((host, cell_pos));
                    let k = idx as i32;
                    cells.push(BodyCell {
                        offset: [up[0] * k, up[1] * k, up[2] * k],
                        block: b,
                    });
                }
                // 超过单簇上限而留在顶部的重力方块需要被继续检查。
                let next_above = space.normalize(col[col.len() - 1].0.offset(up));
                if is_falling_block(space, reg, next_above).is_some() {
                    st.queue.pending.insert(next_above);
                }
                cells.sort_unstable_by_key(|c| c.offset);
                let id = *st.next_id;
                *st.next_id = st.next_id.saturating_add(1);
                st.out_bodies.push(FallingBody {
                    id,
                    host,
                    pos: [anchor.x as f64, anchor.y as f64, anchor.z as f64],
                    vel: [0.0; 3],
                    cells,
                    rest_steps: 0,
                    last_normal: None,
                });
                st.outcome.spawned.push(id);
                current_count += 1;
            }
        }
    }
}
