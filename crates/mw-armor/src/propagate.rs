//! 受击格出发的有界局部冲量扩散求解器。
//!
//! 按出边相对刚度 `k_e / sum(k)` 分流载荷并乘每跳衰减系数，严格遵守规范序与
//! [`ArmorBudgetConfig`] 的跳数和访问边数预算。仅使用受限 IEEE-754 基础浮点与
//! `BTreeMap` / `BTreeSet` 规范容器，保证确定性。
use crate::config::{ArmorBudgetConfig, ArmorTuning};
use crate::state::ArmorState;
use crate::topology::ArmorTopology;
use crate::types::{LocalCell, StripId};
use std::collections::{BTreeMap, BTreeSet};

/// 局部冲量扩散输出：按局部格字典序存储的分配载荷。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PropagationOutput {
    /// 各受波及局部格分得的等效载荷向量（载具局部坐标）。
    pub cell_loads: BTreeMap<LocalCell, [f32; 3]>,
    /// 本次扩散实际访问的边数。
    pub visited_edges: usize,
    /// 是否因到达预算上限而截断。
    pub truncated: bool,
}

/// 从受击格执行有界局部冲量扩散 BFS。
///
/// 出边涵盖三类拓扑连接：
/// 1. 同条带沿主轴的连续相邻格（刚度 `along_stiffness_scale * thickness`）；
/// 2. 未断开的平行条带接缝边（刚度按两侧横向刚度均值、接头效率与接缝厚度加权）；
/// 3. 触及当前格的自动止裂/相交板材锚点（刚度按两侧横向刚度均值与厚度均值加权）。
///
/// 已标记屈曲的条带会按 `tuning.buckling_min_factor` 折减条内传导刚度，促使载荷
/// 自然绕流至相邻完好路径。
#[must_use]
pub fn propagate_impulse(
    origin: LocalCell,
    impulse: [f32; 3],
    topology: &ArmorTopology,
    state: &ArmorState,
    budget: &ArmorBudgetConfig,
    tuning: &ArmorTuning,
) -> PropagationOutput {
    let mut output = PropagationOutput::default();
    if topology.strip_at(origin).is_none() || !is_finite_vec3(impulse) {
        return output;
    }

    let alpha = if tuning.hop_attenuation.is_finite() {
        tuning.hop_attenuation.clamp(0.0, 1.0)
    } else {
        0.0
    };

    output.cell_loads.insert(origin, impulse);
    let mut visited = BTreeSet::new();
    visited.insert(origin);

    let mut frontier = BTreeMap::new();
    frontier.insert(origin, impulse);
    let mut hop: u32 = 0;

    while !frontier.is_empty() {
        if hop >= budget.max_propagation_hops {
            if has_any_unvisited_edge(&frontier, topology, state, tuning, &visited) {
                output.truncated = true;
            }
            break;
        }
        if alpha <= 0.0 {
            break;
        }

        let mut next_frontier: BTreeMap<LocalCell, [f32; 3]> = BTreeMap::new();
        for (&cell, &load) in &frontier {
            let mut edges = collect_unvisited_edges(cell, topology, state, tuning, &visited);
            if edges.is_empty() {
                continue;
            }
            if output.visited_edges >= budget.max_visited_edges {
                output.truncated = true;
                break;
            }

            let total_stiffness = sum_stiffness(&edges);
            if !total_stiffness.is_finite() || total_stiffness <= 0.0 {
                continue;
            }

            let remaining = budget.max_visited_edges - output.visited_edges;
            if edges.len() > remaining {
                edges.truncate(remaining);
                output.truncated = true;
            }

            for (nb, stiffness) in edges {
                output.visited_edges += 1;
                let share = (stiffness / total_stiffness) * alpha;
                let delta = [load[0] * share, load[1] * share, load[2] * share];
                add_vec3(&mut next_frontier, nb, delta);
            }
        }

        for (&nb, &delta) in &next_frontier {
            visited.insert(nb);
            add_vec3(&mut output.cell_loads, nb, delta);
        }

        if output.truncated && output.visited_edges >= budget.max_visited_edges {
            break;
        }

        frontier = next_frontier;
        hop = hop.saturating_add(1);
    }

    output
}

fn has_any_unvisited_edge(
    frontier: &BTreeMap<LocalCell, [f32; 3]>,
    topology: &ArmorTopology,
    state: &ArmorState,
    tuning: &ArmorTuning,
    visited: &BTreeSet<LocalCell>,
) -> bool {
    frontier
        .keys()
        .any(|&cell| !collect_unvisited_edges(cell, topology, state, tuning, visited).is_empty())
}

fn collect_unvisited_edges(
    cell: LocalCell,
    topology: &ArmorTopology,
    state: &ArmorState,
    tuning: &ArmorTuning,
    visited: &BTreeSet<LocalCell>,
) -> Vec<(LocalCell, f32)> {
    let Some(strip_id) = topology.strip_at(cell) else {
        return Vec::new();
    };
    let Some(strip) = topology.strip(strip_id) else {
        return Vec::new();
    };

    let mut merged: BTreeMap<LocalCell, f32> = BTreeMap::new();

    // 1. 同条带沿主轴的连续相邻格。
    let buckle_scale = if state.is_strip_buckled(strip_id) {
        if tuning.buckling_min_factor.is_finite() {
            tuning.buckling_min_factor.clamp(0.0, 1.0)
        } else {
            0.0
        }
    } else {
        1.0
    };
    let k_along = strip.armor_def.along_stiffness_scale * strip.thickness * buckle_scale;
    if k_along.is_finite() && k_along > 0.0 {
        let axis_dir = strip.axis.unit_vec();
        for sign in [-1_i32, 1_i32] {
            let Some(nb) = offset_cell(cell, axis_dir, sign) else {
                continue;
            };
            if visited.contains(&nb) {
                continue;
            }
            if topology.strip_at(nb) == Some(strip_id) {
                add_stiffness(&mut merged, nb, k_along);
            }
        }
    }

    // 2. 未断开的平行条带接缝边。
    for &seam_id in topology.seams_touching_cell(cell) {
        if state.is_seam_severed(seam_id) {
            continue;
        }
        let Some(seam) = topology.seam(seam_id) else {
            continue;
        };
        let nb = if seam.cell_a == cell {
            seam.cell_b
        } else {
            seam.cell_a
        };
        if visited.contains(&nb) {
            continue;
        }
        let eta = state
            .seam_efficiency_override(seam_id)
            .unwrap_or(seam.efficiency);
        if !eta.is_finite() || eta <= 0.0 {
            continue;
        }
        let k_seam = pair_across_stiffness(topology, seam.strip_a, seam.strip_b, seam.thickness)
            * eta.min(1.0);
        if k_seam.is_finite() && k_seam > 0.0 {
            add_stiffness(&mut merged, nb, k_seam);
        }
    }

    // 3. 正交叠层与相交板材锚点接触边。
    for &anchor_id in &strip.anchor_ids {
        let Some(anchor) = topology.anchor(anchor_id) else {
            continue;
        };
        let nb = if anchor.cell_a == cell {
            anchor.cell_b
        } else if anchor.cell_b == cell {
            anchor.cell_a
        } else {
            continue;
        };
        if visited.contains(&nb) {
            continue;
        }
        let Some(sa) = topology.strip(anchor.strip_a) else {
            continue;
        };
        let Some(sb) = topology.strip(anchor.strip_b) else {
            continue;
        };
        let t_avg = 0.5 * (sa.thickness + sb.thickness);
        let k_anchor = pair_across_stiffness(topology, anchor.strip_a, anchor.strip_b, t_avg);
        if k_anchor.is_finite() && k_anchor > 0.0 {
            add_stiffness(&mut merged, nb, k_anchor);
        }
    }

    merged.into_iter().collect()
}

fn pair_across_stiffness(
    topology: &ArmorTopology,
    strip_a: StripId,
    strip_b: StripId,
    thickness: f32,
) -> f32 {
    let (Some(sa), Some(sb)) = (topology.strip(strip_a), topology.strip(strip_b)) else {
        return 0.0;
    };
    let across_avg =
        0.5 * (sa.armor_def.across_stiffness_scale + sb.armor_def.across_stiffness_scale);
    across_avg * thickness
}

fn offset_cell(cell: LocalCell, unit: [i8; 3], sign: i32) -> Option<LocalCell> {
    Some([
        cell[0].checked_add(i32::from(unit[0]) * sign)?,
        cell[1].checked_add(i32::from(unit[1]) * sign)?,
        cell[2].checked_add(i32::from(unit[2]) * sign)?,
    ])
}

fn add_stiffness(map: &mut BTreeMap<LocalCell, f32>, cell: LocalCell, value: f32) {
    let entry = map.entry(cell).or_insert(0.0);
    *entry += value;
}

fn sum_stiffness(edges: &[(LocalCell, f32)]) -> f32 {
    let mut sum = 0.0_f32;
    for &(_, k) in edges {
        sum += k;
    }
    sum
}

fn add_vec3(map: &mut BTreeMap<LocalCell, [f32; 3]>, cell: LocalCell, delta: [f32; 3]) {
    let entry = map.entry(cell).or_insert([0.0, 0.0, 0.0]);
    entry[0] += delta[0];
    entry[1] += delta[1];
    entry[2] += delta[2];
}

fn is_finite_vec3(v: [f32; 3]) -> bool {
    v[0].is_finite() && v[1].is_finite() && v[2].is_finite()
}
