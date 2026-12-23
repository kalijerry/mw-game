//! 空气动力、失速、倒流符号、寄生阻力与无陀螺真实起飞测试。
mod common;
use common::{at, fill, run, Land};
use mw_motion::Pose;
use mw_physics::{UniformGravity, UniformMedium};
use mw_vehicle::{
    finite_wing_slope, foil_coeffs, stall_speed, takeoff_speed, Cell, Controls, Grid, Part, Tune,
    World, DEFAULT_CL_MAX, DEFAULT_OSWALD_E,
};
use std::f32::consts::PI;

fn sea_world() -> World {
    let mut w = World::new(common::DT, Tune::default());
    w.set_medium_field(UniformMedium::overworld());
    w
}

/// 搭建气动重心合理（主翼位于重心后方）、带后置平尾/垂尾、机头螺旋桨与起落架的无陀螺测试机。
fn balanced_plane() -> Grid {
    let mut g = Grid::new();
    // 细长机身：z = -6..=8
    fill(&mut g, [0, 1, -6], [0, 1, 8], Cell::block(0.5, 60.0));
    fill(&mut g, [0, 2, -5], [0, 2, 8], Cell::block(0.4, 60.0));
    // 发动机集中在重心附近偏前，使主翼气动中心位于质心后方。
    g.set([0, 2, -4], Cell::part(1.5, 60.0, Part::Engine));
    g.set([0, 2, -3], Cell::part(1.5, 60.0, Part::Engine));
    g.set([-1, 1, -3], Cell::part(1.5, 60.0, Part::Engine));
    g.set([1, 1, -3], Cell::part(1.5, 60.0, Part::Engine));
    // 机头前向拉桨（朝 -Z = 5）。
    g.set([0, 2, -6], Cell::part(0.3, 60.0, Part::Propeller(5)));
    // 主翼：左右各 8 格、弦长 3 格，位于 z = -1..=1（质心后方）。
    for x in -8..=8 {
        if x == 0 {
            continue;
        }
        for z in -1..=1 {
            g.set([x, 2, z], Cell::part(0.08, 40.0, Part::Wing));
        }
    }
    // 后置水平升降尾翼（z = 7..=8）。
    for x in -3..=3 {
        if x == 0 {
            continue;
        }
        for z in 7..=8 {
            g.set([x, 2, z], Cell::part(0.08, 40.0, Part::Wing));
        }
    }
    // 后置垂直方向舵。
    for y in 3..=4 {
        for z in 7..=8 {
            g.set([0, y, z], Cell::part(0.08, 40.0, Part::Fin));
        }
    }
    // 三点式起落架（无陀螺仪方块）。
    g.set([0, 0, -5], Cell::part(0.4, 60.0, Part::Wheel));
    g.set([-2, 1, 0], Cell::block(0.3, 60.0));
    g.set([2, 1, 0], Cell::block(0.3, 60.0));
    g.set([-2, 0, 0], Cell::part(0.4, 60.0, Part::Wheel));
    g.set([2, 0, 0], Cell::part(0.4, 60.0, Part::Wheel));
    g
}

#[test]
fn zero_airspeed_gives_zero_lift() {
    let (land, mut w) = (Land::sky(), sea_world());
    let mut g = Grid::new();
    fill(
        &mut g,
        [-5, 0, -1],
        [5, 0, 1],
        Cell::part(0.1, 40.0, Part::Wing),
    );
    g.set([0, 0, 0], Cell::block(2.0, 60.0));
    g.set([0, 0, 4], Cell::part(0.1, 40.0, Part::Wing));
    fill(&mut g, [0, 0, 1], [0, 0, 3], Cell::block(0.2, 40.0));
    let id = w.add(g, &at(0.0, 100.0, 0.0)).unwrap();
    w.control(
        id,
        Controls {
            lift: 1.0,
            brake: false,
            manned: true,
            ..Controls::default()
        },
    );
    w.step(&land);
    let vy = w.pose(id).unwrap().velocity[1];
    let expected = -f64::from(Tune::default().gravity * common::DT);
    assert!(
        (vy - expected).abs() < 1e-4,
        "零空速下机翼必须零升力，实测 vy={vy}，自由落体={expected}"
    );
}

#[test]
fn finite_wing_slope_stall_and_reverse_flow() {
    // 对齐 #3209：AR = 3.44 时 a_0 ≈ 3.97 /rad（偏差 < 5%）。
    let a0 = finite_wing_slope(3.44);
    assert!((a0 - 3.97).abs() / 3.97 < 0.02, "a0={a0}");

    // 对齐 #3209：S_main = 105, m = 73.91, g_0 = 20, rho_0 = 0.026。
    let weight = 73.91 * 20.0;
    let vs = stall_speed(weight, 0.026, 105.0, DEFAULT_CL_MAX).unwrap();
    let vlof = takeoff_speed(weight, 0.026, 105.0, DEFAULT_CL_MAX).unwrap();
    assert!((26.0..=27.8).contains(&vs), "Vs={vs}");
    assert!((28.6..=30.6).contains(&vlof), "Vlof={vlof}");

    // 失速后升力明显跌落、90° 无 0.35 假底值、阻力陡升。
    let linear = foil_coeffs(0.10, 3.44, DEFAULT_CL_MAX, DEFAULT_OSWALD_E);
    let peak = foil_coeffs(DEFAULT_CL_MAX / a0, 3.44, DEFAULT_CL_MAX, DEFAULT_OSWALD_E);
    let stalled = foil_coeffs(0.60, 3.44, DEFAULT_CL_MAX, DEFAULT_OSWALD_E);
    let broad = foil_coeffs(PI * 0.5, 3.44, DEFAULT_CL_MAX, DEFAULT_OSWALD_E);
    assert!(peak.cl >= 1.4 && peak.cl <= 1.6, "peak={peak:?}");
    assert!(stalled.cl < peak.cl * 0.80, "失速未降升力：{stalled:?}");
    assert!(broad.cl.abs() < 0.05, "90° 不应有升力下限：{broad:?}");
    assert!(
        stalled.cd > linear.cd * 4.0,
        "失速后阻力应陡升：{stalled:?} vs {linear:?}"
    );
    assert!(broad.cd > 1.5, "90° 阻力应接近平板：{broad:?}");

    // 倒流（along < 0）时阻力始终与相对速度反向，绝不产生假倒车推力。
    let (land, mut w) = (Land::sky(), sea_world());
    w.set_gravity_field(UniformGravity::zero());
    let mut g = Grid::new();
    fill(
        &mut g,
        [-4, 0, -1],
        [4, 0, 1],
        Cell::part(0.2, 40.0, Part::Wing),
    );
    g.set([0, 0, 0], Cell::block(1.0, 60.0));
    let id = w
        .add(
            g,
            &Pose {
                velocity: [0.0, 0.0, 25.0],
                ..at(0.0, 100.0, 0.0)
            },
        )
        .unwrap();
    let v0 = w.pose(id).unwrap().velocity[2];
    run(&mut w, &land, 30);
    let v1 = w.pose(id).unwrap().velocity[2];
    assert!(
        v1 < v0 - 1.0 && v1 > 0.0,
        "倒流阻力必须减速：v0={v0} v1={v1}"
    );
}

#[test]
fn realistic_runway_takeoff_via_elevator_moment() {
    let (land, mut w) = (Land::flat(), sea_world());
    let g = balanced_plane();
    let id = w.add(g, &at(0.0, 1.0, 0.0)).unwrap();
    let status = w.status(id).unwrap();
    let vr = status.takeoff.expect("应有主翼离地速度") as f64;
    // 先落稳在跑道上。
    run(&mut w, &land, 60);
    let y0 = w.pose(id).unwrap().at[1];

    // 全油门无拉杆加速滑跑，未拉杆前保持贴近跑道。
    w.control(
        id,
        Controls {
            throttle: 1.0,
            lift: 0.0,
            brake: false,
            manned: true,
            ..Controls::default()
        },
    );
    let mut rotated = false;
    let mut max_pitch = 0.0f64;
    let mut max_y = y0;
    for _ in 0..900 {
        w.step(&land);
        let p = w.pose(id).unwrap();
        let fwd_spd = -p.velocity[2];
        if !rotated && fwd_spd >= vr * 0.85 {
            rotated = true;
            // 拉杆偏转尾翼升降舵产生 -Y 下压力与 +X 抬头力矩（无陀螺辅助）。
            w.control(
                id,
                Controls {
                    throttle: 1.0,
                    lift: 0.8,
                    brake: false,
                    manned: true,
                    ..Controls::default()
                },
            );
        }
        let nose_y = p.way_out([0.0, 0.0, -1.0])[1];
        max_pitch = max_pitch.max(nose_y);
        max_y = max_y.max(p.at[1]);
        if p.at[1] - y0 > 5.0 {
            break;
        }
    }
    assert!(rotated, "测试机未能在跑道上加速到抬轮速度 vr={vr}");
    assert!(
        max_pitch > 0.05,
        "升降舵必须产生真实抬头俯仰角：max_pitch={max_pitch}"
    );
    assert!(
        max_y - y0 > 5.0,
        "真实气动起飞应显著离地：gain={} max_pitch={max_pitch} vr={vr}",
        max_y - y0
    );
}

#[test]
fn parasitic_drag_scales_with_area_cd_and_speed_squared() {
    let decel = |width: i32, cd: f32, speed: f64| {
        let (land, mut w) = (Land::sky(), sea_world());
        w.set_gravity_field(UniformGravity::zero());
        let mut g = Grid::new();
        let n = width;
        let mass = 10.0 / n as f32;
        for x in 0..n {
            g.set(
                [x, 0, 0],
                Cell::block(mass, 60.0).with_physics(1.0, cd, true),
            );
        }
        let id = w
            .add(
                g,
                &Pose {
                    velocity: [0.0, 0.0, -speed],
                    ..at(0.0, 100.0, 0.0)
                },
            )
            .unwrap();
        w.step(&land);
        let v1 = -w.pose(id).unwrap().velocity[2];
        (speed - v1) / f64::from(common::DT)
    };
    let base = decel(2, 1.0, 20.0);
    let area_2x = decel(4, 1.0, 20.0);
    let cd_2x = decel(2, 2.0, 20.0);
    let spd_2x = decel(2, 1.0, 40.0);
    assert!(((area_2x / base) - 2.0).abs() < 0.05, "{area_2x} / {base}");
    assert!(((cd_2x / base) - 2.0).abs() < 0.05, "{cd_2x} / {base}");
    assert!(((spd_2x / base) - 4.0).abs() < 0.08, "{spd_2x} / {base}");

    // 终端速度核验：v_term = sqrt(2 * T / (rho * C_D * A)) 误差 < 2%。
    let (land, mut w) = (Land::sky(), sea_world());
    w.set_gravity_field(UniformGravity::zero());
    // 调整螺旋桨极限速度足够高，以便纯测寄生阻力平衡推力。
    w.tune.propeller_speed = 1e6;
    let cd = 2.0f32;
    let mut g = Grid::new();
    for x in 0..3 {
        for y in 0..3 {
            g.set(
                [x, y, 0],
                Cell::block(2.0, 60.0).with_physics(1.0, cd, true),
            );
        }
    }
    // 发动机与螺旋桨置于几何中心轴线上，避免偏心推力产生滚转/俯仰力矩。
    g.set(
        [1, 1, 1],
        Cell::part(1.0, 60.0, Part::Engine).with_physics(1.0, 0.0, true),
    );
    g.set(
        [1, 1, 2],
        Cell::part(0.2, 60.0, Part::Propeller(5)).with_physics(0.2, 0.0, false),
    );
    let id = w.add(g, &at(0.0, 100.0, 0.0)).unwrap();
    w.control(
        id,
        Controls {
            throttle: 1.0,
            brake: false,
            manned: true,
            ..Controls::default()
        },
    );
    let t = f64::from(w.tune.engine_push);
    let expected_vt = (2.0 * t / (0.026 * f64::from(cd) * 9.0)).sqrt();
    // 提高速度上限以避免被防穿墙上限截断。
    w.tune.top_speed = 200.0;
    run(&mut w, &land, 900);
    let actual_vt = -w.pose(id).unwrap().velocity[2];
    let err = (actual_vt - expected_vt).abs() / expected_vt;
    assert!(
        err < 0.02,
        "expected_vt={expected_vt:.2} actual_vt={actual_vt:.2} err={err:.4}"
    );
}
