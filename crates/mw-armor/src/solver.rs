//! 载具各向异性装甲 `120 Hz` 事件驱动求解主循环编排（S08 / #3583）。
//!
//! 休眠态载具仅做活跃位与队列检查实现零开销跳过；活跃时依次编排弹道命中与载荷分解、
//! 有界局部传播、凹陷与屈曲回映（溢出回映褶皱）、接缝损伤与拉链撕裂队列及环路拆分。
use crate::ballistics::resolve_ballistic_hit;
use crate::config::{ArmorBudgetConfig, ArmorTuning};
use crate::dent::apply_dent_return;
use crate::fracture::find_detached_fragments;
use crate::propagate::propagate_impulse;
use crate::shell::{dot3, unit_i8_vec, ShellImpact, ShellKind};
use crate::solver_passes::{dent_cfg, refresh_normals, solve_buckling, solve_seams};
use crate::state::ArmorState;
use crate::topology::ArmorTopology;
use crate::types::{ArmorEvent, LocalCell, StripId};
use crate::unzip::step_unzip_queue;
use std::collections::{BTreeMap, BTreeSet};

/// 单固定物理步求解上下文。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepContext {
    /// 固定物理步长（秒，如 `1.0 / 120.0`）。
    pub dt: f32,
    /// 用于连通分量拆分判断的主载具锚点格（如驾驶座格）。
    pub root_cell: LocalCell,
    /// 载具局部质心位置。
    pub center_of_mass: [f32; 3],
}

/// 单固定物理步求解结果摘要。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StepReport {
    /// 本步产生的确定性装甲事件。
    pub events: Vec<ArmorEvent>,
    /// 本步是否因载具处于休眠态而直接跳过。
    pub skipped_dormant: bool,
    /// 本步分离出的独立碎片组件列表。
    pub detached_fragments: Vec<Vec<LocalCell>>,
}

/// 载具各向异性装甲求解主循环入口（无状态编排器）。
#[derive(Clone, Copy, Debug, Default)]
pub struct ArmorSolver;

impl ArmorSolver {
    /// 推进单辆载具一个固定物理步。
    pub fn step(
        ctx: StepContext,
        state: &mut ArmorState,
        topo: &ArmorTopology,
        hits: &[ShellImpact],
        budget: &ArmorBudgetConfig,
        tuning: &ArmorTuning,
    ) -> StepReport {
        if !state.is_active() && hits.is_empty() && state.pending_unzip().is_empty() {
            return StepReport {
                skipped_dormant: true,
                ..Default::default()
            };
        }
        let mut rep = StepReport::default();
        if !ctx.dt.is_finite()
            || ctx.dt <= 0.0
            || budget.validate().is_err()
            || tuning.validate().is_err()
        {
            return rep;
        }
        let prev = state_sig(state);

        // 1–2. 弹道命中判定、正交载荷分解与有界局部冲量传播。
        let (loads, he) = collect_loads(ctx, hits, topo, state, budget, tuning, &mut rep.events);

        // 3. 弹塑性凹陷回映、欧拉板屈曲校核（含溢出褶皱闭环）与偏移法线更新。
        let mut dented = BTreeSet::new();
        let mut strips: BTreeMap<StripId, Vec<(LocalCell, [f32; 3])>> = BTreeMap::new();
        for (&cell, &load) in &loads {
            let Some(s) = topo.strip_at(cell).and_then(|id| topo.strip(id)) else {
                continue;
            };
            strips.entry(s.id).or_default().push((cell, load));
            let n_load = dot3(load, unit_i8_vec(s.plate_normal));
            if let (_, Some(ev)) = apply_dent_return(cell, n_load, dent_cfg(s), state, tuning) {
                dented.insert(cell);
                rep.events.push(ev);
            }
        }
        solve_buckling(&strips, topo, state, tuning, &mut dented, &mut rep.events);
        refresh_normals(&dented, topo, state, tuning);

        // 4. 接缝混合模式损伤与拉链撕裂队列（严格受每步断缝上限约束）。
        let direct = solve_seams(&loads, &he, topo, state, budget, tuning, &mut rep.events);
        let uz_budget = ArmorBudgetConfig {
            max_seams_severed_per_step: budget.max_seams_severed_per_step.saturating_sub(direct),
            ..*budget
        };
        let uz_evs = step_unzip_queue(topo, state, &uz_budget);
        let uz_sev = uz_evs
            .iter()
            .any(|e| matches!(e, ArmorEvent::SeamSevered { .. }));
        rep.events.extend(uz_evs);

        // 5. 仅在本步发生断缝时执行结构环路拆分检查。
        if direct > 0 || uz_sev {
            let frags = find_detached_fragments(ctx.root_cell, topo, state, budget);
            rep.events.extend(
                frags
                    .iter()
                    .map(|c| ArmorEvent::FragmentDetached { cells: c.clone() }),
            );
            rep.detached_fragments = frags;
        }

        // 6. 修订号递增与零损伤休眠回收。
        if state_sig(state) != prev || direct > 0 || uz_sev {
            state.advance_rev();
        }
        if state.is_clean() && state.pending_unzip().is_empty() {
            state.set_active(false);
        }
        rep
    }
}

fn state_sig(s: &ArmorState) -> (usize, usize, usize, usize) {
    (
        s.dirty_cells().len(),
        s.dirty_seams().len(),
        s.buckled_strips().len(),
        s.pending_unzip().len(),
    )
}

fn collect_loads(
    ctx: StepContext,
    hits: &[ShellImpact],
    topo: &ArmorTopology,
    state: &ArmorState,
    budget: &ArmorBudgetConfig,
    tuning: &ArmorTuning,
    events: &mut Vec<ArmorEvent>,
) -> (BTreeMap<LocalCell, [f32; 3]>, BTreeSet<LocalCell>) {
    let (mut origins, mut he) = (BTreeMap::new(), BTreeSet::new());
    for imp in hits {
        let Some(h) = resolve_ballistic_hit(imp, ctx.center_of_mass, topo, state, tuning) else {
            continue;
        };
        events.push(ArmorEvent::BallisticHit {
            cell: h.cell,
            ricochet: h.ricochet,
            penetrated: h.penetrated,
            spalled: h.spalled,
        });
        for l in h.loads {
            add_vec3(&mut origins, l.cell, l.impulse_local);
            if matches!(imp.kind, ShellKind::He) {
                he.insert(l.cell);
            }
        }
    }
    let mut out = BTreeMap::new();
    for (cell, imp) in origins {
        for (c, l) in propagate_impulse(cell, imp, topo, state, budget, tuning).cell_loads {
            add_vec3(&mut out, c, l);
        }
    }
    (out, he)
}

fn add_vec3(map: &mut BTreeMap<LocalCell, [f32; 3]>, cell: LocalCell, delta: [f32; 3]) {
    let e = map.entry(cell).or_insert([0.0_f32; 3]);
    e[0] += delta[0];
    e[1] += delta[1];
    e[2] += delta[2];
}
