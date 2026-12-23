//! 装甲求解主循环的屈曲回映、法线刷新与接缝损伤子阶段实现（S08 / #3583）。
use crate::buckling::{check_strip_buckling, record_strip_buckling};
use crate::config::{ArmorBudgetConfig, ArmorTuning, DEFAULT_CELL_SIZE};
use crate::dent::{apply_dent_return, compute_offset_normal, DentParams};
use crate::seam::{
    accumulate_seam_damage_with_strength, seam_mode_stresses, SeamLoad, SeamStrength,
};
use crate::shell::{dot3, unit_i8_vec};
use crate::state::{ArmorState, CellDamage};
use crate::topology::ArmorTopology;
use crate::types::{ArmorEvent, LocalCell, SeamEdge, StripId, StripInfo};
use crate::unzip::enqueue_unzip_continuation;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn dent_cfg(s: &StripInfo) -> DentParams {
    DentParams {
        k_eff: s.armor_def.along_stiffness_scale * s.thickness * 10.0,
        yield_threshold: s.armor_def.yield_threshold * s.thickness,
        hardening_slope: s.armor_def.hardening_slope,
        max_dent_ratio: s.armor_def.max_plastic_dent,
        cell_size: DEFAULT_CELL_SIZE,
    }
}

pub(crate) fn solve_buckling(
    touched: &BTreeMap<StripId, Vec<(LocalCell, [f32; 3])>>,
    topo: &ArmorTopology,
    state: &mut ArmorState,
    tuning: &ArmorTuning,
    dented: &mut BTreeSet<LocalCell>,
    events: &mut Vec<ArmorEvent>,
) {
    let q_inv = 1.0 / tuning.dent_quant_scale;
    for (&sid, entries) in touched {
        let Some(s) = topo.strip(sid).filter(|s| s.cells.len() >= 2) else {
            continue;
        };
        let ax = s.axis.index();
        let mid = 0.5 * (s.cells[0][ax] as f32 + s.cells[s.cells.len() - 1][ax] as f32);
        let (u, n) = (unit_i8_vec(s.axis.unit_vec()), unit_i8_vec(s.plate_normal));
        let (mut comp, mut crease, mut best) = (0.0_f32, entries[0].0, -1.0_f32);
        for &(cell, load) in entries {
            let f_u = dot3(load, u);
            let pos = cell[ax] as f32;
            comp += if pos < mid {
                f_u
            } else if pos > mid {
                -f_u
            } else {
                0.0
            };
            let mag = dot3(load, n).abs();
            if mag > best {
                best = mag;
                crease = cell;
            }
        }
        if comp <= 0.0 {
            continue;
        }
        let max_dent = s.cells.iter().fold(0.0_f32, |acc, &cell| {
            acc.max(f32::from(state.dent_q(cell).unsigned_abs()) * q_inv)
        });
        let d_u = s.armor_def.along_stiffness_scale * s.thickness * s.thickness * s.thickness;
        let res = check_strip_buckling(s, comp, d_u, 1.0, max_dent * DEFAULT_CELL_SIZE, tuning);
        if let Some(ev) = record_strip_buckling(res, state) {
            events.push(ev);
            // 将屈曲溢出载荷回馈至褶皱格凹陷回映，形成屈曲→永久褶皱凹陷闭环。
            if res.spillover_load.is_finite() && res.spillover_load > 0.0 {
                if let (_, Some(dev)) =
                    apply_dent_return(crease, -res.spillover_load, dent_cfg(s), state, tuning)
                {
                    dented.insert(crease);
                    events.push(dev);
                }
            }
        }
    }
}

pub(crate) fn refresh_normals(
    dented: &BTreeSet<LocalCell>,
    topo: &ArmorTopology,
    state: &mut ArmorState,
    tuning: &ArmorTuning,
) {
    if dented.is_empty() {
        return;
    }
    let mut targets = BTreeSet::new();
    for &cell in dented {
        targets.insert(cell);
        let Some(s) = topo.strip_at(cell).and_then(|id| topo.strip(id)) else {
            continue;
        };
        for ax in 0..3 {
            if s.plate_normal[ax] != 0 {
                continue;
            }
            for step in [-1_i32, 1_i32] {
                if let Some(c) = cell[ax].checked_add(step) {
                    let mut nb = cell;
                    nb[ax] = c;
                    if topo.strip_at(nb).is_some() {
                        targets.insert(nb);
                    }
                }
            }
        }
    }
    for cell in targets {
        let Some(s) = topo.strip_at(cell).and_then(|id| topo.strip(id)) else {
            continue;
        };
        let np = compute_offset_normal(cell, s.plate_normal, DEFAULT_CELL_SIZE, state, tuning);
        match state.cell_damage(cell).copied() {
            Some(mut dmg) if dmg.normal_offset != np => {
                dmg.normal_offset = np;
                state.set_cell_damage(cell, dmg);
            }
            None => {
                let b = unit_i8_vec(s.plate_normal);
                let diff = (np[0] - b[0])
                    .abs()
                    .max((np[1] - b[1]).abs())
                    .max((np[2] - b[2]).abs());
                if diff > 1e-6 {
                    state.set_cell_damage(
                        cell,
                        CellDamage {
                            dent_q: 0,
                            strain_q: 0,
                            normal_offset: np,
                        },
                    );
                }
            }
            _ => {}
        }
    }
}

pub(crate) fn solve_seams(
    loads: &BTreeMap<LocalCell, [f32; 3]>,
    he: &BTreeSet<LocalCell>,
    topo: &ArmorTopology,
    state: &mut ArmorState,
    budget: &ArmorBudgetConfig,
    tuning: &ArmorTuning,
    events: &mut Vec<ArmorEvent>,
) -> usize {
    let mut touched = BTreeSet::new();
    for &c in loads.keys() {
        touched.extend(topo.seams_touching_cell(c).iter().copied());
    }
    let mut severed = 0usize;
    for sid in touched {
        if state.is_seam_severed(sid) {
            continue;
        }
        let Some(e) = topo.seam(sid) else {
            continue;
        };
        let (Some(sa), Some(sb)) = (topo.strip(e.strip_a), topo.strip(e.strip_b)) else {
            continue;
        };
        let la = loads.get(&e.cell_a).copied().unwrap_or([0.0; 3]);
        let lb = loads.get(&e.cell_b).copied().unwrap_or([0.0; 3]);
        let load = seam_load(
            e,
            sa,
            la,
            lb,
            he.contains(&e.cell_a) || he.contains(&e.cell_b),
        );
        let across =
            0.5 * (sa.armor_def.across_toughness_scale + sb.armor_def.across_toughness_scale);
        let along = 0.5 * (sa.armor_def.along_toughness_scale + sb.armor_def.along_toughness_scale);
        let cfg = SeamStrength {
            sigma_i_c: across,
            tau_ii_c: along,
            tau_iii_c: across,
            damage_rate: 0.50,
        };
        let eta = state.seam_efficiency_override(sid).unwrap_or(e.efficiency);
        let st = seam_mode_stresses(e, load);
        // 防护：避免 eta_repair = 0.0 或 phi 溢出为 inf 时被误判为“不可损伤”。
        let ec = eta.min(1.0);
        let bad_phi = !eta.is_finite() || eta <= 0.0 || {
            let r1 = st.mode_i / (ec * cfg.sigma_i_c);
            let r2 = st.mode_ii / (ec * cfg.tau_ii_c);
            let r3 = st.mode_iii / (ec * cfg.tau_iii_c);
            !r1.is_finite()
                || !r2.is_finite()
                || !r3.is_finite()
                || !(r1 * r1 + r2 * r2 + r3 * r3).is_finite()
        };
        let stressed = st.mode_i > 0.0 || st.mode_ii > 0.0 || st.mode_iii > 0.0;
        if stressed && bad_phi {
            if severed >= budget.max_seams_severed_per_step {
                state.enqueue_unzip(sid);
                continue;
            }
            state.set_seam_damage_q(sid, tuning.damage_quant_max);
            state.mark_seam_severed(sid);
            severed += 1;
            events.push(ArmorEvent::SeamSevered { seam_id: sid });
            enqueue_unzip_continuation(topo, state, sid);
            continue;
        }
        let prev_q = state.seam_damage_q(sid);
        let Some(ev) = accumulate_seam_damage_with_strength(e, load, state, tuning, cfg) else {
            continue;
        };
        if matches!(ev, ArmorEvent::SeamSevered { .. }) {
            if severed >= budget.max_seams_severed_per_step {
                state.clear_seam_severed(sid);
                state.set_seam_damage_q(sid, prev_q);
                state.enqueue_unzip(sid);
                continue;
            }
            severed += 1;
            enqueue_unzip_continuation(topo, state, sid);
        }
        events.push(ev);
    }
    severed
}

fn seam_load(e: &SeamEdge, s: &StripInfo, la: [f32; 3], lb: [f32; 3], is_he: bool) -> SeamLoad {
    let (u, n) = (unit_i8_vec(e.axis.unit_vec()), unit_i8_vec(s.plate_normal));
    let d_ab = [
        (e.cell_b[0] - e.cell_a[0]) as f32,
        (e.cell_b[1] - e.cell_a[1]) as f32,
        (e.cell_b[2] - e.cell_a[2]) as f32,
    ];
    let delta = [lb[0] - la[0], lb[1] - la[1], lb[2] - la[2]];
    let shear_n = 0.5 * dot3(delta, n);
    let moment_u = if is_he {
        let avg_n = 0.5 * (dot3(la, n).abs() + dot3(lb, n).abs());
        (0.5 * shear_n.abs() + 0.25 * avg_n) * DEFAULT_CELL_SIZE
    } else {
        0.0
    };
    SeamLoad {
        force_v: 0.5 * dot3(delta, d_ab),
        moment_u,
        shear_u: 0.5 * dot3(delta, u),
        shear_n,
    }
}
