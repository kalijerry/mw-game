//! 接缝断开后的定向重分配与拉链式撕裂队列推进。
//!
//! 沿条带主轴向前传导撕裂前沿，遇自动正交叠层/相交板材锚点或战地补丁锚点即止裂，
//! 并严格受 [`ArmorBudgetConfig::max_seams_severed_per_step`] 限制，超额边确定性顺延至下一步。
use crate::config::ArmorBudgetConfig;
use crate::state::ArmorState;
use crate::topology::ArmorTopology;
use crate::types::{AnchorId, ArmorEvent, SeamEdge, SeamId};

/// 接缝效率到这个数的是焊缝：裂在原地，不像铆钉线那样一路拉开。
pub const WELDED_EFFICIENCY: f32 = 0.8;

/// 将刚断开接缝沿条带主轴相邻的共线接缝按确定性升序压入待撕裂队列。
///
/// 若当前接缝本身已处于止裂锚点处，则不向相邻接缝传导撕裂前沿。
pub fn enqueue_unzip_continuation(
    topology: &ArmorTopology,
    state: &mut ArmorState,
    severed_seam: SeamId,
) {
    let Some(edge) = topology.seam(severed_seam) else {
        return;
    };
    if find_arresting_anchor(topology, state, edge).is_some() {
        return;
    }
    for next_id in continuation_seams(topology, edge) {
        state.enqueue_unzip(next_id);
    }
}

/// 单步推进拉链式撕裂队列并输出本步产生的断开与止裂事件。
///
/// 每步最多断开 `budget.max_seams_severed_per_step` 条接缝；未处理完的前沿保留在
/// [`ArmorState::pending_unzip`] 中，于下一步按确定性 FIFO 顺序继续推进。
pub fn step_unzip_queue(
    topology: &ArmorTopology,
    state: &mut ArmorState,
    budget: &ArmorBudgetConfig,
) -> Vec<ArmorEvent> {
    let limit = budget.max_seams_severed_per_step;
    if limit == 0 || state.pending_unzip().is_empty() {
        return Vec::new();
    }

    let mut events = Vec::new();
    let mut severed_this_step = 0usize;
    while severed_this_step < limit && !state.pending_unzip().is_empty() {
        let seam_id = state.pending_unzip.remove(0);
        if state.is_seam_severed(seam_id) {
            continue;
        }
        let Some(edge) = topology.seam(seam_id) else {
            continue;
        };
        if let Some(anchor_id) = find_arresting_anchor(topology, state, edge) {
            events.push(ArmorEvent::CrackArrested { seam_id, anchor_id });
            continue;
        }

        state.set_seam_damage_q(seam_id, u16::MAX);
        state.mark_seam_severed(seam_id);
        severed_this_step += 1;
        events.push(ArmorEvent::SeamSevered { seam_id });

        for next_id in continuation_seams(topology, edge) {
            state.enqueue_unzip(next_id);
        }
    }
    events
}

/// 查询拦截该接缝的最小确定性止裂锚点（优先战地补丁锚点，其次自动正交/相交锚点）。
fn find_arresting_anchor(
    topology: &ArmorTopology,
    state: &ArmorState,
    edge: &SeamEdge,
) -> Option<AnchorId> {
    if let Some(patch_id) = state.patch_anchor_for(edge.id) {
        return Some(patch_id);
    }
    if !edge.is_arrested {
        return None;
    }

    let mut best: Option<AnchorId> = None;
    for strip_id in [edge.strip_a, edge.strip_b] {
        let Some(strip) = topology.strip(strip_id) else {
            continue;
        };
        for &anchor_id in &strip.anchor_ids {
            let Some(anchor) = topology.anchor(anchor_id) else {
                continue;
            };
            let touches = anchor.cell_a == edge.cell_a
                || anchor.cell_b == edge.cell_a
                || anchor.cell_a == edge.cell_b
                || anchor.cell_b == edge.cell_b;
            if touches {
                best = Some(match best {
                    Some(prev) => prev.min(anchor_id),
                    None => anchor_id,
                });
            }
        }
    }
    best.or(Some(AnchorId(u32::MAX)))
}

/// 查找同一对平行条带之间沿主轴 `±1` 紧邻的共线接缝（按 [`SeamId`] 升序返回）。
fn continuation_seams(topology: &ArmorTopology, edge: &SeamEdge) -> Vec<SeamId> {
    if edge.efficiency >= WELDED_EFFICIENCY {
        return Vec::new();
    }
    let u = edge.axis.unit_vec();
    let mut next = Vec::with_capacity(2);
    for sign in [-1_i32, 1_i32] {
        let step = [
            i32::from(u[0]) * sign,
            i32::from(u[1]) * sign,
            i32::from(u[2]) * sign,
        ];
        let (Some(next_a), Some(next_b)) = (
            checked_add_cell(edge.cell_a, step),
            checked_add_cell(edge.cell_b, step),
        ) else {
            continue;
        };
        for &cand_id in topology.seams_touching_cell(next_a) {
            if cand_id == edge.id {
                continue;
            }
            let Some(cand) = topology.seam(cand_id) else {
                continue;
            };
            let same_pair = cand.axis == edge.axis
                && cand.strip_a == edge.strip_a
                && cand.strip_b == edge.strip_b;
            let same_station = (cand.cell_a == next_a && cand.cell_b == next_b)
                || (cand.cell_a == next_b && cand.cell_b == next_a);
            if same_pair && same_station {
                next.push(cand_id);
            }
        }
    }
    next.sort();
    next.dedup();
    next
}

fn checked_add_cell(cell: [i32; 3], delta: [i32; 3]) -> Option<[i32; 3]> {
    Some([
        cell[0].checked_add(delta[0])?,
        cell[1].checked_add(delta[1])?,
        cell[2].checked_add(delta[2])?,
    ])
}
