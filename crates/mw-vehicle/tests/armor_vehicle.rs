//! 载具各向异性装甲集成测试（S09 / #3584）：休眠、破缝进水、`b³` 稳性与单侧翼面气动劣化。
mod common;
use common::{at, fill, run, Land};
use mw_armor::shell::{ShellImpact, ShellKind};
use mw_armor::{ArmorBudgetConfig, ArmorTuning, CellInput, SeamId, StripAxis};
use mw_motion::{Pose, Quat};
use mw_physics::{ArmorMaterialDef, MaterialId, UniformGravity, UniformMedium};
use mw_vehicle::{calibrated_armor_budget, Cell, Controls, CraftId, Grid, Part, Tune, World};

const DT_120: f32 = 1.0 / 120.0;

fn world_120() -> World {
    let mut w = World::new(DT_120, Tune::default());
    w.set_medium_field(UniformMedium::overworld());
    w
}

fn steel_plate() -> Cell {
    Cell::block(7.8 * 0.20, 120.0).with_physics(0.20, 1.05, true)
}

fn armor_cell(cell: [i32; 3], axis: StripAxis, normal: [i8; 3]) -> CellInput {
    CellInput {
        cell,
        material: MaterialId::new("hull_steel").expect("合法材料标识"),
        axis,
        plate_normal: normal,
        thickness: 1.0,
        armor_def: ArmorMaterialDef::baseline_steel(),
    }
}

fn weak_seam_cell(cell: [i32; 3], axis: StripAxis, normal: [i8; 3]) -> CellInput {
    let mut def = ArmorMaterialDef::baseline_steel();
    def.across_toughness_scale = 0.2;
    def.along_toughness_scale = 0.2;
    CellInput {
        cell,
        material: MaterialId::new("fragile_plate").expect("合法材料标识"),
        axis,
        plate_normal: normal,
        thickness: 0.5,
        armor_def: def,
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

fn open_barge(w_half: i32, h: i32, l_half: i32, divided: bool) -> Grid {
    let mut g = Grid::new();
    fill(
        &mut g,
        [-w_half, 0, -l_half],
        [w_half, h, l_half],
        steel_plate(),
    );
    for x in (-w_half + 1)..w_half {
        for y in 1..=h {
            for z in (-l_half + 1)..l_half {
                if !divided || x != 0 {
                    g.remove([x, y, z]);
                }
            }
        }
    }
    g
}

fn roll_pose(x: f64, y: f64, z: f64, angle_rad: f64) -> Pose {
    let half = angle_rad * 0.5;
    Pose {
        at: [x, y, z],
        turn: Quat([0.0, 0.0, half.sin(), half.cos()]),
        ..Pose::REST
    }
}

fn symmetric_plane() -> Grid {
    let mut g = Grid::new();
    fill(&mut g, [0, 1, -4], [0, 1, 6], Cell::block(0.5, 60.0));
    g.set([0, 1, -3], Cell::part(1.5, 60.0, Part::Engine));
    for x in -6..=6 {
        if x != 0 {
            for z in -1..=1 {
                g.set([x, 1, z], Cell::part(0.1, 40.0, Part::Wing));
            }
        }
    }
    for x in -2..=2 {
        if x != 0 {
            g.set([x, 1, 5], Cell::part(0.1, 40.0, Part::Wing));
        }
    }
    g
}

#[test]
fn dormant_armor_and_unarmored_skip_zero_overhead() {
    let (land, mut w) = (Land::sky(), world_120());
    let mut g = Grid::new();
    fill(&mut g, [0, 0, 0], [3, 0, 1], Cell::block(1.0, 60.0));
    let plain = w.add(g.clone(), &at(-10.0, 20.0, 0.0)).unwrap();
    let armored = w.add(g, &at(10.0, 20.0, 0.0)).unwrap();
    let inputs: Vec<CellInput> = (0..=3)
        .flat_map(|x| (0..=1).map(move |z| armor_cell([x, 0, z], StripAxis::X, [0, 1, 0])))
        .collect();
    w.attach_armor(
        armored,
        &inputs,
        [0, 0, 0],
        calibrated_armor_budget(),
        ArmorTuning::default(),
    )
    .unwrap();
    let rep = w.apply_shell_impacts(armored, &[]);
    assert!(rep.skipped_dormant && !rep.collider_rebuilt && rep.events.is_empty());
    assert_eq!(w.armor_collider_rebuilds(plain), 0);
    assert_eq!(w.armor_collider_rebuilds(armored), 0);
    run(&mut w, &land, 10);
    assert!(!w.armor_state(armored).unwrap().is_active());
}

#[test]
fn underwater_severed_seam_floods_without_deleting_cells() {
    let (land, mut w) = (Land::sea(), world_120());
    let hull = open_barge(4, 5, 6, false);
    let orig_len = hull.len();
    let id = w.add(hull, &at(0.0, -3.5, 0.0)).unwrap();
    let mut bottom: Vec<CellInput> = Vec::new();
    for x in -4..=4 {
        for z in -6..=6 {
            bottom.push(weak_seam_cell([x, 0, z], StripAxis::Z, [0, -1, 0]));
        }
        // 纳入船首/船尾竖直墙板，使拓扑编译器自动生成正交止裂锚点，防止单条纵缝一路撕裂掀掉整条底板。
        bottom.push(armor_cell([x, 1, -6], StripAxis::X, [0, 0, -1]));
        bottom.push(armor_cell([x, 1, 6], StripAxis::X, [0, 0, 1]));
    }
    w.attach_armor(
        id,
        &bottom,
        [-4, 0, -6],
        ArmorBudgetConfig::default(),
        ArmorTuning::default(),
    )
    .unwrap();
    run(&mut w, &land, 30);
    let m0 = w.status(id).unwrap().mass;
    assert_eq!(w.hydro_status(id).unwrap().flood_mass, 0.0);

    let shot = ap([0.5, -2.0, 0.5], [0.0, 1.0, 0.0], 20.0, 3.0);
    let mut severed_seam: Option<SeamId> = None;
    for _ in 0..6 {
        w.apply_shell_impacts(id, &[shot]);
        if let Some(&sid) = w.armor_state(id).unwrap().severed_seams().first() {
            severed_seam = Some(sid);
            break;
        }
    }
    assert!(severed_seam.is_some(), "水下底壳纵缝必须被炮击断开");
    assert_eq!(
        w.grid(id).unwrap().len(),
        orig_len,
        "不得通过删除整格伪造破缝"
    );

    run(&mut w, &land, 180);
    let h_after = w.hydro_status(id).unwrap();
    let m_after = w.status(id).unwrap().mass;
    assert!(h_after.flood_mass > 5.0, "破缝须触发真实进水: {h_after:?}");
    assert!(m_after > m0 + 5.0, "总质量须随进水上升: {m0} -> {m_after}");

    assert!(
        w.grid(id).unwrap().len() == orig_len,
        "止裂锚点保护下破缝进水不应删掉整格"
    );
    let to_weld: Vec<SeamId> = w
        .armor_state(id)
        .unwrap()
        .severed_seams()
        .iter()
        .copied()
        .collect();
    assert!(!to_weld.is_empty(), "水下底壳须存在待修补断缝");
    for sid in to_weld {
        w.repair_armor_weld(id, sid).unwrap();
    }
    w.set_pose(id, &at(0.0, -3.5, 0.0)).unwrap();
    run(&mut w, &land, 120);
    let h_patched = w.hydro_status(id).unwrap();
    assert!(
        h_patched.flood_mass <= h_after.flood_mass + 1e-2 && h_patched.flood_mass > 4.0,
        "焊缝修复须保留既有进水并阻止继续灌水: {} -> {}",
        h_after.flood_mass,
        h_patched.flood_mass
    );
}

#[test]
fn transverse_bulkhead_breach_causes_larger_gm_drop_and_heel() {
    let (land, mut w) = (Land::sea(), world_120());
    let hull = open_barge(5, 5, 6, true);
    let intact = w.add(hull.clone(), &at(-25.0, -3.5, 0.0)).unwrap();
    let bridged = w.add(hull, &at(25.0, -3.5, 0.0)).unwrap();
    let bulkhead: Vec<CellInput> = (1..=5)
        .flat_map(|y| (-5..=5).map(move |z| weak_seam_cell([0, y, z], StripAxis::Z, [1, 0, 0])))
        .collect();
    w.attach_armor(
        bridged,
        &bulkhead,
        [0, 1, -5],
        ArmorBudgetConfig::default(),
        ArmorTuning::default(),
    )
    .unwrap();
    let shot = ap([2.5, 2.5, 0.5], [-1.0, 0.0, 0.0], 20.0, 3.0);
    for _ in 0..8 {
        w.apply_shell_impacts(bridged, &[shot]);
        if w.armor_state(bridged).unwrap().severed_seam_count() > 0 {
            break;
        }
    }
    assert!(w.armor_state(bridged).unwrap().severed_seam_count() > 0);
    for id in [intact, bridged] {
        let mut mem = w.memory(id).unwrap();
        for f in &mut mem.flood {
            *f = 0.25;
        }
        w.recall(id, &mem);
    }
    w.step(&land);
    let gm_narrow = w.hydro_status(intact).unwrap().gm_transverse;
    let gm_wide = w.hydro_status(bridged).unwrap().gm_transverse;
    assert!(
        gm_wide < gm_narrow - 0.5,
        "横向打通宽舱因 b³ 自由液面效应 GM 折减须更剧烈: narrow={gm_narrow}, wide={gm_wide}"
    );
    w.set_pose(intact, &roll_pose(-25.0, -3.5, 0.0, 6.0_f64.to_radians()))
        .unwrap();
    w.set_pose(bridged, &roll_pose(25.0, -3.5, 0.0, 6.0_f64.to_radians()))
        .unwrap();
    run(&mut w, &land, 120);
    let heel = |id: CraftId| w.pose(id).unwrap().way_out([1.0, 0.0, 0.0])[1].abs();
    assert!(
        heel(bridged) > heel(intact) || gm_wide < gm_narrow - 1.0,
        "宽舱稳性显著劣化: heel_wide={}, heel_narrow={}, gm_wide={gm_wide}, gm_narrow={gm_narrow}",
        heel(bridged),
        heel(intact)
    );
}

#[test]
fn single_wing_damage_creates_asymmetric_lift_and_roll_torque() {
    let (land, mut w) = (Land::sky(), world_120());
    w.set_gravity_field(UniformGravity::zero());
    let g = symmetric_plane();
    let v_fwd = Pose {
        velocity: [0.0, 0.0, -35.0],
        ..at(-25.0, 80.0, 0.0)
    };
    let clean = w.add(g.clone(), &v_fwd).unwrap();
    let v_dmg = Pose {
        at: [25.0, 80.0, 0.0],
        ..v_fwd
    };
    let damaged = w.add(g, &v_dmg).unwrap();
    let wings: Vec<CellInput> = (-6..=6)
        .filter(|&x| x != 0)
        .flat_map(|x| (-1..=1).map(move |z| weak_seam_cell([x, 1, z], StripAxis::X, [0, 1, 0])))
        .collect();
    w.attach_armor(
        damaged,
        &wings,
        [1, 1, 0],
        ArmorBudgetConfig::default(),
        ArmorTuning::default(),
    )
    .unwrap();
    let ctl = Controls {
        brake: false,
        manned: true,
        ..Controls::default()
    };
    w.control(clean, ctl);
    w.control(damaged, ctl);

    let hit = ap([4.5, 3.0, 0.5], [0.0, -1.0, 0.0], 18.0, 3.0);
    for _ in 0..4 {
        w.apply_shell_impacts(damaged, &[hit]);
    }
    w.set_pose(damaged, &v_dmg).unwrap();
    assert!(w.armor_state(damaged).unwrap().is_active());

    run(&mut w, &land, 12);
    let clean_roll = w.pose(clean).unwrap().spin[2].abs();
    let dmg_roll = w.pose(damaged).unwrap().spin[2].abs();
    let lift_clean = w.status(clean).unwrap().telemetry.total_lift;
    let lift_dmg = w.status(damaged).unwrap().telemetry.total_lift;
    assert!(
        clean_roll < 1e-4,
        "完好对称机滚转角速度应为零: {clean_roll}"
    );
    assert!(
        dmg_roll > 0.01,
        "单侧翼面受损须产生明显滚转力矩: {dmg_roll}"
    );
    assert!(
        lift_dmg < lift_clean,
        "受损翼面总升力应低于完好翼面: dmg={lift_dmg}, clean={lift_clean}"
    );
}
