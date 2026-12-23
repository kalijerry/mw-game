//! 载具各向异性装甲集成测试（S09 / #3584）：单侧翼面断缝/凹陷/屈曲导致不对称升力差与滚转力矩。
mod common;
use common::{at, fill, run, Land};
use mw_armor::shell::{ShellImpact, ShellKind};
use mw_armor::{ArmorBudgetConfig, ArmorTuning, CellInput, StripAxis};
use mw_motion::Pose;
use mw_physics::{ArmorMaterialDef, MaterialId, UniformGravity, UniformMedium};
use mw_vehicle::{Cell, Controls, Grid, Part, Tune, World};

const DT_120: f32 = 1.0 / 120.0;

fn world_120() -> World {
    let mut w = World::new(DT_120, Tune::default());
    w.set_medium_field(UniformMedium::overworld());
    w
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

    let hit = ShellImpact {
        kind: ShellKind::Ap,
        ray_origin: [4.5, 3.0, 0.5],
        ray_dir: [0.0, -1.0, 0.0],
        impulse_mag: 18.0,
        penetration: 3.0,
        blast_radius: 0.0,
        contact_duration_s: 0.01,
    };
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
