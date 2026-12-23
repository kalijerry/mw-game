//! 五大物理中心、力臂力矩右手符号一致性、`120 Hz` 固定步对齐与真实 `DimensionId` 介质查表测试。
use mw_motion::{Pose, Quat};
use mw_physics::{
    AtmosphereProfile, DimensionId, MediumTable, StepClock, FIXED_DT, PHYSICS_HZ,
    STEPS_PER_TICK_50MS,
};
use mw_vehicle::{
    sum_forces_and_torques, torque_about, Cell, ForceSample, Grid, Ground, Part, Tune, World,
};

struct FlatGround;

impl Ground for FlatGround {
    fn solid(&self, at: [i32; 3]) -> bool {
        at[1] < 0
    }
    fn toughness(&self, _at: [i32; 3]) -> f32 {
        f32::INFINITY
    }
    fn water(&self, _at: [i32; 3], _top: i32) -> Option<f32> {
        None
    }
}

fn near(a: f32, b: f32, tol: f32) {
    assert!(
        (a - b).abs() <= tol,
        "expected {b} (±{tol}), got {a} (diff={})",
        (a - b).abs()
    );
}

#[test]
fn right_hand_torque_signs_match_adr_0013() {
    let com = [0.0, 0.0, 0.0];
    // 主翼升力中心在质心后 1.11 格，向上升力增量 +100 -> 低头力矩 τ_x = -111.0。
    let t_wing = torque_about(com, [0.0, 0.0, 1.11], [0.0, 100.0, 0.0]);
    near(t_wing[0], -111.0, 1e-4);
    near(t_wing[1], 0.0, 1e-4);
    near(t_wing[2], 0.0, 1e-4);

    // 平尾位于 z = +9.61，下压力 -50 -> 抬头力矩 τ_x = +480.5。
    let t_tail = torque_about(com, [0.0, 0.0, 9.61], [0.0, -50.0, 0.0]);
    near(t_tail[0], 480.5, 1e-4);
    near(t_tail[1], 0.0, 1e-4);
    near(t_tail[2], 0.0, 1e-4);

    // 推力偏心：推进器在质心上方 +2.0 格产生前向 -Z 推力 100 -> 低头力矩 τ_x = -200.0。
    let t_thrust = torque_about(com, [0.0, 2.0, 0.0], [0.0, 0.0, -100.0]);
    near(t_thrust[0], -200.0, 1e-4);
    near(t_thrust[1], 0.0, 1e-4);
    near(t_thrust[2], 0.0, 1e-4);

    // 船体左滚转（+Z）导致浮心偏至左舷 -X，向上浮力产生 -Z 右手扶正力矩。
    let t_buoy = torque_about(com, [-1.0, 0.0, 0.0], [0.0, 100.0, 0.0]);
    near(t_buoy[2], -100.0, 1e-4);

    // 汇总接口与逐力叉乘求和严格一致。
    let samples = [
        ForceSample {
            at: [0.0, 0.0, 1.11],
            force: [0.0, 100.0, 0.0],
        },
        ForceSample {
            at: [0.0, 0.0, 9.61],
            force: [0.0, -50.0, 0.0],
        },
        ForceSample {
            at: [0.0, 2.0, 0.0],
            force: [0.0, 0.0, -100.0],
        },
    ];
    let (f_sum, t_sum) = sum_forces_and_torques(com, &samples);
    near(f_sum[0], 0.0, 1e-4);
    near(f_sum[1], 50.0, 1e-4);
    near(f_sum[2], -100.0, 1e-4);
    near(t_sum[0], -111.0 + 480.5 - 200.0, 1e-4);
}

#[test]
fn stationary_craft_reports_finite_geometry_centers() {
    let mut g = Grid::new();
    g.set([0, 0, 0], Cell::part(2.0, 100.0, Part::Engine));
    g.set([0, 0, -1], Cell::block(0.5, 100.0));
    g.set([0, 0, 1], Cell::block(0.5, 100.0));
    g.set([-1, 0, 1], Cell::block(0.5, 100.0));
    g.set([1, 0, 1], Cell::block(0.5, 100.0));
    g.set([0, 0, -2], Cell::part(0.3, 100.0, Part::Propeller(5)));
    g.set([-2, 0, 1], Cell::part(0.5, 100.0, Part::Wing));
    g.set([2, 0, 1], Cell::part(0.5, 100.0, Part::Wing));
    let mut w = World::new(FIXED_DT as f32, Tune::default());
    let pose = Pose {
        at: [0.0, 10.0, 0.0],
        turn: Quat::IDENTITY,
        velocity: [0.0; 3],
        spin: [0.0; 3],
    };
    let id = w.add(g, &pose).unwrap();
    let st = w.status(id).unwrap();
    for c in [
        st.centers.com,
        st.centers.col,
        st.centers.cot,
        st.centers.cob,
        st.centers.cod,
    ] {
        assert!(c.pos.iter().all(|v| v.is_finite()));
        assert!(c.weight.is_finite() && c.weight >= 0.0);
    }
    // 机翼位于 z = +1.5，质心偏前 -> 纵向静稳定裕度为正。
    near(st.centers.col.pos[2], 1.5, 1e-4);
    near(st.centers.cot.pos[2], -1.5, 1e-4);
    assert!(st.telemetry.static_margin > 0.0);
}

#[test]
fn fixed_step_120hz_aligns_six_steps_to_50ms() {
    assert_eq!(PHYSICS_HZ, 120);
    assert_eq!(STEPS_PER_TICK_50MS, 6);
    let dt = FIXED_DT;
    let total = 6.0 * dt;
    assert!((total - 0.05).abs() < 1e-12, "6 * dt = {total}");

    let mut clock = StepClock::new(0);
    assert_eq!(clock.step_to_ms(50), 6);
    assert_eq!(clock.time_ms(), 50);
}

#[test]
fn real_dimension_id_routes_medium_table_lookup() {
    let mut table = MediumTable::default();
    let orbit = DimensionId::new("test:orbit").unwrap();
    let overworld = DimensionId::new("test:overworld").unwrap();
    table.set_dimension(orbit.clone(), AtmosphereProfile::vacuum(1.0));
    table.set_dimension(overworld.clone(), AtmosphereProfile::overworld());

    let mut w = World::new(FIXED_DT as f32, Tune::default());
    w.set_medium_field(table);

    w.set_dimension(overworld.clone());
    assert_eq!(w.dimension(), &overworld);
    let sea = w.medium_sample([0.0, 64.0, 0.0], 0);
    assert!(sea.air_density > 0.02);

    w.set_dimension(orbit.clone());
    assert_eq!(w.dimension(), &orbit);
    let vac = w.medium_sample([0.0, 64.0, 0.0], 0);
    assert_eq!(vac.air_density, 0.0);
    assert_eq!(vac.ambient_pressure, 0.0);

    // 确认推进步骤在真空维度下不会产生空气升阻力或崩溃。
    let mut g = Grid::new();
    g.set([0, 0, 0], Cell::part(1.0, 100.0, Part::Wing));
    let id = w
        .add(
            g,
            &Pose {
                at: [0.0, 64.0, 0.0],
                turn: Quat::IDENTITY,
                velocity: [0.0, 0.0, -30.0],
                spin: [0.0; 3],
            },
        )
        .unwrap();
    w.step(&FlatGround);
    let st = w.status(id).unwrap();
    assert_eq!(st.telemetry.rho_air, 0.0);
    assert_eq!(st.telemetry.total_lift, 0.0);
    assert_eq!(st.telemetry.ias, 0.0);
}
