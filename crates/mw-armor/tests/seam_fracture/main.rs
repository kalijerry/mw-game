//! 载具各向异性装甲混合模式接缝断裂、拉链撕裂、自动止裂、拆分与维修测试。
use mw_armor::{
    compile_topology,
    fracture::find_detached_fragments,
    repair::{repair_apply_patch, repair_hammer_dent, repair_seam_weld},
    seam::{accumulate_seam_damage, seam_failure_index, seam_mode_stresses, SeamLoad},
    unzip::{enqueue_unzip_continuation, step_unzip_queue},
    AnchorId, AnchorKind, ArmorBudgetConfig, ArmorEvent, ArmorState, ArmorTuning, CellDamage,
    CellInput, SeamId, StripAxis,
};
use mw_physics::{ArmorMaterialDef, MaterialId};
mod detached_fragment_detection_handles_loops_anchors_and_budget_ops;

fn cell_of(cell: [i32; 3], axis: StripAxis, plate_normal: [i8; 3]) -> CellInput {
    CellInput {
        cell,
        material: MaterialId::new("steel").expect("合法材料 ID"),
        axis,
        plate_normal,
        thickness: 1.0,
        armor_def: ArmorMaterialDef::baseline_steel(),
    }
}

fn panel(length: i32) -> Vec<CellInput> {
    (0..length)
        .flat_map(|x| {
            [
                cell_of([x, 0, 0], StripAxis::X, [0, 1, 0]),
                cell_of([x, 0, 1], StripAxis::X, [0, 1, 0]),
            ]
        })
        .collect()
}

fn load_v(force_v: f32) -> SeamLoad {
    SeamLoad {
        force_v,
        ..SeamLoad::default()
    }
}

fn has_arrest(events: &[ArmorEvent], id: SeamId) -> bool {
    events
        .iter()
        .any(|ev| matches!(ev, ArmorEvent::CrackArrested { seam_id, .. } if *seam_id == id))
}

#[test]
fn pure_compression_does_not_drive_mode_i_opening() {
    let topo = compile_topology(&panel(2), &ArmorBudgetConfig::default()).unwrap();
    let edge = &topo.seams()[0];
    let comp = load_v(-50.0);
    let s = seam_mode_stresses(edge, comp);
    assert_eq!((s.mode_i, s.mode_ii, s.mode_iii), (0.0, 0.0, 0.0));
    assert_eq!(seam_failure_index(edge, comp, edge.efficiency), 0.0);

    let (mut state, tuning) = (ArmorState::new(), ArmorTuning::default());
    assert_eq!(
        accumulate_seam_damage(edge, comp, &mut state, &tuning),
        None
    );
    assert!(!state.is_seam_severed(edge.id) && state.seam_damage_q(edge.id) == 0);

    // 受压叠加剥离弯矩时，仅弯矩项 6*|M_u|/(l_s * t^2) 贡献 Mode I 应力
    let peel = SeamLoad {
        force_v: -10.0,
        moment_u: 0.5,
        ..SeamLoad::default()
    };
    assert!((seam_mode_stresses(edge, peel).mode_i - 3.0).abs() < 1e-6);
    assert!(seam_failure_index(edge, peel, edge.efficiency) > tuning.seam_damage_threshold);

    // 非有限载荷不污染状态
    let nan = load_v(f32::NAN);
    assert_eq!(seam_failure_index(edge, nan, edge.efficiency), 0.0);
    assert_eq!(accumulate_seam_damage(edge, nan, &mut state, &tuning), None);
}

#[test]
fn mixed_mode_damage_is_irreversible_and_severs_seam() {
    let topo = compile_topology(&panel(1), &ArmorBudgetConfig::default()).unwrap();
    let edge = &topo.seams()[0];
    let (mut state, tuning) = (ArmorState::new(), ArmorTuning::default());
    let load = SeamLoad {
        force_v: 1.0,
        moment_u: 0.0,
        shear_u: 0.5,
        shear_n: 0.5,
    };
    let Some(ArmorEvent::SeamDamaged { seam_id, damage_q }) =
        accumulate_seam_damage(edge, load, &mut state, &tuning)
    else {
        panic!("期望 SeamDamaged");
    };
    assert_eq!(seam_id, edge.id);
    assert!(damage_q > 0 && damage_q < tuning.damage_quant_max);
    assert_eq!(
        accumulate_seam_damage(edge, load_v(0.1), &mut state, &tuning),
        None
    );
    assert_eq!(state.seam_damage_q(edge.id), damage_q);

    let heavy = load_v(3.0);
    let severed = Some(ArmorEvent::SeamSevered { seam_id: edge.id });
    assert_eq!(
        accumulate_seam_damage(edge, heavy, &mut state, &tuning),
        severed
    );
    assert!(state.is_seam_severed(edge.id));
    assert_eq!(
        accumulate_seam_damage(edge, heavy, &mut state, &tuning),
        None
    );
}

#[test]
fn unzip_tears_single_layer_and_arrests_at_anchors() {
    let budget = ArmorBudgetConfig::default();
    let single = compile_topology(&panel(4), &budget).unwrap();
    let mut s_state = ArmorState::new();
    s_state.enqueue_unzip(SeamId(0));
    let s_events = step_unzip_queue(&single, &mut s_state, &budget);
    assert_eq!((s_state.severed_seam_count(), s_events.len()), (4, 4));
    assert!(s_state.pending_unzip().is_empty());

    // 正交 90° 叠层（无专用肋骨）在 CrossPlyAnchor 处自动止裂
    let mut cross_cells = panel(4);
    cross_cells.push(cell_of([2, 1, 0], StripAxis::Z, [0, 1, 0]));
    cross_cells.push(cell_of([2, 1, 1], StripAxis::Z, [0, 1, 0]));
    let cross = compile_topology(&cross_cells, &budget).unwrap();
    assert!(cross
        .anchors()
        .iter()
        .all(|a| a.kind == AnchorKind::CrossPly));
    assert!(cross.seam(SeamId(2)).unwrap().is_arrested);
    let mut c_state = ArmorState::new();
    c_state.enqueue_unzip(SeamId(0));
    let c_events = step_unzip_queue(&cross, &mut c_state, &budget);
    assert_eq!(c_state.severed_seam_count(), 2);
    assert!(!c_state.is_seam_severed(SeamId(2)) && !c_state.is_seam_severed(SeamId(3)));
    assert!(has_arrest(&c_events, SeamId(2)));

    // 相交板材（法线正交）同样自动止裂
    let mut inter_cells = panel(4);
    inter_cells.push(cell_of([2, -1, 0], StripAxis::Z, [1, 0, 0]));
    let inter = compile_topology(&inter_cells, &budget).unwrap();
    assert!(inter
        .anchors()
        .iter()
        .any(|a| a.kind == AnchorKind::IntersectingPlate));
    let mut i_state = ArmorState::new();
    i_state.enqueue_unzip(SeamId(0));
    let i_events = step_unzip_queue(&inter, &mut i_state, &budget);
    assert_eq!(i_state.severed_seam_count(), 2);
    assert!(has_arrest(&i_events, SeamId(2)));
}

#[test]
fn unzip_respects_per_step_budget_and_defers_deterministically() {
    let topo = compile_topology(&panel(6), &ArmorBudgetConfig::default()).unwrap();
    let zero_b = ArmorBudgetConfig {
        max_seams_severed_per_step: 0,
        ..ArmorBudgetConfig::default()
    };
    let budget = ArmorBudgetConfig {
        max_seams_severed_per_step: 2,
        ..ArmorBudgetConfig::default()
    };
    let mut state = ArmorState::new();
    state.enqueue_unzip(SeamId(0));
    assert!(step_unzip_queue(&topo, &mut state, &zero_b).is_empty());
    assert_eq!(state.pending_unzip(), &[SeamId(0)]);

    let s1 = step_unzip_queue(&topo, &mut state, &budget);
    assert_eq!((s1.len(), state.pending_unzip()), (2, &[SeamId(2)][..]));
    let s2 = step_unzip_queue(&topo, &mut state, &budget);
    assert_eq!((s2.len(), state.pending_unzip()), (2, &[SeamId(4)][..]));
    let s3 = step_unzip_queue(&topo, &mut state, &budget);
    assert_eq!((s3.len(), state.pending_unzip().is_empty()), (2, true));

    let mut replay = ArmorState::new();
    replay.enqueue_unzip(SeamId(0));
    assert_eq!(step_unzip_queue(&topo, &mut replay, &budget), s1);
    assert_eq!(step_unzip_queue(&topo, &mut replay, &budget), s2);
    assert_eq!(step_unzip_queue(&topo, &mut replay, &budget), s3);
}
