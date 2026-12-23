//! 高空稀薄空气效应、真空失效、实用升限趋势与飞艇高度平衡/热惯性测试。
mod common;
use common::{at, fill, run, Land};
use mw_motion::Pose;
use mw_physics::{AtmosphereProfile, UniformGravity, DEFAULT_BASE_Y, DEFAULT_SCALE_HEIGHT};
use mw_vehicle::{gas_lift_per_cell, Cell, Controls, Grid, Part, Tune, World};

fn atmo_world() -> World {
    let mut w = World::new(common::DT, Tune::default());
    w.set_atmosphere(AtmosphereProfile::overworld());
    w
}

fn balloon(burners: usize, ballast: f32) -> Grid {
    let mut g = Grid::new();
    fill(
        &mut g,
        [0, 0, 0],
        [8, 8, 8],
        Cell::part(0.04, 20.0, Part::Envelope),
    );
    for x in 1..=7 {
        for y in 1..=7 {
            for z in 1..=7 {
                g.remove([x, y, z]);
            }
        }
    }
    for i in 0..burners {
        g.set([4 + i as i32, -1, 4], Cell::part(2.0, 60.0, Part::Burner));
    }
    if ballast > 0.0 {
        g.set([3, -1, 4], Cell::block(ballast, 60.0));
    }
    g
}

#[test]
fn altitude_scales_drag_lift_thrust_and_takeoff_speed() {
    let profile = AtmosphereProfile::overworld();
    let y_sea = DEFAULT_BASE_Y;
    let y_high = DEFAULT_BASE_Y + DEFAULT_SCALE_HEIGHT;
    let ratio = profile.air_density_at(y_high) / profile.air_density_at(y_sea);
    assert!((ratio - (-1.0f64).exp()).abs() < 1e-6);

    // 1. 寄生阻力按 rho 衰减。
    let drag_decel = |y: f64| {
        let (land, mut w) = (Land::sky(), atmo_world());
        w.set_gravity_field(UniformGravity::zero());
        let mut g = Grid::new();
        fill(&mut g, [0, 0, 0], [1, 1, 0], Cell::block(2.0, 60.0));
        let id = w
            .add(
                g,
                &Pose {
                    velocity: [0.0, 0.0, -30.0],
                    ..at(0.0, y, 0.0)
                },
            )
            .unwrap();
        w.step(&land);
        (30.0 - (-w.pose(id).unwrap().velocity[2])) / f64::from(common::DT)
    };
    let d_sea = drag_decel(y_sea);
    let d_high = drag_decel(y_high);
    assert!(
        ((d_high / d_sea) - ratio).abs() < 0.015,
        "drag ratio={}/{d_sea}",
        d_high
    );

    // 2. 翼面升力按 rho 衰减；相同质量下 V_LOF 按 1/sqrt(rho) 升高。
    let lift_accel = |y: f64| {
        let (land, mut w) = (Land::sky(), atmo_world());
        let mut g = Grid::new();
        fill(
            &mut g,
            [-4, 0, -1],
            [4, 0, 1],
            Cell::part(0.5, 40.0, Part::Wing),
        );
        let id = w
            .add(
                g,
                &Pose {
                    velocity: [0.0, 0.0, -30.0],
                    ..at(0.0, y, 0.0)
                },
            )
            .unwrap();
        let v_lof = f64::from(w.status(id).unwrap().takeoff.unwrap());
        w.set_gravity_field(UniformGravity::zero());
        w.step(&land);
        let ay = w.pose(id).unwrap().velocity[1] / f64::from(common::DT);
        (ay, v_lof)
    };
    let (l_sea, v_sea) = lift_accel(y_sea);
    let (l_high, v_high) = lift_accel(y_high);
    assert!(
        ((l_high / l_sea) - ratio).abs() < 0.015,
        "lift ratio={l_high}/{l_sea}"
    );
    let expected_v_ratio = 1.0 / ratio.sqrt();
    assert!(
        ((v_high / v_sea) - expected_v_ratio).abs() < 0.015,
        "V_LOF ratio={}/{} expected={expected_v_ratio}",
        v_high,
        v_sea
    );

    // 3. 螺旋桨推力按 rho 衰减。
    let prop_accel = |y: f64| {
        let (land, mut w) = (Land::sky(), atmo_world());
        w.set_gravity_field(UniformGravity::zero());
        let mut g = Grid::new();
        g.set([0, 0, 0], Cell::part(2.0, 60.0, Part::Engine));
        g.set([0, 0, -1], Cell::part(0.2, 60.0, Part::Propeller(5)));
        let id = w.add(g, &at(0.0, y, 0.0)).unwrap();
        w.control(
            id,
            Controls {
                throttle: 1.0,
                brake: false,
                manned: true,
                ..Controls::default()
            },
        );
        w.step(&land);
        -w.pose(id).unwrap().velocity[2] / f64::from(common::DT)
    };
    let t_sea = prop_accel(y_sea);
    let t_high = prop_accel(y_high);
    assert!(
        ((t_high / t_sea) - ratio).abs() < 0.015,
        "thrust ratio={t_high}/{t_sea}"
    );
}

#[test]
fn vacuum_zeroes_drag_lift_thrust_and_gas_buoyancy() {
    let (land, mut w) = (Land::sky(), World::new(common::DT, Tune::default()));
    w.set_atmosphere(AtmosphereProfile::vacuum(1.0));
    w.set_gravity_field(UniformGravity::zero());

    // 1. 真空无阻力、无翼面升力、无空气螺旋桨推力。
    let mut g = Grid::new();
    fill(
        &mut g,
        [-3, 0, -1],
        [3, 0, 1],
        Cell::part(0.2, 40.0, Part::Wing),
    );
    g.set([0, 0, 0], Cell::part(1.0, 60.0, Part::Engine));
    g.set([0, 0, -2], Cell::part(0.2, 60.0, Part::Propeller(5)));
    let id = w
        .add(
            g,
            &Pose {
                velocity: [0.0, 0.0, -25.0],
                ..at(0.0, 100.0, 0.0)
            },
        )
        .unwrap();
    w.control(
        id,
        Controls {
            throttle: 1.0,
            lift: 1.0,
            brake: false,
            manned: true,
            ..Controls::default()
        },
    );
    run(&mut w, &land, 120);
    let v = w.pose(id).unwrap().velocity;
    assert!(
        (v[2] + 25.0).abs() < 1e-4,
        "真空不应产生推力或阻力：v={v:?}"
    );
    assert!(v[1].abs() < 1e-4, "真空不应产生翼面升力：v={v:?}");

    // 2. 真空中气囊浮力严格为零，加热后在重力下自由下落。
    let mut w = World::new(common::DT, Tune::default());
    w.set_atmosphere(AtmosphereProfile::vacuum(1.0));
    let med = w.medium_sample([0.0, 100.0, 0.0], 0);
    assert_eq!(gas_lift_per_cell(&med, 20.0, 1.0), 0.0);
    let b = w.add(balloon(1, 0.0), &at(0.0, 100.0, 0.0)).unwrap();
    assert_eq!(w.status(b).unwrap().buoyant, 0.0);
    w.control(
        b,
        Controls {
            lift: 1.0,
            brake: false,
            manned: true,
            ..Controls::default()
        },
    );
    w.step(&land);
    let vy = w.pose(b).unwrap().velocity[1];
    let expected = -f64::from(Tune::default().gravity * common::DT);
    assert!(
        (vy - expected).abs() < 1e-4,
        "真空热气球必须自由落体：vy={vy}"
    );
}

#[test]
fn airship_reaches_ceiling_equilibrium_and_cools_with_inertia() {
    let (land, mut w) = (Land::sky(), atmo_world());
    // 两艘等重热气球（单加热器 + 配重 vs 双加热器），对比有限升温速率。
    let b1 = w.add(balloon(1, 42.0), &at(0.0, 64.0, 0.0)).unwrap();
    let b2 = w.add(balloon(2, 40.0), &at(40.0, 64.0, 0.0)).unwrap();
    let climb = Controls {
        lift: 1.0,
        brake: false,
        manned: true,
        ..Controls::default()
    };
    w.control(b1, climb);
    w.control(b2, climb);
    // 有限加热速率：30 步（0.5 s）后双加热器温度必须高于单加热器。
    run(&mut w, &land, 30);
    let h1 = w.status(b1).unwrap().heat;
    let h2 = w.status(b2).unwrap().heat;
    assert!(h2 > h1 + 0.1, "多加热器升温应更快：h1={h1} h2={h2}");

    // 使用低标高廓线验证自然达到平衡高度，不再无限爬升。
    let (land, mut w) = (Land::sky(), World::new(common::DT, Tune::default()));
    w.set_atmosphere(AtmosphereProfile {
        scale_height: 80.0,
        taper_start: 300.0,
        cutoff_alt: 400.0,
        ..AtmosphereProfile::overworld()
    });
    let b = w.add(balloon(2, 0.0), &at(0.0, 64.0, 0.0)).unwrap();
    w.control(b, climb);
    run(&mut w, &land, 1800);
    let y_high = w.pose(b).unwrap().at[1];
    assert!(y_high > 100.0, "应能正常爬升至高空：y={y_high}");
    run(&mut w, &land, 900);
    let y_later = w.pose(b).unwrap().at[1];
    assert!(
        y_later < 380.0 && (y_later - y_high).abs() < 25.0,
        "应在稀薄高空达到浮力平衡：y_high={y_high} y_later={y_later}"
    );

    // 关闭加热器后因热惯性逐渐冷却下沉（不会一步归零）。
    let hot = w.status(b).unwrap().heat;
    w.control(b, Controls::default());
    w.step(&land);
    let after_one = w.status(b).unwrap().heat;
    assert!(
        after_one > hot * 0.8 && after_one < hot,
        "热惯性应逐步降温：{hot} -> {after_one}"
    );
    run(&mut w, &land, 480);
    assert!(
        w.pose(b).unwrap().at[1] < y_later - 5.0,
        "关闭加热器后应逐渐冷却下沉"
    );
}

#[test]
fn unmanned_vertical_rotor_does_not_hover() {
    let (land, mut w) = (Land::sky(), atmo_world());
    let mut g = Grid::new();
    g.set([0, 0, 0], Cell::part(1.0, 60.0, Part::Engine));
    g.set([0, 1, 0], Cell::part(0.2, 60.0, Part::Propeller(2)));
    let id = w.add(g, &at(0.0, 100.0, 0.0)).unwrap();
    // 无人驾驶默认 Controls::default() (manned == false) 不得自动悬停。
    run(&mut w, &land, 30);
    assert!(
        w.pose(id).unwrap().at[1] < 99.0,
        "无人驾驶竖直升力桨不得自动悬停"
    );
}
