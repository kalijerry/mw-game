//! 载具局部弹道命中、斜置等效厚度、跳弹/穿透/层裂判定（S06 / #3581）。
//!
//! 入射余弦优先读取侧车 `ArmorState` 中的偏移法线 `n'`，仅使用受限 IEEE-754
//! 基础浮点运算与余弦值比较跳弹临界角，禁用平台差异三角函数。
use crate::config::ArmorTuning;
use crate::shell::{
    build_loads, cell_center, dot3, is_finite3, length3, normalize3, scale3, sub3, surface_normal,
    DecomposedLoad, LoadRequest, ShellImpact, ShellKind,
};
use crate::state::ArmorState;
use crate::topology::ArmorTopology;
use crate::types::{LocalCell, StripInfo};
use std::collections::BTreeMap;

/// 视为纯切向掠射的最小余弦阈值（防止除以零）。
const MIN_INCIDENCE_COS: f32 = 1e-6;

/// 单次局部弹道命中解算结果。
#[derive(Clone, Debug, PartialEq)]
pub struct HitOutcome {
    /// 命中的局部格。
    pub cell: LocalCell,
    /// 载具局部精确命中点。
    pub at_local: [f32; 3],
    /// 实际使用的表面单位法线（已考虑偏移法线 `n'`，朝向入射方向）。
    pub hit_normal: [f32; 3],
    /// 入射角余弦 `|v_in · n'|`。
    pub incidence_cos: f32,
    /// 斜置等效视线厚度 `t_eff = t / cos_theta`。
    pub effective_thickness: f32,
    /// 是否发生跳弹。
    pub ricochet: bool,
    /// 是否击穿装甲。
    pub penetrated: bool,
    /// 是否产生背面层裂。
    pub spalled: bool,
    /// 拟注入后续求解流程的局部载荷清单。
    pub loads: Vec<DecomposedLoad>,
}

/// 执行载具局部弹道命中判定与载荷生成。
///
/// - 在拓扑覆盖的整数 AABB 内使用 3D DDA 步进查找首个命中格；
/// - 优先从侧车 `state` 读取偏移法线 `n'` 计算 `cos_theta = |dir · n'|` 与 `t_eff = t / cos_theta`；
/// - `Ap` 跳弹判定直接比较余弦阈值 `cos_theta <= ricochet_cos_threshold`；
/// - 按 [`ShellKind`] 分别产出集中冲击载荷（`Ap`）、多格超压法向载荷（`He`）或切向剪切载荷（`Shock`）。
#[must_use]
pub fn resolve_ballistic_hit(
    impact: &ShellImpact,
    center_of_mass: [f32; 3],
    topology: &ArmorTopology,
    state: &ArmorState,
    tuning: &ArmorTuning,
) -> Option<HitOutcome> {
    if !is_valid_impact(impact, center_of_mass) {
        return None;
    }
    let dir = normalize3(impact.ray_dir)?;
    let (cell, at_local) = raycast_topology(impact.ray_origin, dir, topology)?;
    let strip = topology.strip(topology.strip_at(cell)?)?;

    let raw_normal = surface_normal(cell, strip.plate_normal, state);
    let hit_normal = if dot3(dir, raw_normal) > 0.0 {
        scale3(raw_normal, -1.0)
    } else {
        raw_normal
    };
    let incidence_cos = dot3(dir, hit_normal).abs().min(1.0);
    let effective_thickness = if incidence_cos > MIN_INCIDENCE_COS {
        strip.thickness / incidence_cos
    } else {
        f32::INFINITY
    };

    let ricochet = matches!(impact.kind, ShellKind::Ap)
        && (incidence_cos <= strip.armor_def.ricochet_cos_threshold
            || incidence_cos <= MIN_INCIDENCE_COS);
    let penetrated = matches!(impact.kind, ShellKind::Ap | ShellKind::He)
        && !ricochet
        && impact.penetration >= effective_thickness;
    let spalled = is_spalled(impact, strip, effective_thickness, ricochet, penetrated);
    let req = LoadRequest {
        impact,
        dir,
        cell,
        at_local,
        hit_normal,
        incidence_cos,
        strip,
        center_of_mass,
        ricochet,
    };
    let weighted = if matches!(impact.kind, ShellKind::Ap) {
        vec![(cell, 1.0)]
    } else {
        collect_weighted_cells(cell, at_local, impact.blast_radius, topology)
    };
    let loads = build_loads(&req, &weighted, topology, state, tuning);

    Some(HitOutcome {
        cell,
        at_local,
        hit_normal,
        incidence_cos,
        effective_thickness,
        ricochet,
        penetrated,
        spalled,
        loads,
    })
}

fn is_valid_impact(impact: &ShellImpact, center_of_mass: [f32; 3]) -> bool {
    is_finite3(impact.ray_origin)
        && is_finite3(impact.ray_dir)
        && is_finite3(center_of_mass)
        && impact.impulse_mag.is_finite()
        && impact.impulse_mag >= 0.0
        && impact.penetration.is_finite()
        && impact.penetration >= 0.0
        && impact.blast_radius.is_finite()
        && impact.blast_radius >= 0.0
}

fn is_spalled(
    impact: &ShellImpact,
    strip: &StripInfo,
    effective_thickness: f32,
    ricochet: bool,
    penetrated: bool,
) -> bool {
    let def = &strip.armor_def;
    if ricochet || def.spall_factor <= 0.0 || matches!(impact.kind, ShellKind::Shock) {
        return false;
    }
    penetrated
        || impact.penetration * (1.0 + def.spall_factor) >= effective_thickness
        || impact.impulse_mag * def.spall_factor >= def.yield_threshold * strip.thickness
}

fn topology_bounds(topology: &ArmorTopology) -> Option<(LocalCell, LocalCell)> {
    let mut lo = [i32::MAX; 3];
    let mut hi = [i32::MIN; 3];
    let mut found = false;
    for strip in topology.strips() {
        for &c in &strip.cells {
            found = true;
            for i in 0..3 {
                lo[i] = lo[i].min(c[i]);
                hi[i] = hi[i].max(c[i]);
            }
        }
    }
    found.then_some((lo, hi))
}

fn raycast_topology(
    origin: [f32; 3],
    dir: [f32; 3],
    topology: &ArmorTopology,
) -> Option<(LocalCell, [f32; 3])> {
    let (lo, hi) = topology_bounds(topology)?;
    let (mut t_enter, mut t_exit, mut entry_axis) = (0.0_f32, f32::INFINITY, None);
    for i in 0..3 {
        let (b_min, b_max) = (lo[i] as f32, (hi[i] as f64 + 1.0) as f32);
        if dir[i].abs() <= 1e-12 {
            if origin[i] < b_min || origin[i] > b_max {
                return None;
            }
            continue;
        }
        let inv = 1.0 / dir[i];
        let (mut t1, mut t2) = ((b_min - origin[i]) * inv, (b_max - origin[i]) * inv);
        if t1 > t2 {
            std::mem::swap(&mut t1, &mut t2);
        }
        if t1 > t_enter {
            t_enter = t1;
            entry_axis = Some(i);
        }
        t_exit = t_exit.min(t2);
        if t_enter > t_exit {
            return None;
        }
    }
    if t_exit < 0.0 {
        return None;
    }

    let p_start = [
        origin[0] + t_enter * dir[0],
        origin[1] + t_enter * dir[1],
        origin[2] + t_enter * dir[2],
    ];
    let (mut step, mut cell) = ([0_i32; 3], [0_i32; 3]);
    let (mut t_delta, mut t_max) = ([f32::INFINITY; 3], [f32::INFINITY; 3]);
    for i in 0..3 {
        step[i] = if dir[i] > 1e-12 {
            1
        } else if dir[i] < -1e-12 {
            -1
        } else {
            0
        };
        let raw = if entry_axis == Some(i) {
            if step[i] > 0 {
                lo[i]
            } else {
                hi[i]
            }
        } else {
            p_start[i].floor() as i32
        };
        cell[i] = raw.max(lo[i]).min(hi[i]);
        if step[i] != 0 {
            t_delta[i] = (1.0 / dir[i]).abs();
            let bound = if step[i] > 0 {
                cell[i] as f32 + 1.0
            } else {
                cell[i] as f32
            };
            t_max[i] = t_enter + ((bound - p_start[i]) / dir[i]).max(0.0);
        }
    }

    let span = (i64::from(hi[0]) - i64::from(lo[0]))
        .saturating_add(i64::from(hi[1]) - i64::from(lo[1]))
        .saturating_add(i64::from(hi[2]) - i64::from(lo[2])) as usize;
    let mut t_curr = t_enter;
    for _ in 0..span.saturating_add(3) {
        if topology.strip_at(cell).is_some() {
            let hit = [
                origin[0] + t_curr * dir[0],
                origin[1] + t_curr * dir[1],
                origin[2] + t_curr * dir[2],
            ];
            return Some((cell, hit));
        }
        let axis = if t_max[0] <= t_max[1] && t_max[0] <= t_max[2] {
            0
        } else if t_max[1] <= t_max[2] {
            1
        } else {
            2
        };
        if step[axis] == 0 {
            break;
        }
        t_curr = t_max[axis];
        t_max[axis] += t_delta[axis];
        let next = cell[axis].checked_add(step[axis])?;
        if next < lo[axis] || next > hi[axis] {
            break;
        }
        cell[axis] = next;
    }
    None
}

fn collect_weighted_cells(
    hit_cell: LocalCell,
    at_local: [f32; 3],
    blast_radius: f32,
    topology: &ArmorTopology,
) -> Vec<(LocalCell, f32)> {
    let mut weights = BTreeMap::new();
    weights.insert(hit_cell, 1.0_f32);
    if blast_radius > 0.0 {
        for strip in topology.strips() {
            for &cell in &strip.cells {
                if cell == hit_cell {
                    continue;
                }
                let dist = length3(sub3(cell_center(cell), at_local));
                if dist < blast_radius {
                    let w = (1.0 - dist / blast_radius).max(0.0);
                    if w > 0.0 {
                        weights.insert(cell, w);
                    }
                }
            }
        }
    }
    let total: f32 = weights.values().copied().sum();
    if !total.is_finite() || total <= 0.0 {
        return vec![(hit_cell, 1.0)];
    }
    weights.into_iter().map(|(c, w)| (c, w / total)).collect()
}
