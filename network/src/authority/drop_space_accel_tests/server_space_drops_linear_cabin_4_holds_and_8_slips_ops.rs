//! 从 `drop_space_accel_tests` 拆出：`server_space_drops_linear_cabin_4_holds_and_8_slips`、`server_space_drops_rotating_ring_forwards_analytical_euler_accel`。

use super::*;

#[test]
fn server_space_drops_linear_cabin_4_holds_and_8_slips() {
    let mat = MaterialDef {
        static_friction: 0.5,
        kinetic_friction: 0.3,
        restitution: 0.0,
    };
    let sample = |ax: f64| FrameSample {
        time_ms: 0,
        origin: [0.0; 3],
        gravity_local: [0.0, -10.0, 0.0],
        origin_accel_local: [ax, 0.0, 0.0],
        spin_local: [0.0; 3],
        spin_accel_local: [0.0; 3],
    };
    let (p4, v4) = step_drop_in_env(sample(4.0), mat, None, [500, 125, 500], 10);
    assert!(
        (p4[0] - 0.5).abs() < 0.02 && v4[0].abs() < 0.02,
        "a=4 应跟随：pos={p4:?}, vel={v4:?}"
    );
    let (p8, v8) = step_drop_in_env(sample(8.0), mat, None, [500, 125, 500], 10);
    assert!(
        (v8[0] + 2.5).abs() < 0.05,
        "a=8 相对速度应约 -2.5：vel={v8:?}"
    );
    assert!(
        ((p8[0] - 0.5) + 0.625).abs() < 0.05,
        "a=8 落后应为 0.625±0.05：pos={p8:?}"
    );
}

#[test]
fn server_space_drops_rotating_ring_forwards_analytical_euler_accel() {
    let (_, table) = car_table();
    let mut decks = Decks::default();
    let drive = Drive::steady(0, 0.0, 0.0).retarget(0, 1.0 / 60.0, 10_000);
    let ring = Ring {
        seat: Seat {
            at: [0.0, 100.0, 0.0],
            turn: Quat::IDENTITY,
        },
        drive,
    };
    let key = decks.add_ring(ring, &[(BlockPos::new(0, 0, 0), mw_world::BlockId(1))]);
    let loc = DropLocation::in_space("base:overworld", key);
    let resolver = ServerSpaceDrops::default();
    resolver.sync("base:overworld", &decks, &table, 1_000, [loc.clone()]);

    // 在变速段内多个时刻校验 ServerSpaceDrops::resolve 输出解析角加速度（非 [0; 3]）。
    for ms in [2_500u64, 5_000, 7_500] {
        let (_, env) = resolver.resolve(&loc, ms).expect("ring resolved");
        let (_, rev_s, rev_s2) = drive_deriv(&drive, Time::from_ms(ms as i64));
        assert!(rev_s2.abs() > 1e-4, "应处于非零角加速段");
        let expected_w_z = rev_s * TAU;
        let expected_a_z = rev_s2 * TAU;
        assert!((env.frame.spin_local[2] - expected_w_z).abs() < 1e-6);
        assert!((env.frame.spin_accel_local[2] - expected_a_z).abs() < 1e-6);
    }

    // 半径 R=50、α=0.01 rad/s²、ω=0.2 rad/s（离心 N/m=2.0），切向欧拉加速度 0.5：
    // μs=0.4（上限 0.8 >= 0.5）可跟随；μs=0.1（上限 0.2 < 0.5）打滑。
    let sample = FrameSample {
        time_ms: 0,
        origin: [0.0; 3],
        gravity_local: [0.0; 3],
        origin_accel_local: [0.0; 3],
        spin_local: [0.0, 0.0, 0.2],
        spin_accel_local: [0.0, 0.0, 0.01],
    };
    let x_mm = ((50.0 - DROP_RADIUS - 0.001) * 1000.0).round() as i32;
    let hold_mat = MaterialDef {
        static_friction: 0.4,
        kinetic_friction: 0.2,
        restitution: 0.0,
    };
    let (p_hold, v_hold) = step_drop_in_env(sample, hold_mat, Some(50), [coord(x_mm), 0, 0], 5);
    assert!(
        p_hold[1].abs() < 1e-4 && v_hold[1].abs() < 1e-4,
        "μs=0.4 应跟随旋转站：pos={p_hold:?}, vel={v_hold:?}"
    );
    let slip_mat = MaterialDef {
        static_friction: 0.1,
        kinetic_friction: 0.05,
        restitution: 0.0,
    };
    let (p_slip, v_slip) = step_drop_in_env(sample, slip_mat, Some(50), [coord(x_mm), 0, 0], 5);
    assert!(
        p_slip[1] < -0.005 && v_slip[1] < -0.05,
        "μs=0.1 应受欧拉加速度 0.5 打滑：pos={p_slip:?}, vel={v_slip:?}"
    );

    // 移除大环后再同步：resolve 必须返回 None。
    resolver.sync("base:overworld", &decks, &table, 8_000, []);
    assert!(resolver.resolve(&loc, 8_000).is_none());
}
