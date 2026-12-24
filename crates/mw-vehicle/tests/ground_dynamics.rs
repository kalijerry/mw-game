//! 陆地载具动力学验收测试：侧翻阈值、加减速载荷转移、库仑滚动阻力与高速极速平衡。
mod common;

use common::{at, fill, run, Land, DT};
use mw_motion::Pose;
use mw_vehicle::{Cell, Controls, CraftId, Grid, Part, Tune, World};

/// 轮距 `6.0`（左右轮在 `x = ±3`）的可调重心高度四轮测试车。
fn track6_car(block_mass: f32, top_y: i32, ballast_mass: f32, engines: i32) -> Grid {
    let mut g = Grid::new();
    let frame = Cell::block(block_mass, 90.0);
    fill(&mut g, [-2, 1, -4], [2, 1, 4], frame);
    for x in [-3, 3] {
        for z in [-4, 4] {
            g.set([x, 1, z], frame);
            g.set([x, 0, z], Cell::part(0.5, 60.0, Part::Wheel));
        }
    }
    for i in 0..engines {
        g.set([0, 2, -2 + i], Cell::part(1.5, 60.0, Part::Engine));
    }
    if ballast_mass > 0.0 && top_y >= 2 {
        for y in 2..=top_y {
            g.set([0, y, 0], frame);
        }
        fill(
            &mut g,
            [-1, top_y, -1],
            [1, top_y, 1],
            Cell::block(ballast_mass, 90.0),
        );
    }
    g
}

fn free_drive(throttle: f32, steer: f32) -> Controls {
    Controls {
        throttle,
        steer,
        brake: false,
        manned: true,
        ..Controls::default()
    }
}

fn brake_input() -> Controls {
    Controls {
        throttle: 0.0,
        steer: 0.0,
        brake: true,
        manned: true,
        ..Controls::default()
    }
}

fn axle_squash(w: &World, id: CraftId, z_pred: impl Fn(i32) -> bool) -> f32 {
    let travel = w.tune.travel;
    w.wheels(id)
        .iter()
        .filter(|wh| z_pred(wh.cell[2]))
        .map(|wh| (travel - wh.droop).max(0.0))
        .sum()
}

#[test]
fn high_com_rolls_over_sooner_than_low_com_near_theoretical_threshold() {
    let land = Land::flat();
    // 理论公式核对：track = 6.0, h_CoM = 2.93, g = 20.0 -> a_lat_crit = 20.48 b/s²。
    let a_crit_ref = 20.0_f32 * 6.0 / (2.0 * 2.93);
    assert!((a_crit_ref - 20.478).abs() < 0.01);

    // 同一抓地系数 μ = 1.15（最大侧向加速度 a_lat ≤ 23.0 b/s²）：
    // 低重心车 a_crit ≈ 30.1 > 23.0 应稳健通过；高重心车 a_crit ≈ 13 < 23.0 应真实侧翻。
    let run_corner = |top_y: i32, ballast: f32, grip: f32, v0: f64| -> (f32, f32, f64) {
        let mut w = World::new(
            DT,
            Tune {
                air: 0.0,
                grip,
                break_craft: false,
                ..Tune::default()
            },
        );
        let id = w
            .add(
                track6_car(1.0, top_y, ballast, 1),
                &Pose {
                    velocity: [0.0, 0.0, -v0],
                    ..at(0.0, 1.4, 0.0)
                },
            )
            .unwrap();
        let h_com = w.status(id).unwrap().center[1] + 0.5;
        let a_crit = w.tune.gravity * 6.0 / (2.0 * h_com);
        w.control(id, free_drive(0.0, 0.0));
        run(&mut w, &land, 12);
        w.control(id, free_drive(0.0, 1.0));
        let mut min_up = 1.0_f64;
        for _ in 0..180 {
            w.step(&land);
            min_up = min_up.min(w.pose(id).unwrap().way_out([0.0, 1.0, 0.0])[1]);
        }
        (h_com, a_crit, min_up)
    };

    let (h_low, crit_low, up_low) = run_corner(2, 0.0, 1.15, 34.0);
    let (h_high, crit_high, up_high) = run_corner(8, 25.0, 1.15, 34.0);
    assert!(h_high > h_low * 2.5, "h_low={h_low}, h_high={h_high}");
    assert!(crit_low > 23.0 && crit_high < 23.0);
    assert!(
        up_low > 0.85,
        "low-CoM must stay upright: h={h_low:.2}, a_crit={crit_low:.2}, min_up={up_low:.3}"
    );
    assert!(
        up_high < 0.35,
        "high-CoM must roll over: h={h_high:.2}, a_crit={crit_high:.2}, min_up={up_high:.3}"
    );
}

#[test]
fn weight_transfer_under_braking_and_acceleration() {
    let land = Land::flat();
    let tune = Tune {
        air: 0.0,
        break_craft: false,
        ..Tune::default()
    };

    // 急刹车：前轴压缩增加、后轴减小，车身点头。
    let mut w_brk = World::new(DT, tune);
    let id_brk = w_brk
        .add(track6_car(1.0, 4, 8.0, 2), &at(0.0, 1.4, 0.0))
        .unwrap();
    w_brk.control(id_brk, free_drive(0.0, 0.0));
    run(&mut w_brk, &land, 90);
    let front_rest = axle_squash(&w_brk, id_brk, |z| z < 0);
    let rear_rest = axle_squash(&w_brk, id_brk, |z| z > 0);
    let rest_total = front_rest + rear_rest;

    let mut pose = w_brk.pose(id_brk).unwrap();
    pose.velocity = [0.0, 0.0, -18.0];
    w_brk.set_pose(id_brk, &pose).unwrap();
    w_brk.control(id_brk, brake_input());
    let (mut front_peak, mut rear_min, mut min_pitch_y) = (front_rest, rear_rest, 0.0_f64);
    for _ in 0..25 {
        w_brk.step(&land);
        front_peak = front_peak.max(axle_squash(&w_brk, id_brk, |z| z < 0));
        rear_min = rear_min.min(axle_squash(&w_brk, id_brk, |z| z > 0));
        min_pitch_y = min_pitch_y.min(w_brk.pose(id_brk).unwrap().way_out([0.0, 0.0, -1.0])[1]);
    }
    assert!(
        front_peak > front_rest + 0.08 && rear_min < rear_rest - 0.08,
        "braking must shift load forward: rest=({front_rest:.3},{rear_rest:.3}), brk=({front_peak:.3},{rear_min:.3})"
    );
    assert!(
        min_pitch_y < -0.02,
        "braking must pitch nose down: {min_pitch_y:.4}"
    );
    let mass = w_brk.status(id_brk).unwrap().mass;
    let spring = (mass / 4.0) * tune.gravity / (tune.travel * 0.4);
    let total_n = spring * rest_total;
    let expected_w = mass * tune.gravity;
    assert!(
        (total_n - expected_w).abs() / expected_w < 0.10,
        "rest normal load {total_n:.1} vs weight {expected_w:.1}"
    );

    // 急加速：后轴压缩增加、前轴减小，车身抬头。
    let mut w_acc = World::new(DT, tune);
    let id_acc = w_acc
        .add(track6_car(0.8, 4, 4.0, 4), &at(0.0, 1.4, 0.0))
        .unwrap();
    w_acc.control(id_acc, free_drive(0.0, 0.0));
    run(&mut w_acc, &land, 90);
    let front_r2 = axle_squash(&w_acc, id_acc, |z| z < 0);
    let rear_r2 = axle_squash(&w_acc, id_acc, |z| z > 0);
    w_acc.control(id_acc, free_drive(1.0, 0.0));
    let (mut front_min, mut rear_peak, mut max_pitch_y) = (front_r2, rear_r2, 0.0_f64);
    for _ in 0..25 {
        w_acc.step(&land);
        front_min = front_min.min(axle_squash(&w_acc, id_acc, |z| z < 0));
        rear_peak = rear_peak.max(axle_squash(&w_acc, id_acc, |z| z > 0));
        max_pitch_y = max_pitch_y.max(w_acc.pose(id_acc).unwrap().way_out([0.0, 0.0, -1.0])[1]);
    }
    assert!(
        rear_peak > rear_r2 + 0.05 && front_min < front_r2 - 0.05,
        "accel must shift load backward: rest=({front_r2:.3},{rear_r2:.3}), acc=({front_min:.3},{rear_peak:.3})"
    );
    assert!(
        max_pitch_y > 0.015,
        "accel must pitch nose up: {max_pitch_y:.4}"
    );
}

#[test]
fn rolling_resistance_scales_with_normal_load_and_stops_smoothly() {
    let land = Land::flat();
    let measure_coast = |mass_scale: f32| -> (f64, f64, f64) {
        let mut w = World::new(
            DT,
            Tune {
                air: 0.0,
                break_craft: false,
                ..Tune::default()
            },
        );
        let id = w
            .add(
                track6_car(mass_scale, 0, 0.0, 0),
                &Pose {
                    velocity: [0.0, 0.0, -6.0],
                    ..at(0.0, 1.4, 0.0)
                },
            )
            .unwrap();
        w.control(id, free_drive(0.0, 0.0));
        run(&mut w, &land, 90);
        let v1 = -w.pose(id).unwrap().velocity[2];
        run(&mut w, &land, 300);
        let v2 = -w.pose(id).unwrap().velocity[2];
        let decel = (v1 - v2) / (300.0 * f64::from(DT));
        let mass = f64::from(w.status(id).unwrap().mass);
        (mass, decel, mass * decel)
    };

    let (m1, a1, f1) = measure_coast(1.0);
    let (m2, a2, f2) = measure_coast(2.0);
    assert!((a1 - 0.30).abs() < 0.06, "empty decel={a1:.4}");
    assert!((a2 - 0.30).abs() < 0.06, "heavy decel={a2:.4}");
    let mass_ratio = m2 / m1;
    let force_ratio = f2 / f1;
    assert!(
        (force_ratio - mass_ratio).abs() / mass_ratio < 0.10,
        "F_rr must scale with N: m_ratio={mass_ratio:.3}, f_ratio={force_ratio:.3}"
    );

    let mut w = World::new(
        DT,
        Tune {
            air: 0.0,
            break_craft: false,
            ..Tune::default()
        },
    );
    let id = w
        .add(
            track6_car(1.0, 0, 0.0, 0),
            &Pose {
                velocity: [0.0, 0.0, -1.5],
                ..at(0.0, 1.4, 0.0)
            },
        )
        .unwrap();
    w.control(id, free_drive(0.0, 0.0));
    run(&mut w, &land, 900);
    let v_end = w.pose(id).unwrap().velocity[2];
    assert!(v_end.abs() < 0.03, "should stop smoothly: v_end={v_end:.4}");
}

/// 轴距短、货堆得高的车全速急刹，前后都不翻跟头，也还刹得住。
#[test]
fn a_short_tall_car_stops_hard_without_flipping() {
    let land = Land::flat();
    for v0 in [16.0, -16.0] {
        let mut w = World::new(DT, Tune::default());
        let mut g = Grid::new();
        fill(&mut g, [-1, 1, -2], [1, 1, 2], Cell::block(0.6, 60.0));
        fill(&mut g, [-1, 2, -1], [1, 4, 1], Cell::block(0.6, 60.0));
        for x in [-2, 2] {
            for z in [-2, 2] {
                g.set([x, 1, z], Cell::block(0.6, 60.0));
                g.set([x, 0, z], Cell::part(0.5, 60.0, Part::Wheel));
            }
        }
        let id = w.add(g, &at(0.0, 1.4, 0.0)).unwrap();
        w.control(id, free_drive(0.0, 0.0));
        run(&mut w, &land, 90);
        let mut pose = w.pose(id).unwrap();
        pose.velocity = [0.0, 0.0, -v0];
        w.set_pose(id, &pose).unwrap();
        w.control(id, brake_input());
        let from = pose.at[2];
        let mut upright = 1.0_f64;
        for _ in 0..240 {
            w.step(&land);
            upright = upright.min(w.pose(id).unwrap().way_out([0.0, 1.0, 0.0])[1]);
        }
        let end = w.pose(id).unwrap();
        assert!(upright > 0.9, "翻了：{upright}");
        assert!(end.velocity[2].abs() < 0.1, "没停住：{:?}", end.velocity);
        let ran = (end.at[2] - from).abs();
        assert!(ran < 25.0, "滑了 {ran} 格才停");
    }
}
