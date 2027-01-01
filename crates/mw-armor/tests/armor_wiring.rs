//! 载具各向异性装甲跨模块接线集成测试。
//!
//! 覆盖求解→增量→编解码→镜像状态一致性、战地维修与补丁锚点跨编解码留存、
//! `map_cells` 坐标重映射、畸形报文与非法配置拒收、跨层拓扑乱序编译确定性
//! 以及求解器边界守卫。
use mw_armor::codec::{
    decode_delta, decode_state, encode_delta, encode_state, ARMOR_CODEC_VERSION,
};
use mw_armor::delta::{apply_delta, build_delta, build_full_snapshot};
use mw_armor::repair::{repair_apply_patch, repair_hammer_dent, repair_seam_weld};
use mw_armor::shell::{ShellImpact, ShellKind};
use mw_armor::solver::{ArmorSolver, StepContext};
use mw_armor::{
    compile_topology, AnchorId, AnchorKind, ArmorBudgetConfig, ArmorError, ArmorEvent, ArmorState,
    ArmorTuning, CellDamage, CellInput, LocalCell, SeamId, StripAxis,
};
use mw_physics::{ArmorMaterialDef, MaterialId};

const DT: f32 = 1.0 / 120.0;

fn steel(cell: LocalCell, axis: StripAxis) -> CellInput {
    CellInput {
        cell,
        material: MaterialId::new("steel").expect("合法材料 ID"),
        axis,
        plate_normal: [0, 1, 0],
        thickness: 1.0,
        armor_def: ArmorMaterialDef::baseline_steel(),
    }
}

fn panel(length: usize, width: usize) -> Vec<CellInput> {
    (0..width)
        .flat_map(|z| (0..length).map(move |x| steel([x as _, 0, z as _], StripAxis::X)))
        .collect()
}

fn ctx(root_cell: LocalCell, center_of_mass: [f32; 3]) -> StepContext {
    StepContext {
        dt: DT,
        root_cell,
        center_of_mass,
    }
}

fn impact(kind: ShellKind, origin: [f32; 3], mag: f32, pen: f32, blast: f32) -> ShellImpact {
    ShellImpact {
        kind,
        ray_origin: origin,
        ray_dir: [0.0, -1.0, 0.0],
        impulse_mag: mag,
        penetration: pen,
        blast_radius: blast,
        contact_duration_s: 0.02,
    }
}

#[test]
fn solver_hit_delta_codec_mirrors_exact_state() {
    let (budget, tuning) = (ArmorBudgetConfig::default(), ArmorTuning::default());
    let topo = compile_topology(&panel(6, 3), &budget).expect("拓扑编译应成功");
    let mut auth = ArmorState::new();
    let clean_bytes = encode_state(&auth);
    assert_eq!(clean_bytes.len(), 15, "完好状态编码应仅占 15 字节头部");
    let clean_dec = decode_state(&clean_bytes, &budget).expect("完好状态应可解码");
    assert!(clean_dec.is_clean() && !clean_dec.is_active());

    let hit = impact(ShellKind::He, [2.5, 4.0, 1.5], 600.0, 0.2, 2.0);
    let c = ctx([0, 0, 0], [2.5, 0.0, 1.0]);
    let rep = ArmorSolver::step(c, &mut auth, &topo, &[hit], &budget, &tuning);
    assert!(!rep.skipped_dormant && auth.is_active() && auth.rev() > 0);
    assert!(auth.damaged_cell_count() > 0);

    let delta = build_delta(&auth);
    let dec_delta = decode_delta(&encode_delta(&delta), &budget).expect("增量应可解码");
    assert_eq!(dec_delta, delta);

    let mut mirror = ArmorState::new();
    assert!(apply_delta(&mut mirror, &dec_delta));
    assert_eq!(mirror.rev(), auth.rev());
    assert_eq!(mirror.cells(), auth.cells());
    assert_eq!(mirror.seam_damages(), auth.seam_damages());
    assert_eq!(mirror.severed_seams(), auth.severed_seams());
    assert!(!apply_delta(&mut mirror, &dec_delta), "重复 rev 应忽略");

    auth.clear_dirty();
    let empty_delta = build_delta(&auth);
    assert!(empty_delta.cells.is_empty() && empty_delta.seams.is_empty());

    let dec = decode_state(&encode_state(&auth), &budget).expect("完整状态应可解码");
    assert_eq!(dec.is_active(), auth.is_active());
    assert_eq!(dec.rev(), auth.rev());
    assert_eq!(dec.cells(), auth.cells());
    assert_eq!(dec.seam_damages(), auth.seam_damages());
    assert_eq!(dec.severed_seams(), auth.severed_seams());
    assert_eq!(dec.buckled_strips(), auth.buckled_strips());
    assert_eq!(dec.pending_unzip(), auth.pending_unzip());
}

fn cell_dmg(dent_q: i16, strain_q: u16, normal_offset: [f32; 3]) -> CellDamage {
    CellDamage {
        dent_q,
        strain_q,
        normal_offset,
    }
}

#[test]
fn repair_pipeline_syncs_via_delta_and_codec_and_persists_overrides() {
    let (budget, tuning) = (ArmorBudgetConfig::default(), ArmorTuning::default());
    let topo = compile_topology(&panel(6, 3), &budget).expect("拓扑编译应成功");
    let mut state = ArmorState::new();
    let hit = impact(ShellKind::He, [2.5, 4.0, 1.5], 650.0, 0.2, 2.0);
    let c = ctx([0, 0, 0], [2.5, 0.0, 1.0]);
    ArmorSolver::step(c, &mut state, &topo, &[hit], &budget, &tuning);
    state.clear_dirty();
    let (seam, base_eff) = (topo.seams()[0].id, topo.seams()[0].efficiency);
    state.mark_seam_severed(seam);
    state.set_seam_damage_q(seam, 1200);
    state.enqueue_unzip(seam);

    let cell = [2, 0, 1];
    state.set_cell_damage(cell, cell_dmg(-240, 320, [0.0, 0.96, 0.28]));
    assert!(repair_hammer_dent([99, 0, 99], &mut state, &tuning).is_none());
    let repaired = |target_cell, target_seam| ArmorEvent::FieldRepaired {
        target_cell,
        target_seam,
    };
    let h_ev = repair_hammer_dent(cell, &mut state, &tuning).expect("凹陷格应可整形");
    assert_eq!(h_ev, repaired(Some(cell), None));
    assert!(state.dent_q(cell).unsigned_abs() < 240);

    let w_ev = repair_seam_weld(seam, base_eff, &mut state, &tuning);
    assert_eq!(w_ev, repaired(None, Some(seam)));
    assert!(!state.is_seam_severed(seam) && state.seam_damage_q(seam) == 0);
    assert!(!state.pending_unzip().contains(&seam));

    let anchor = AnchorId(42);
    repair_apply_patch(seam, anchor, &mut state);
    state.advance_rev();

    let dec = decode_state(&encode_state(&state), &budget).expect("维修状态应可解码");
    assert_eq!(
        dec.seam_efficiency_override(seam),
        state.seam_efficiency_override(seam)
    );
    assert_eq!(dec.patch_anchor_for(seam), Some(anchor));
    assert_eq!(dec.dent_q(cell), state.dent_q(cell));

    let full = build_full_snapshot(&state);
    let dec_full = decode_delta(&encode_delta(&full), &budget).expect("全量快照应可解码");
    let mut mirror = ArmorState::new();
    assert!(apply_delta(&mut mirror, &dec_full));
    assert_eq!(
        mirror.seam_efficiency_override(seam),
        state.seam_efficiency_override(seam)
    );
    assert_eq!(mirror.patch_anchor_for(seam), Some(anchor));
    assert!(!mirror.is_seam_severed(seam));
}

#[test]
fn map_cells_remaps_damaged_entries_without_touching_seam_ids() {
    let mut state = ArmorState::new();
    let (orig, dmg) = ([1, 0, 2], cell_dmg(150, 90, [0.0, 1.0, 0.0]));
    state.set_cell_damage(orig, dmg);
    state.set_seam_damage_q(SeamId(3), 500);
    state.mark_seam_severed(SeamId(4));
    state.insert_patch_anchor(SeamId(5), AnchorId(9));
    state.advance_rev();

    let mapped = state.map_cells(|c, d| ([c[0] + 10, c[1], c[2] - 1], *d));
    assert_eq!(mapped.cell_damage(orig), None);
    assert_eq!(mapped.cell_damage([11, 0, 1]), Some(&dmg));
    assert_eq!(mapped.seam_damage_q(SeamId(3)), 500);
    assert!(mapped.is_seam_severed(SeamId(4)));
    assert_eq!(mapped.patch_anchor_for(SeamId(5)), Some(AnchorId(9)));
    assert_eq!(mapped.rev(), state.rev());
    assert!(state.cell_damage(orig).is_some());
}

#[test]
fn codec_rejects_corrupted_state_and_delta_and_invalid_budget() {
    let budget = ArmorBudgetConfig::default();
    let mut state = ArmorState::new();
    state.set_cell_damage([0, 0, 0], cell_dmg(10, 20, [0.0, 1.0, 0.0]));
    state.advance_rev();
    let (valid_s, valid_d) = (encode_state(&state), encode_delta(&build_delta(&state)));

    let mut bad_magic = valid_s.clone();
    bad_magic[0] ^= 0xff;
    let mut bad_ver = valid_s.clone();
    bad_ver[4..6].copy_from_slice(&ARMOR_CODEC_VERSION.wrapping_add(1).to_le_bytes());
    let mut bad_flag = valid_s.clone();
    bad_flag[6] |= 0b1000_0000;
    for bad in [bad_magic, bad_ver, bad_flag] {
        assert!(matches!(
            decode_state(&bad, &budget),
            Err(ArmorError::Codec(_))
        ));
    }

    let mut trailing = valid_d.clone();
    trailing.push(0xaa);
    assert!(matches!(
        decode_delta(&trailing, &budget),
        Err(ArmorError::Codec(_))
    ));
    let trunc = &valid_d[..valid_d.len() - 1];
    assert!(matches!(
        decode_delta(trunc, &budget),
        Err(ArmorError::Codec(_))
    ));

    let bad_budget = ArmorBudgetConfig {
        max_vehicle_cells: 0,
        ..budget
    };
    assert!(matches!(
        decode_state(&valid_s, &bad_budget),
        Err(ArmorError::InvalidInput(_))
    ));
}

#[test]
fn topology_input_order_determinism_and_cross_ply_wiring() {
    let (budget, tuning) = (ArmorBudgetConfig::default(), ArmorTuning::default());
    let mut cells = panel(4, 3);
    cells.extend((0..3).flat_map(|z| (0..4).map(move |x| steel([x, 1, z], StripAxis::Z))));
    let mut rev_cells = cells.clone();
    rev_cells.reverse();

    let topo_a = compile_topology(&cells, &budget).expect("正序编译应成功");
    let topo_b = compile_topology(&rev_cells, &budget).expect("逆序编译应成功");
    assert_eq!(topo_a, topo_b, "拓扑编译必须与输入顺序无关");
    assert!(topo_a
        .anchors()
        .iter()
        .any(|a| a.kind == AnchorKind::CrossPly));

    let hit = impact(ShellKind::Ap, [1.5, 5.0, 1.5], 450.0, 1.5, 0.0);
    let (mut sa, mut sb) = (ArmorState::new(), ArmorState::new());
    let c = ctx([0, 0, 0], [1.5, 0.5, 1.0]);
    let ra = ArmorSolver::step(c, &mut sa, &topo_a, &[hit], &budget, &tuning);
    let rb = ArmorSolver::step(c, &mut sb, &topo_b, &[hit], &budget, &tuning);
    assert_eq!(ra, rb);
    assert_eq!(encode_state(&sa), encode_state(&sb));
}

#[test]
fn solver_boundary_validation_and_config_guards() {
    let (budget, tuning) = (ArmorBudgetConfig::default(), ArmorTuning::default());
    let dup = [
        steel([0, 0, 0], StripAxis::X),
        steel([0, 0, 0], StripAxis::X),
    ];
    assert!(matches!(
        compile_topology(&dup, &budget),
        Err(ArmorError::DuplicateCell([0, 0, 0]))
    ));
    let tight = ArmorBudgetConfig {
        max_vehicle_cells: 2,
        ..budget
    };
    let err = compile_topology(&panel(2, 2), &tight).expect_err("超预算应拒绝");
    assert!(matches!(
        err,
        ArmorError::CellBudgetExceeded {
            actual: 4,
            limit: 2
        }
    ));
    assert!(!err.to_string().is_empty());
    let bad_lod = ArmorBudgetConfig {
        lod_full_distance: 80.0,
        lod_coarse_distance: 40.0,
        ..budget
    };
    assert!(bad_lod.validate().is_err());
    assert!(ArmorTuning {
        hop_attenuation: f32::NAN,
        ..tuning
    }
    .validate()
    .is_err());

    let topo = compile_topology(&panel(3, 2), &budget).expect("拓扑编译应成功");
    let mut state = ArmorState::new();
    let hit = impact(ShellKind::Ap, [1.5, 4.0, 0.5], 200.0, 1.0, 0.0);
    let bad_ctx = StepContext {
        dt: 0.0,
        ..ctx([0, 0, 0], [1.0, 0.0, 0.5])
    };
    let rep = ArmorSolver::step(bad_ctx, &mut state, &topo, &[hit], &budget, &tuning);
    assert!(rep.events.is_empty() && rep.detached_fragments.is_empty() && state.is_clean());
}
