//! 载具参考系（自由落体/急加速/侧倾）、贴墙与 1 格竖井无擦边卡滞、存档编解码往返与确定性测试。
mod common;

use common::TestBlocks;
use mw_motion::{Pose, Quat};
use mw_physics::{FrameSample, DEFAULT_BASE_GRAVITY, FIXED_DT};
use mw_space::{Grid, Placed};
use mw_space_fall::{decode_v1, encode_v1, CodecError, SpaceEnv, SpaceFall};
use mw_space_store::{Space, SpaceKey};
use mw_world::{BlockPos, AIR};

fn straight_env(
    pose: Pose,
    sample: FrameSample,
    bounds: Option<([i32; 3], [i32; 3])>,
) -> SpaceEnv<'static> {
    let env = SpaceEnv::new(
        Placed {
            grid: Grid::Straight,
            pose,
        },
        sample,
    );
    match bounds {
        Some((lo, hi)) => env.with_bounds(lo, hi),
        None => env,
    }
}

#[test]
fn free_falling_vehicle_hovers_and_tilted_or_accelerating_vehicle_moves_physically() {
    let b = TestBlocks::new();
    let key = SpaceKey(10);

    // 1. 自由落体飞船（a0 = g）：挖空下方后沙块保持失重悬停。
    let mut ship = Space::default();
    let p = BlockPos::new(2, 3, 2);
    ship.set(p, b.sand);
    let mut fall = SpaceFall::new();
    fall.notify_changed(key, Some(&ship), p);
    let freefall = FrameSample {
        time_ms: 0,
        origin: [0.0; 3],
        gravity_local: [0.0, -DEFAULT_BASE_GRAVITY, 0.0],
        origin_accel_local: [0.0, -DEFAULT_BASE_GRAVITY, 0.0],
        spin_local: [0.0; 3],
        spin_accel_local: [0.0; 3],
    };
    let env_ff = straight_env(Pose::REST, freefall, Some(([0, 0, 0], [5, 5, 5])));
    for _ in 0..120 {
        let out = fall.step_space_once(key, &mut ship, &b.reg, &env_ff);
        assert!(out.is_empty());
    }
    assert_eq!(ship.get(p), b.sand);

    // 2. 90° 侧倾载具（g_local 指向 +X）：沙块沿 +X 落向舱壁 x = 5 并落定在 x = 4。
    for y in 0..=5 {
        for z in 0..=5 {
            ship.set(BlockPos::new(5, y, z), b.stone);
        }
    }
    let tilted = FrameSample::stationary(1000, [DEFAULT_BASE_GRAVITY, 0.0, 0.0]);
    let env_tilt = straight_env(Pose::REST, tilted, Some(([0, 0, 0], [5, 5, 5])));
    let mut settled = None;
    for _ in 0..240 {
        let out = fall.step_space_once(key, &mut ship, &b.reg, &env_tilt);
        if let Some(s) = out.settled.first() {
            settled = Some(s.cells[0].0);
            break;
        }
    }
    assert_eq!(settled, Some(BlockPos::new(4, 3, 2)));
    assert_eq!(ship.get(BlockPos::new(4, 3, 2)), b.sand);

    // 3. 急加速载具（a0_local = [+25, 0, 0], g_local = [0, -20, 0]）：切向惯性 25 > μs * 20，
    //    甲板上无挡板的沙块突破静摩擦向 -X 滑动并越出船尾输出 Exited（叠加船速）。
    let mut deck = Space::default();
    for x in 0..=4 {
        deck.set(BlockPos::new(x, 0, 0), b.stone);
    }
    let on_deck = BlockPos::new(2, 1, 0);
    deck.set(on_deck, b.sand);
    let mut fall2 = SpaceFall::new();
    fall2.notify_changed(key, Some(&deck), on_deck);
    let accel_sample = FrameSample {
        time_ms: 0,
        origin: [10.0, 20.0, 0.0],
        gravity_local: [0.0, -DEFAULT_BASE_GRAVITY, 0.0],
        origin_accel_local: [25.0, 0.0, 0.0],
        spin_local: [0.0; 3],
        spin_accel_local: [0.0; 3],
    };
    let ship_pose = Pose {
        at: [10.0, 20.0, 0.0],
        turn: Quat::IDENTITY,
        velocity: [30.0, 0.0, 0.0],
        spin: [0.0; 3],
    };
    let env_acc = straight_env(ship_pose, accel_sample, Some(([0, 0, 0], [4, 3, 0])));
    let mut exited = None;
    for _ in 0..360 {
        let out = fall2.step_space_once(key, &mut deck, &b.reg, &env_acc);
        if let Some(ex) = out.exited.into_iter().next() {
            exited = Some(ex);
            break;
        }
    }
    let ex = exited.expect("急加速甲板突破静摩擦后沙块应滑离船尾并输出 Exited");
    // 相对甲板向 -X 滑动，故外层 X 速度应小于船速 30.0。
    assert!(
        ex.pose.velocity[0] < 30.0 && ex.pose.velocity[0] > 0.0,
        "外层速度应为船速叠加相对滑移速度：{:?}",
        ex.pose.velocity
    );
}

#[test]
fn wall_flush_and_one_block_shaft_fall_without_grazing_snag() {
    let b = TestBlocks::new();
    let key = SpaceKey(11);
    let mut space = Space::default();
    // 构造 4 面合围的 1×1 竖井（x=0, z=0 为空通道，四壁 y=0..=20 为实心石块，底 y=-1 封底）。
    space.set(BlockPos::new(0, -1, 0), b.stone);
    for y in 0..=20 {
        for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            space.set(BlockPos::new(x, y, z), b.stone);
        }
    }
    // 竖井顶部放 3 格沙柱（y=18,19,20）。
    for y in 18..=20 {
        space.set(BlockPos::new(0, y, 0), b.sand);
    }

    let mut fall = SpaceFall::new();
    fall.notify_changed(key, Some(&space), BlockPos::new(0, 18, 0));
    let g = 20.0;
    let env = straight_env(Pose::REST, FrameSample::stationary(0, [0.0, -g, 0.0]), None);

    // 前 60 步（0.5 秒）应严格符合 120 Hz 半隐式欧拉自由落体，零横向偏移、零擦边减速。
    for step in 1..=60 {
        fall.step_space_once(key, &mut space, &b.reg, &env);
        let body = fall.bodies_in(key).next().expect("沙柱应仍在竖井中下落");
        assert!(
            body.pos[0].abs() < 1e-9 && body.pos[2].abs() < 1e-9,
            "步 {step} 不得产生横向擦边弹偏：{:?}",
            body.pos
        );
        let expect_vy = -g * (step as f64) * FIXED_DT;
        assert!(
            (body.vel[1] - expect_vy).abs() < 1e-6,
            "步 {step} 竖直速度不应被四壁擦边减速：got={}, expect={expect_vy}",
            body.vel[1]
        );
    }

    // 继续推进至落底，3 格沙柱应完整落定在 y=0, 1, 2。
    let mut settled = false;
    for _ in 0..300 {
        let out = fall.step_space_once(key, &mut space, &b.reg, &env);
        if !out.settled.is_empty() {
            settled = true;
            break;
        }
    }
    assert!(settled);
    for y in 0..=2 {
        assert_eq!(space.get(BlockPos::new(0, y, 0)), b.sand);
    }
    for y in 18..=20 {
        assert_eq!(space.get(BlockPos::new(0, y, 0)), AIR);
    }
}

#[test]
fn codec_round_trip_preserves_velocity_and_determinism() {
    let b = TestBlocks::new();
    let key = SpaceKey(12);
    let env = straight_env(
        Pose::REST,
        FrameSample::stationary(0, [0.0, -DEFAULT_BASE_GRAVITY, 0.0]),
        None,
    );

    let build_scene = || {
        let mut space = Space::default();
        space.set(BlockPos::new(0, 0, 0), b.stone);
        space.set(BlockPos::new(0, 12, 0), b.sand);
        let mut fall = SpaceFall::new();
        fall.notify_changed(key, Some(&space), BlockPos::new(0, 12, 0));
        (space, fall)
    };

    // 基线：连续推进 120 步（不中途存读档）。
    let (mut space_ref, mut fall_ref) = build_scene();
    for _ in 0..120 {
        fall_ref.step_space_once(key, &mut space_ref, &b.reg, &env);
    }

    // 对照：第 45 步（下落途中非零速度）编码再解码，继续推进剩余 75 步，结果必须位级一致。
    let (mut space_rt, mut fall_rt) = build_scene();
    for _ in 0..45 {
        fall_rt.step_space_once(key, &mut space_rt, &b.reg, &env);
    }
    let mid_before = fall_rt.bodies_in(key).next().unwrap().clone();
    assert!(mid_before.vel[1] < -5.0, "读档前应处于高速下落中");

    let encoded = encode_v1(&fall_rt, &b.reg).expect("编码成功");
    let mut restored = decode_v1(&encoded, &b.reg).expect("解码成功");
    let mid_after = restored.bodies_in(key).next().unwrap().clone();
    assert_eq!(mid_before, mid_after, "存档往返必须完整保留位姿与速度");

    for _ in 0..75 {
        restored.step_space_once(key, &mut space_rt, &b.reg, &env);
    }
    assert_eq!(
        fall_ref.bodies().collect::<Vec<_>>(),
        restored.bodies().collect::<Vec<_>>()
    );
    assert_eq!(space_ref.cells(), space_rt.cells());

    // 校验异常存档字节被安全拒绝。
    assert_eq!(decode_v1(b"BAD!", &b.reg), Err(CodecError::BadHeader));
    let mut bad_ver = encoded.clone();
    bad_ver[4] = 99;
    assert_eq!(
        decode_v1(&bad_ver, &b.reg),
        Err(CodecError::UnsupportedVersion(99))
    );
    assert_eq!(
        decode_v1(&encoded[..encoded.len() - 1], &b.reg),
        Err(CodecError::Truncated)
    );

    // 验证不同时间步切分经 `advance_space_to` 推进到同一游戏时刻位级一致。
    let (mut s_a, mut f_a) = build_scene();
    let (mut s_b, mut f_b) = build_scene();
    f_a.reset_space_clock(key, 0);
    f_b.reset_space_clock(key, 0);
    for t in (50..=500).step_by(50) {
        f_a.advance_space_to(key, &mut s_a, &b.reg, t, |_| env);
    }
    for t in (16..=496).step_by(16).chain(std::iter::once(500)) {
        f_b.advance_space_to(key, &mut s_b, &b.reg, t, |_| env);
    }
    assert_eq!(
        f_a.bodies().collect::<Vec<_>>(),
        f_b.bodies().collect::<Vec<_>>(),
        "不同帧率切分经 120 Hz 时钟到达同一时刻必须位级一致"
    );
}

#[test]
fn moderate_tangent_accel_inside_static_cone_holds_without_uphill_drift() {
    let b = TestBlocks::new();
    let key = SpaceKey(13);
    let mut space = Space::default();
    for x in -2..=10 {
        space.set(BlockPos::new(x, 0, 0), b.stone);
    }
    let start = BlockPos::new(1, 2, 0);
    space.set(start, b.sand);

    // 默认配对 μs_eff ≈ 0.822、μk_eff ≈ 0.671；a_t = 12 落在 (0.5*μs*a_n, μk*a_n) 内，
    // 验证不重复计入切向冲量，着陆后不出现反向（上坡）速度并能平稳落定。
    let env = straight_env(
        Pose::REST,
        FrameSample::stationary(0, [12.0, -20.0, 0.0]),
        None,
    );
    let mut fall = SpaceFall::new();
    fall.notify_changed(key, Some(&space), start);

    let (mut settled, mut prev_x) = (None, 1.0_f64);
    for _ in 0..480 {
        let out = fall.step_space_once(key, &mut space, &b.reg, &env);
        if let Some(body) = fall.bodies_in(key).next() {
            assert!(body.vel[0] >= -1e-9, "不得出现上坡速度：{:?}", body.vel);
            assert!(body.pos[0] >= prev_x - 1e-9, "不得上坡漂移：{:?}", body.pos);
            prev_x = body.pos[0];
        }
        if let Some(s) = out.settled.first() {
            settled = Some(s.cells[0].0);
            break;
        }
    }
    let landed = settled.expect("静摩擦锥内着陆后应平稳落定");
    assert_eq!(landed.y, 1);
    assert!(landed.x >= 1 && space.get(landed) == b.sand);
}
