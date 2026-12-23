//! 载具各向异性装甲端到端对抗集成测试（S08 / #3583）。
//!
//! 覆盖休眠跳过、AP 沿条 vs 跨缝、HE 掀板撕裂、自动 `0°/90°` 叠层止裂、
//! 屈曲溢出褶皱闭环、凹坑二次入射角变化、战地维修止裂与 `eta_repair = 0.0` 防护、
//! 闭合环断开碎片输出及 `120 Hz` 连续运行确定性。
use mw_armor::repair::{repair_apply_patch, repair_hammer_dent, repair_seam_weld};
use mw_armor::shell::{ShellImpact, ShellKind};
use mw_armor::solver::{ArmorSolver, StepContext};
use mw_armor::{
    compile_topology, AnchorId, AnchorKind, ArmorBudgetConfig, ArmorEvent, ArmorState, ArmorTuning,
    CellInput, SeamId, StripAxis,
};
use mw_physics::{ArmorMaterialDef, MaterialId};

const DT: f32 = 1.0 / 120.0;

fn steel(cell: [i32; 3], axis: StripAxis) -> CellInput {
    CellInput {
        cell,
        material: MaterialId::new("steel").expect("合法材料 ID"),
        axis,
        plate_normal: [0, 1, 0],
        thickness: 1.0,
        armor_def: ArmorMaterialDef::baseline_steel(),
    }
}

fn panel(length: i32, width: i32) -> Vec<CellInput> {
    (0..width)
        .flat_map(|z| (0..length).map(move |x| steel([x, 0, z], StripAxis::X)))
        .collect()
}

fn ctx(root: [i32; 3], com: [f32; 3]) -> StepContext {
    StepContext {
        dt: DT,
        root_cell: root,
        center_of_mass: com,
    }
}

fn ap(origin: [f32; 3], dir: [f32; 3], impulse_mag: f32, penetration: f32) -> ShellImpact {
    ShellImpact {
        kind: ShellKind::Ap,
        ray_origin: origin,
        ray_dir: dir,
        impulse_mag,
        penetration,
        blast_radius: 0.0,
        contact_duration_s: 0.01,
    }
}

fn he(origin: [f32; 3], impulse_mag: f32, blast_radius: f32) -> ShellImpact {
    ShellImpact {
        kind: ShellKind::He,
        ray_origin: origin,
        ray_dir: [0.0, -1.0, 0.0],
        impulse_mag,
        penetration: 0.2,
        blast_radius,
        contact_duration_s: 0.02,
    }
}

#[test]
fn dormant_vehicle_skips_with_zero_work() {
    let (b, t) = (ArmorBudgetConfig::default(), ArmorTuning::default());
    let topo = compile_topology(&panel(4, 2), &b).unwrap();
    let mut s = ArmorState::new();
    let r = ArmorSolver::step(ctx([0, 0, 0], [2.0, 0.5, 1.0]), &mut s, &topo, &[], &b, &t);
    assert!(r.skipped_dormant && r.events.is_empty() && r.detached_fragments.is_empty());
    assert!(s.rev() == 0 && s.is_clean() && !s.is_active());
}

#[test]
fn ap_along_strip_resists_while_across_seam_severs() {
    let (b, t) = (ArmorBudgetConfig::default(), ArmorTuning::default());
    let topo = compile_topology(&panel(6, 2), &b).unwrap();
    let c = ctx([0, 0, 0], [3.0, 0.5, 1.0]);

    let mut along = ArmorState::new();
    let shock = ShellImpact {
        kind: ShellKind::Shock,
        ray_origin: [1.5, 2.0, 0.5],
        ray_dir: [0.99, -0.14, 0.0],
        impulse_mag: 0.9,
        penetration: 0.0,
        blast_radius: 0.0,
        contact_duration_s: 0.02,
    };
    let ra = ArmorSolver::step(c, &mut along, &topo, &[shock], &b, &t);
    assert!(!ra.skipped_dormant && along.severed_seam_count() == 0);

    let mut seam = ArmorState::new();
    let hit = ap([2.5, 3.0, 0.5], [0.0, -1.0, 0.0], 6.0, 2.0);
    let rs = ArmorSolver::step(c, &mut seam, &topo, &[hit], &b, &t);
    let has_hit = rs
        .events
        .iter()
        .any(|e| matches!(e, ArmorEvent::BallisticHit { .. }));
    let has_dent = rs
        .events
        .iter()
        .any(|e| matches!(e, ArmorEvent::DentChanged { .. }));
    let has_sev = rs
        .events
        .iter()
        .any(|e| matches!(e, ArmorEvent::SeamSevered { .. }));
    assert!(has_hit && has_dent && has_sev && seam.severed_seam_count() > 0);
}

#[test]
fn he_blast_peels_and_unzips_single_layer() {
    let (b, t) = (ArmorBudgetConfig::default(), ArmorTuning::default());
    let topo = compile_topology(&panel(6, 2), &b).unwrap();
    let mut s = ArmorState::new();
    let hit = he([0.5, 3.0, 0.5], 8.0, 2.0);
    let r = ArmorSolver::step(
        ctx([0, 0, 0], [3.0, 0.5, 1.0]),
        &mut s,
        &topo,
        &[hit],
        &b,
        &t,
    );
    assert_eq!(s.severed_seam_count(), 6);
    assert!(!r.detached_fragments.is_empty());
    assert!(r
        .events
        .iter()
        .any(|e| matches!(e, ArmorEvent::FragmentDetached { .. })));
    // 后续无新断缝步骤不重复输出已分离碎片。
    let r2 = ArmorSolver::step(ctx([0, 0, 0], [3.0, 0.5, 1.0]), &mut s, &topo, &[], &b, &t);
    assert!(r2.detached_fragments.is_empty());
}

#[test]
fn cross_ply_0_90_auto_arrests_tear_and_keeps_hull_intact() {
    let (b, t) = (ArmorBudgetConfig::default(), ArmorTuning::default());
    let mut cells = panel(6, 2);
    cells.push(steel([3, 1, 0], StripAxis::Z));
    cells.push(steel([3, 1, 1], StripAxis::Z));
    let topo = compile_topology(&cells, &b).unwrap();
    assert!(topo
        .anchors()
        .iter()
        .all(|a| a.kind == AnchorKind::CrossPly));
    let mut s = ArmorState::new();
    let hit = he([0.5, 3.0, 0.5], 8.0, 1.5);
    let r = ArmorSolver::step(
        ctx([0, 0, 0], [3.0, 0.5, 1.0]),
        &mut s,
        &topo,
        &[hit],
        &b,
        &t,
    );
    assert!(r
        .events
        .iter()
        .any(|e| matches!(e, ArmorEvent::CrackArrested { .. })));
    assert!(s.severed_seam_count() < 6 && r.detached_fragments.is_empty());
}

#[test]
fn buckling_spillover_writes_permanent_crease_dent() {
    let (b, t) = (ArmorBudgetConfig::default(), ArmorTuning::default());
    let cells: Vec<CellInput> = (0..8).map(|x| steel([x, 0, 0], StripAxis::X)).collect();
    let topo = compile_topology(&cells, &b).unwrap();
    let mut s = ArmorState::new();
    let (dx, dy) = (0.9_f32, -(1.0 - 0.81_f32).sqrt());
    let hit = ap(
        [0.5 - dx * 2.0, 1.0 - dy * 2.0, 0.5],
        [dx, dy, 0.0],
        5.0,
        0.5,
    );
    let r = ArmorSolver::step(
        ctx([4, 0, 0], [4.0, 0.5, 0.5]),
        &mut s,
        &topo,
        &[hit],
        &b,
        &t,
    );
    assert!(r
        .events
        .iter()
        .any(|e| matches!(e, ArmorEvent::StripBuckled { .. })));
    assert!(r
        .events
        .iter()
        .any(|e| matches!(e, ArmorEvent::DentChanged { .. })));
    assert!(s.damaged_cell_count() > 0);
}

#[test]
fn dent_crater_changes_secondary_shot_ricochet() {
    let (b, t) = (ArmorBudgetConfig::default(), ArmorTuning::default());
    let topo = compile_topology(&panel(5, 3), &b).unwrap();
    let c = ctx([0, 0, 0], [2.5, 0.5, 1.5]);
    let dy = -0.22_f32;
    let dx = (1.0 - dy * dy).sqrt();
    let glancing = ap(
        [3.5 - dx * 2.0, 1.0 - dy * 2.0, 1.5],
        [dx, dy, 0.0],
        2.0,
        3.0,
    );

    let mut intact = ArmorState::new();
    let ri = ArmorSolver::step(c, &mut intact, &topo, &[glancing], &b, &t);
    assert!(matches!(
        ri.events[0],
        ArmorEvent::BallisticHit { ricochet: true, .. }
    ));

    let mut dented = ArmorState::new();
    let crater = ap([2.5, 3.0, 1.5], [0.0, -1.0, 0.0], 10.0, 1.5);
    let _ = ArmorSolver::step(c, &mut dented, &topo, &[crater], &b, &t);
    assert!(dented.normal_offset([3, 0, 1]).is_some());

    let rs = ArmorSolver::step(c, &mut dented, &topo, &[glancing], &b, &t);
    assert!(matches!(
        rs.events[0],
        ArmorEvent::BallisticHit {
            cell: [3, 0, 1],
            ricochet: false,
            penetrated: true,
            ..
        }
    ));
}

#[test]
fn field_repair_arrests_tear_and_guards_zero_efficiency() {
    let (b, t) = (ArmorBudgetConfig::default(), ArmorTuning::default());
    let topo = compile_topology(&panel(5, 2), &b).unwrap();
    let c = ctx([0, 0, 0], [2.5, 0.5, 1.0]);
    let mut s = ArmorState::new();
    let _ = repair_apply_patch(SeamId(2), AnchorId(7), &mut s);
    s.enqueue_unzip(SeamId(0));
    let r = ArmorSolver::step(c, &mut s, &topo, &[], &b, &t);
    assert!(r.events.iter().any(|e| matches!(
        e,
        ArmorEvent::CrackArrested {
            seam_id: SeamId(2),
            ..
        }
    )));
    assert!(!s.is_seam_severed(SeamId(2)));

    // rev-3656 防护：eta_repair = 0.0 的焊缝受力时不得变成“不可损伤”。
    let _ = repair_seam_weld(SeamId(0), 0.0, &mut s, &t);
    let hit = ap([0.5, 3.0, 0.5], [0.0, -1.0, 0.0], 2.0, 1.0);
    let _ = ArmorSolver::step(c, &mut s, &topo, &[hit], &b, &t);
    assert!(s.is_seam_severed(SeamId(0)));

    let before = s.dent_q([0, 0, 0]).unsigned_abs();
    assert!(before > 0 && repair_hammer_dent([0, 0, 0], &mut s, &t).is_some());
    assert!(s.dent_q([0, 0, 0]).unsigned_abs() < before);
}

#[test]
fn deterministic_120hz_replay_matches_field_by_field() {
    let b = ArmorBudgetConfig {
        max_seams_severed_per_step: 2,
        ..Default::default()
    };
    let t = ArmorTuning::default();
    let mut cells = panel(8, 3);
    cells.push(steel([5, 1, 0], StripAxis::Z));
    cells.push(steel([5, 1, 1], StripAxis::Z));
    let topo = compile_topology(&cells, &b).unwrap();
    let c = ctx([0, 0, 0], [4.0, 0.5, 1.5]);
    let run = || {
        let (mut s, mut reps) = (ArmorState::new(), Vec::new());
        for tick in 0..40 {
            let hits = match tick {
                0 => vec![ap([1.5, 3.0, 0.5], [0.0, -1.0, 0.0], 6.0, 2.0)],
                5 => vec![he([2.5, 3.0, 1.5], 7.0, 1.5)],
                10 => {
                    let _ = repair_hammer_dent([1, 0, 0], &mut s, &t);
                    vec![]
                }
                _ => vec![],
            };
            reps.push(ArmorSolver::step(c, &mut s, &topo, &hits, &b, &t));
        }
        (s, reps)
    };
    assert_eq!(run(), run());
}
