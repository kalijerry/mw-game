//! 载具局部弹道命中、斜置等效厚度、跳弹/穿透/层裂与载荷分解集成测试（S06 / #3581）。
use mw_armor::ballistics::resolve_ballistic_hit;
use mw_armor::shell::{
    clamp_contact_duration, decompose_impulse, ImpulseBasis, ShellImpact, ShellKind,
};
use mw_armor::{
    compile_topology, ArmorBudgetConfig, ArmorState, ArmorTuning, CellDamage, CellInput, StripAxis,
};
use mw_physics::{ArmorMaterialDef, MaterialId};

fn flat_deck(width: i32, length: i32, thickness: f32, def: ArmorMaterialDef) -> Vec<CellInput> {
    let mat = MaterialId::new("steel").expect("合法材料 ID");
    let mut out = Vec::new();
    for z in 0..length {
        for x in 0..width {
            out.push(CellInput {
                cell: [x, 0, z],
                material: mat.clone(),
                axis: StripAxis::X,
                plate_normal: [0, 1, 0],
                thickness,
                armor_def: def,
            });
        }
    }
    out
}

fn ap_shot(origin: [f32; 3], dir: [f32; 3], impulse_mag: f32, pen: f32) -> ShellImpact {
    ShellImpact {
        kind: ShellKind::Ap,
        ray_origin: origin,
        ray_dir: dir,
        impulse_mag,
        penetration: pen,
        blast_radius: 0.0,
        contact_duration_s: 0.01,
    }
}

fn err3(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0])
        .abs()
        .max((a[1] - b[1]).abs())
        .max((a[2] - b[2]).abs())
}

#[test]
fn oblique_60_deg_doubles_effective_thickness() {
    let tuning = ArmorTuning::default();
    let def = ArmorMaterialDef::baseline_steel();
    let topo = compile_topology(&flat_deck(3, 3, 1.5, def), &ArmorBudgetConfig::default()).unwrap();
    let state = ArmorState::new();
    let sin60 = (3.0_f32).sqrt() * 0.5;
    let impact = ap_shot([1.5 - sin60 * 3.0, 2.5, 1.5], [sin60, -0.5, 0.0], 20.0, 2.5);
    let hit = resolve_ballistic_hit(&impact, [1.5, 0.5, 1.5], &topo, &state, &tuning).unwrap();
    assert_eq!(hit.cell, [1, 0, 1]);
    assert!((hit.incidence_cos - 0.5).abs() < 1e-5);
    assert!((hit.effective_thickness - 3.0).abs() < 1e-5);
    assert!(!hit.ricochet && !hit.penetrated);
    assert_eq!(hit.loads.len(), 1);
    let load = hit.loads[0];
    assert!(err3(load.at_local, hit.at_local) < 1e-5);
    assert!((load.impulse_n + 10.0).abs() < 1e-4);
    assert!((load.impulse_u - 20.0 * sin60).abs() < 1e-4);
    assert!(load.impulse_v.abs() < 1e-5);
}

#[test]
fn dent_offset_normal_changes_ricochet_and_penetration() {
    let tuning = ArmorTuning::default();
    let def = ArmorMaterialDef::baseline_steel();
    let topo = compile_topology(&flat_deck(3, 3, 1.0, def), &ArmorBudgetConfig::default()).unwrap();
    let dir_y = -0.20_f32;
    let dir_x = (1.0 - dir_y * dir_y).sqrt();
    let impact = ap_shot(
        [1.5 - dir_x * 2.0, 1.0 - dir_y * 2.0, 1.5],
        [dir_x, dir_y, 0.0],
        10.0,
        2.0,
    );

    let intact_state = ArmorState::new();
    let intact =
        resolve_ballistic_hit(&impact, [1.5, 0.5, 1.5], &topo, &intact_state, &tuning).unwrap();
    assert!(intact.ricochet && !intact.penetrated && !intact.spalled);
    assert!((intact.incidence_cos - 0.20).abs() < 1e-5);
    assert!(intact.loads[0].impulse_n < 0.0);

    let mut dented_state = ArmorState::new();
    dented_state.set_cell_damage(
        [1, 0, 1],
        CellDamage {
            dent_q: -250,
            strain_q: 250,
            normal_offset: [-0.8, 0.6, 0.0],
        },
    );
    let dented =
        resolve_ballistic_hit(&impact, [1.5, 0.5, 1.5], &topo, &dented_state, &tuning).unwrap();
    assert!(!dented.ricochet && dented.penetrated && dented.spalled);
    assert!(dented.incidence_cos > def.ricochet_cos_threshold);
    assert!(dented.effective_thickness < intact.effective_thickness);
}

#[test]
fn angular_impulse_and_torque_right_handed_and_duration_clamped() {
    let tuning = ArmorTuning::default();
    let basis = ImpulseBasis {
        cell: [2, 0, 0],
        at_local: [2.0, 1.0, 3.0],
        center_of_mass: [0.0, 1.0, 0.0],
        axis: StripAxis::X,
        normal: [0, 1, 0],
    };
    let tau = 0.02;
    let load = decompose_impulse(basis, [4.0, -6.0, 2.0], tau, &tuning);
    assert!((load.impulse_u - 4.0).abs() < 1e-5);
    assert!((load.impulse_v + 2.0).abs() < 1e-5);
    assert!((load.impulse_n + 6.0).abs() < 1e-5);
    assert!(err3(load.angular_impulse, [18.0, 8.0, -12.0]) < 1e-5);
    assert!(err3(load.force_local, [200.0, -300.0, 100.0]) < 1e-4);
    assert!(err3(load.torque_local, [900.0, 400.0, -600.0]) < 1e-3);
    let m_from_l = load.angular_impulse.map(|c| c / tau);
    assert!(err3(load.torque_local, m_from_l) < 1e-4);

    assert!((clamp_contact_duration(0.0, &tuning) - tuning.min_contact_duration_s).abs() < 1e-7);
    assert!(
        (clamp_contact_duration(f32::NAN, &tuning) - tuning.min_contact_duration_s).abs() < 1e-7
    );
    assert!((clamp_contact_duration(10.0, &tuning) - tuning.max_contact_duration_s).abs() < 1e-7);
    assert!(
        (clamp_contact_duration(f32::INFINITY, &tuning) - tuning.max_contact_duration_s).abs()
            < 1e-7
    );
}

#[test]
fn three_threat_kinds_decompose_as_specified() {
    let tuning = ArmorTuning::default();
    let def = ArmorMaterialDef::baseline_steel();
    let topo = compile_topology(&flat_deck(5, 5, 1.0, def), &ArmorBudgetConfig::default()).unwrap();
    let state = ArmorState::new();
    let com = [2.5, 0.5, 2.5];

    let ap = ap_shot([0.5, 3.0, 2.5], [0.6, -0.8, 0.0], 25.0, 0.5);
    let ap_hit = resolve_ballistic_hit(&ap, com, &topo, &state, &tuning).unwrap();
    assert_eq!(ap_hit.loads.len(), 1);
    assert!((ap_hit.loads[0].impulse_n + 20.0).abs() < 1e-4);
    assert!((ap_hit.loads[0].impulse_u - 15.0).abs() < 1e-4);
    assert!(ap_hit.loads[0].impulse_v.abs() < 1e-5);

    let he = ShellImpact {
        kind: ShellKind::He,
        ray_origin: [2.5, 3.0, 2.5],
        ray_dir: [0.0, -1.0, 0.0],
        impulse_mag: 40.0,
        penetration: 0.2,
        blast_radius: 2.5,
        contact_duration_s: 0.02,
    };
    let he_hit = resolve_ballistic_hit(&he, com, &topo, &state, &tuning).unwrap();
    assert!(!he_hit.ricochet && he_hit.loads.len() > 1);
    let total_mag: f32 = he_hit
        .loads
        .iter()
        .map(|l| {
            assert!(l.impulse_u.abs() < 1e-5 && l.impulse_v.abs() < 1e-5 && l.impulse_n < 0.0);
            l.impulse_n.abs()
        })
        .sum();
    assert!((total_mag - 40.0).abs() < 1e-4);

    let shock = ShellImpact {
        kind: ShellKind::Shock,
        ray_origin: [2.5, 2.0, 2.5],
        ray_dir: [0.8, -0.6, 0.0],
        impulse_mag: 15.0,
        penetration: 0.0,
        blast_radius: 0.0,
        contact_duration_s: 0.03,
    };
    let s_hit = resolve_ballistic_hit(&shock, com, &topo, &state, &tuning).unwrap();
    assert!(!s_hit.ricochet && !s_hit.penetrated && !s_hit.spalled && s_hit.loads.len() == 1);
    assert!(
        s_hit.loads[0].impulse_n.abs() < 1e-5 && (s_hit.loads[0].impulse_u - 15.0).abs() < 1e-4
    );

    let perp_hit = resolve_ballistic_hit(
        &ShellImpact {
            ray_dir: [0.0, -1.0, 0.0],
            ..shock
        },
        com,
        &topo,
        &state,
        &tuning,
    )
    .unwrap();
    assert!(perp_hit.loads[0].impulse_n.abs() < 1e-5);
    assert!((perp_hit.loads[0].impulse_u - 15.0).abs() < 1e-4);
}

#[test]
fn spall_miss_backface_and_invalid_inputs() {
    let tuning = ArmorTuning::default();
    let no_spall = ArmorMaterialDef {
        spall_factor: 0.0,
        ..ArmorMaterialDef::baseline_steel()
    };
    let topo = compile_topology(
        &flat_deck(2, 2, 1.0, no_spall),
        &ArmorBudgetConfig::default(),
    )
    .unwrap();
    let state = ArmorState::new();
    let back = ap_shot([0.5, -2.0, 0.5], [0.0, 1.0, 0.0], 30.0, 2.0);
    let out = resolve_ballistic_hit(&back, [1.0, 0.5, 1.0], &topo, &state, &tuning).unwrap();
    assert!(out.penetrated && !out.spalled && out.loads[0].impulse_n > 0.0);
    assert!(err3(out.hit_normal, [0.0, -1.0, 0.0]) < 1e-5);
    assert_eq!(
        out,
        resolve_ballistic_hit(&back, [1.0, 0.5, 1.0], &topo, &state, &tuning).unwrap()
    );

    let bad_cases = [
        ShellImpact {
            ray_origin: [10.0, 5.0, 10.0],
            ..back
        },
        ShellImpact {
            ray_dir: [0.0; 3],
            ..back
        },
        ShellImpact {
            impulse_mag: -1.0,
            ..back
        },
        ShellImpact {
            penetration: f32::NAN,
            ..back
        },
    ];
    for bad in bad_cases {
        assert!(resolve_ballistic_hit(&bad, [1.0, 0.5, 1.0], &topo, &state, &tuning).is_none());
    }
    let empty = compile_topology(&[], &ArmorBudgetConfig::default()).unwrap();
    assert!(resolve_ballistic_hit(&back, [0.0; 3], &empty, &state, &tuning).is_none());
}
