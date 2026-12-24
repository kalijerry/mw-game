//! 从 `deck_physics` 拆出：`rotating_inner_wall_release_keeps_exact_tangential_speed`、`hand_release_radius_throw_and_midair_ring_stop_reverse`。

use super::*;

#[test]
fn rotating_inner_wall_release_keeps_exact_tangential_speed() {
    let radius = 50.0f64;
    let omega = 0.2f64;
    let spin = [0.0, 0.0, omega];
    let frame = FrameSample {
        time_ms: 0,
        origin: [0.0; 3],
        gravity_local: [0.0; 3],
        origin_accel_local: [0.0; 3],
        spin_local: spin,
        spin_accel_local: [0.0; 3],
    };
    let m = mat(0.9, 0.75);
    let env = exact_env(frame, m, "test:hull");
    let wall = CylinderWall {
        wall_x: 51,
        surface_mat: m,
    };
    let mut d = Drops::new();
    let id = d.spawn([51.0 - R, 0.0, 0.0], [0.0; 3], 1, 1, 0.0).unwrap();
    for _ in 0..60 {
        d.tick_with_env(FIXED_DT as f32, &env, &wall, &stack_64);
    }
    let resting = d.get(id).unwrap();
    assert!(resting.vel[0].abs() < 1e-5 && resting.vel[1].abs() < 1e-5);

    let v_surf = corotating_tangent_vel(spin, [radius, 0.0, 0.0]);
    assert!((v_surf[1] - 10.0).abs() < 1e-9);
    let v_outer = release_to_outer_vel([0.0; 3], v_surf);
    assert!((v_outer[1] - 10.0).abs() < 1e-9);
    let v_back = enter_from_outer_vel(v_outer, v_surf);
    assert!(v_back.iter().all(|c| c.abs() < 1e-9));

    let outer_env = DropEnv::vacuum(FrameSample::stationary(0, [0.0; 3]));
    let empty = Platform::flat(-100, m);
    let mut free = Drops::new();
    let fid = free
        .spawn(
            [radius, 0.0, 0.0],
            [v_outer[0] as f32, v_outer[1] as f32, v_outer[2] as f32],
            1,
            1,
            0.0,
        )
        .unwrap();
    for _ in 0..60 {
        free.tick_with_env(FIXED_DT as f32, &outer_env, &empty, &stack_64);
    }
    let after = free.get(fid).unwrap();
    assert!(
        (after.pos[1] - 5.0).abs() <= 0.05,
        "脱离后 0.5 s 切向位移应为 5 ± 0.05，实际={}",
        after.pos[1]
    );
}

#[test]
fn hand_release_radius_throw_and_midair_ring_stop_reverse() {
    let omega = 0.2f64;
    let hand_r = 48.0f64; // 实际出手点半径为 48 格，不能误套脚下甲板半径 50 格。
    let spin = [0.0, 0.0, omega];
    let hand_offset = [hand_r, 0.0, 0.0];

    // 静止站立抛掷：相对切向分量 0 / +5 / -5 -> 外层切向初速 9.6 / 14.6 / 4.6。
    for (dv_t, want_t) in [(0.0, 9.6), (5.0, 14.6), (-5.0, 4.6)] {
        let v0 = release_throw_vel_outer([0.0; 3], spin, hand_offset, [0.0; 3], [0.0, dv_t, 0.0]);
        assert!((v0[1] - want_t).abs() < 1e-9, "dv_t={dv_t}: got {}", v0[1]);
    }
    // 顺逆向跑动时抛掷，计入玩家相对速度 v_rel。
    for (v_rel_t, want_t) in [(3.0, 17.6), (-3.0, 11.6)] {
        let v0 = release_throw_vel_outer(
            [0.0; 3],
            spin,
            hand_offset,
            [0.0, v_rel_t, 0.0],
            [0.0, 5.0, 0.0],
        );
        assert!((v0[1] - want_t).abs() < 1e-9);
    }
    // 脱手后在空中按惯性系直线飞行，即使环中途停转或反转也不受拖曳。
    let v0 = release_throw_vel_outer([0.0; 3], spin, hand_offset, [0.0; 3], [-2.0, 5.0, 0.0]);
    let outer_env = DropEnv::vacuum(FrameSample::stationary(0, [0.0; 3]));
    let empty = Platform::flat(-100, mat(0.9, 0.75));
    let mut drops = Drops::new();
    let v0_f = [v0[0] as f32, v0[1] as f32, v0[2] as f32];
    let id = drops.spawn([hand_r, 0.0, 0.0], v0_f, 1, 1, 0.0).unwrap();
    for _ in 0..120 {
        drops.tick_with_env(FIXED_DT as f32, &outer_env, &empty, &stack_64);
    }
    let after = drops.get(id).unwrap();
    assert!((after.pos[0] - (hand_r - 2.0)).abs() < 1e-3);
    assert!((after.pos[1] - 14.6).abs() < 1e-2);
    assert!((after.vel[1] - 14.6).abs() < 1e-5);
}
