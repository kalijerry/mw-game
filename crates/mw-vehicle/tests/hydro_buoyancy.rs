//! 阿基米德排水浮力、吃水干舷、初稳心高 `GM`、跨岸线多点采样、龙骨抗横漂与水下舵/桨耦合。
mod common;
use common::{at, drive, fill, place, run, world, Land, DT};
use mw_motion::{Pose, Quat};
use mw_physics::UniformMedium;
use mw_vehicle::{Cell, Cell3, Controls, Grid, Ground, Part, Tune, World};

/// 构造 ADR-0013 §5.5 的 `11×6×24` 敞口钢壳驳船（`vol_frac = 0.20`，总重 `926.64`）。
fn steel_barge() -> Grid {
    let steel_plate = Cell::block(7.8 * 0.20, 120.0).with_physics(0.20, 1.05, true);
    let mut g = Grid::new();
    fill(&mut g, [0, 0, 0], [10, 5, 23], steel_plate);
    for x in 1..=9 {
        for y in 1..=5 {
            for z in 1..=22 {
                g.remove([x, y, z]);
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

/// 仅 `z < 0` 有水、`z >= 0` 为陆地（用于测试跨岸线多点水面采样）。
struct Shoreline;

impl Ground for Shoreline {
    fn solid(&self, at: Cell3) -> bool {
        at[1] < -20
    }
    fn toughness(&self, _: Cell3) -> f32 {
        1e9
    }
    fn water(&self, at: Cell3, _: i32) -> Option<f32> {
        (at[2] < 0).then_some(0.0)
    }
}

#[test]
fn solid_wood_floats_at_55_percent_and_solid_iron_sinks() {
    let (land, mut w) = (Land::sea(), world());
    let wood = Cell::block(0.55, 60.0).with_physics(1.0, 1.05, true);
    let iron = Cell::block(7.80, 120.0).with_physics(1.0, 1.05, true);
    let mut gw = Grid::new();
    gw.set([0, 0, 0], wood);
    let mut gi = Grid::new();
    gi.set([0, 0, 0], iron);

    let iw = w.add(gw, &at(0.0, -0.55, 0.0)).unwrap();
    let ii = w.add(gi, &at(10.0, -2.0, 0.0)).unwrap();
    w.step(&land);
    let hw = w.hydro_status(iw).unwrap();
    let hi = w.hydro_status(ii).unwrap();
    assert!(
        (hw.draft - 0.55).abs() < 0.03,
        "wood initial draft should be ~0.55: {hw:?}"
    );
    let g0 = w.tune.gravity;
    let iron_ratio = hi.displacement / 7.80;
    let expected = 1.0 / 7.80;
    assert!(
        (iron_ratio - expected).abs() / expected < 0.02,
        "iron buoyancy/weight ratio={iron_ratio}, expected={expected}"
    );
    run(&mut w, &land, 240);
    assert!(
        place(&w, ii)[1] < -10.0,
        "solid iron must sink: {:?}",
        place(&w, ii)
    );
    let _ = g0;
}

#[test]
fn steel_plate_barge_floats_near_3_51_while_unsealed_barge_sinks() {
    let (land, mut w) = (Land::sea(), world());
    let intact = steel_barge();
    assert_eq!(intact.len(), 594);
    let mut unsealed = intact.clone();
    // 移走底板中心格并提前生成：从未形成水密舱室，只能靠钢板自身 0.20 体积排水。
    unsealed.remove([5, 0, 12]);

    let id_ok = w.add(intact, &at(-5.5, -3.51, -12.0)).unwrap();
    let id_open = w.add(unsealed, &at(30.0, -3.51, -12.0)).unwrap();
    run(&mut w, &land, 600);
    let h_ok = w.hydro_status(id_ok).unwrap();
    assert!(
        (h_ok.draft - 3.51).abs() < 0.15,
        "intact barge draft should be ~3.51: {h_ok:?}"
    );
    assert!(
        (h_ok.freeboard - 2.49).abs() < 0.15,
        "intact barge freeboard should be ~2.49: {h_ok:?}"
    );
    assert!(
        h_ok.gm_transverse > 1.0,
        "wide barge should have positive GM: {h_ok:?}"
    );
    assert!(
        place(&w, id_open)[1] < -12.0,
        "unsealed steel barge must sink: {:?}",
        place(&w, id_open)
    );
}

#[test]
fn wide_barge_rights_itself_and_top_heavy_hull_capsizes() {
    let (land, mut w) = (Land::sea(), world());
    // 宽驳船横摇 15°（右舷下压，绕 +Z 负转）后应自动回正。
    let id_wide = w
        .add(
            steel_barge(),
            &roll_pose(0.0, -3.5, -12.0, -15.0_f64.to_radians()),
        )
        .unwrap();
    w.step(&land);
    let h_wide = w.hydro_status(id_wide).unwrap();
    assert!(h_wide.gm_transverse > 0.0, "wide GM={h_wide:?}");
    run(&mut w, &land, 600);
    let up_wide = w.pose(id_wide).unwrap().way_out([0.0, 1.0, 0.0])[1];
    assert!(
        up_wide > 0.96,
        "wide barge should right itself: up={up_wide}"
    );

    // 窄高头重船：高处重压载使 GM < 0，轻微横摇后应倾覆。
    let wood = Cell::block(0.55, 60.0).with_physics(1.0, 1.05, true);
    let lead = Cell::block(11.3, 120.0).with_physics(1.0, 1.05, true);
    let mut g = Grid::new();
    fill(&mut g, [-1, 0, -4], [1, 3, 4], wood);
    for x in 0..=0 {
        for y in 1..=3 {
            for z in -3..=3 {
                g.remove([x, y, z]);
            }
        }
    }
    // 顶部横梁将桅杆连接到两侧船舷，保证整船连通。
    for x in -1..=1 {
        g.set([x, 3, 0], wood);
    }
    for y in 4..=9 {
        g.set([0, y, 0], wood);
    }
    fill(&mut g, [-1, 10, -1], [1, 10, 1], lead);
    let id_top = w
        .add(g, &roll_pose(35.0, -2.5, 0.0, -6.0_f64.to_radians()))
        .unwrap();
    w.step(&land);
    let h_top = w.hydro_status(id_top).unwrap();
    assert!(h_top.gm_transverse < 0.0, "top-heavy GM={h_top:?}");
    run(&mut w, &land, 600);
    let up_top = w.pose(id_top).unwrap().way_out([0.0, 1.0, 0.0])[1];
    assert!(up_top < 0.4, "top-heavy hull should capsize: up={up_top}");
}

#[test]
fn bow_over_water_keeps_buoyancy_even_when_com_is_over_land() {
    let mut w = world();
    let wood = Cell::block(0.5, 60.0).with_physics(1.0, 1.05, true);
    let mut g = Grid::new();
    fill(&mut g, [-1, 0, -6], [1, 0, 6], wood);
    // 质心位于 z = +2.0（陆地上方），船首延伸至 z = -4.0（水面 z < 0 上方）。
    let id = w.add(g, &at(0.0, -0.5, 2.0)).unwrap();
    w.step(&Shoreline);
    let h = w.hydro_status(id).unwrap();
    assert!(
        h.displacement > 0.5,
        "bow over water must receive buoyancy even with CoM over land: {h:?}"
    );
}

#[test]
fn keel_resists_leeway_and_submerged_rudder_yaws_right() {
    let (land, mut w) = (Land::sea(), world());
    let wood = Cell::block(0.55, 60.0).with_physics(1.0, 1.05, true);
    let mut hull = Grid::new();
    fill(&mut hull, [-1, 0, -5], [1, 1, 5], wood);
    hull.set([0, 0, 6], Cell::part(0.2, 60.0, Part::Fin));
    hull.set([0, 0, 7], Cell::part(0.2, 60.0, Part::Fin));

    // 横向 vs 纵向初速衰减比较（龙骨侧向阻力应明显大于纵向）。
    let id_lat = w
        .add(
            hull.clone(),
            &Pose {
                velocity: [8.0, 0.0, 0.0],
                ..at(-20.0, -0.7, 0.0)
            },
        )
        .unwrap();
    let id_fwd = w
        .add(
            hull.clone(),
            &Pose {
                velocity: [0.0, 0.0, -8.0],
                ..at(20.0, -0.7, 0.0)
            },
        )
        .unwrap();
    run(&mut w, &land, 45);
    let v_lat = w.pose(id_lat).unwrap().velocity[0].abs();
    let v_fwd = w.pose(id_fwd).unwrap().velocity[2].abs();
    assert!(
        v_lat < v_fwd * 0.75,
        "keel should damp lateral leeway faster than forward motion: lat={v_lat}, fwd={v_fwd}"
    );

    // 前进时右舵（steer = +1.0）应产生右手系右偏航（spin.y < 0）。
    let id_rud = w
        .add(
            hull,
            &Pose {
                velocity: [0.0, 0.0, -10.0],
                ..at(60.0, -0.7, 0.0)
            },
        )
        .unwrap();
    w.control(id_rud, drive(0.0, 1.0));
    run(&mut w, &land, 15);
    let spin_y = w.pose(id_rud).unwrap().spin[1];
    assert!(
        spin_y < -0.05,
        "right rudder should yaw right (spin_y<0): {spin_y}"
    );
}

#[test]
fn submerged_propeller_thrusts_using_water_density_in_vacuum_air() {
    let land = Land::sea();
    let mut w = World::new(DT, Tune::default());
    w.set_medium_field(UniformMedium {
        air_density: 0.0,
        water_density: 1.0,
        ambient_pressure: 0.0,
        temperature_k: 0.0,
    });
    let wood = Cell::block(0.55, 60.0).with_physics(1.0, 1.05, true);
    let mut g = Grid::new();
    fill(&mut g, [-1, 0, -4], [1, 1, 4], wood);
    g.set([0, 1, 0], Cell::part(1.0, 60.0, Part::Engine));
    g.set([0, 0, 5], Cell::part(0.3, 60.0, Part::Propeller(5)));
    let id = w.add(g, &at(0.0, -0.8, 0.0)).unwrap();
    w.control(
        id,
        Controls {
            throttle: 1.0,
            brake: false,
            manned: true,
            ..Controls::default()
        },
    );
    run(&mut w, &land, 120);
    assert!(
        place(&w, id)[2] < -4.0,
        "water propeller must thrust in zero-air vacuum using rho_water: {:?}",
        place(&w, id)
    );
}

#[test]
fn partial_shore() {
    let mut w = World::new(1.0 / 120.0, Tune::default());
    let mut g = Grid::new();
    let wood = Cell::block(0.5, 60.0).with_physics(1.0, 1.05, true);
    fill(&mut g, [-1, 0, -6], [1, 0, 6], wood);
    let id = w.add(g, &at(0.0, -0.5, 5.0)).unwrap();
    w.step(&Shoreline);
    let h = w.hydro_status(id).unwrap();
    assert!((h.displacement - 1.5).abs() < 1e-3, "{h:?}");
    assert!((h.buoyancy_center[2] + 0.5).abs() < 1e-3);
}
