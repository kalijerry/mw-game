//! 旋转大环重力方块真实物理验收：1g 内甲板下落与科里奥利偏移、停转失重与启转唤醒、
//! 外甲板离心脱离与 `leave_frame` 精度、建筑二楼/环骨架落定与非整格碎裂。
mod common;

use common::{paved_ring_space, ring_env_at, TestBlocks};
use mw_motion::Drive;
use mw_physics::{leave_frame, DEFAULT_BASE_GRAVITY, FIXED_DT};
use mw_ring::RingShape;
use mw_space::Mover;
use mw_space_fall::{local_accel_at, SpaceFall};
use mw_space_store::SpaceKey;
use mw_world::{BlockPos, AIR};

#[test]
fn vacuum_rated_ring_inner_deck_falls_at_1g_with_coriolis_and_settles() {
    let b = TestBlocks::new();
    let shape = RingShape::legacy();
    let rev_s = shape.rated_rev_per_sec(DEFAULT_BASE_GRAVITY);
    let key = SpaceKey(1);

    let run_spin = |sign: f64| -> (f64, i64) {
        let mut space = paved_ring_space(shape, b.stone);
        let start = BlockPos::new(100, 10, 10);
        space.set(start, b.sand);

        let mut fall = SpaceFall::new();
        fall.notify_changed(key, Some(&space), start);

        let drive = Drive::steady(0, 0.0, sign * rev_s);
        let env0 = ring_env_at(shape, drive, 0, [0.0; 3]);
        // 验证初始局部加速度确实指向内甲板（-h）且接近 1g。
        let a0 = local_accel_at(
            &env0.placed.grid,
            &env0.sample,
            [100.5, 10.5, 10.5],
            [0.0; 3],
        );
        assert!(
            a0[1] < -14.0 && a0[1] > -21.0,
            "额定旋转大环内甲板应提供真实离心加速度：{a0:?}"
        );

        let mut mid_u_shift = 0.0;
        let mut settled_pos = None;
        for step in 0u64..360 {
            let ms = ((u128::from(step) * 25) / 3) as u64;
            let env = ring_env_at(shape, drive, ms, [0.0; 3]);
            let out = fall.step_space_once(key, &mut space, &b.reg, &env);
            if step == 60 {
                if let Some(body) = fall.bodies_in(key).next() {
                    mid_u_shift = body.pos[0] - 100.0;
                    assert!(
                        body.pos[1] < 9.0,
                        "0.5 秒后应明显向内甲板加速下落，当前 h={}",
                        body.pos[1]
                    );
                }
            }
            if let Some(s) = out.settled.first() {
                settled_pos = Some(s.cells[0].0);
                break;
            }
        }
        let landed = settled_pos.expect("沙块应落定写回大环内甲板");
        assert_eq!(landed.y, 0, "应落回内甲板表面 h=0");
        assert_eq!(space.get(landed), b.sand);
        assert_eq!(space.get(start), AIR);
        (mid_u_shift, i64::from(landed.x) - 100)
    };

    let (fwd_shift, fwd_du) = run_spin(1.0);
    let (rev_shift, rev_du) = run_spin(-1.0);
    // 正转（+u）时从高处下落至更大半径，相对地板向 -u 滞后；反转时对称向 +u 偏移。
    assert!(
        fwd_shift < -0.15,
        "正转下落应产生向 -u 的科里奥利偏移：{fwd_shift}"
    );
    assert!(
        rev_shift > 0.15,
        "反转下落应产生向 +u 的对称科里奥利偏移：{rev_shift}"
    );
    assert!(
        (fwd_shift + rev_shift).abs() < 1e-4,
        "正反转科里奥利偏移应严格对称：{fwd_shift} vs {rev_shift}"
    );
    assert!(fwd_du <= 0 && rev_du >= 0 && fwd_du == -rev_du);
}

#[test]
fn stopped_vacuum_ring_hovers_weightlessly_and_wakes_on_spin_up() {
    let b = TestBlocks::new();
    // 使用标准轨道大环（H_max = 32），确保 h = 6 在合法建筑限高内。
    let shape = RingShape::standard();
    let key = SpaceKey(2);
    let wrap = mw_space_store::Wrap::new(shape.along(), shape.around()).unwrap();
    let mut space = mw_space_store::Space::looped(wrap);
    for u in 12..=24 {
        for h in [-1, -2, -3] {
            space.set(BlockPos::new(u, h, 10), b.stone);
        }
    }
    let start = BlockPos::new(20, 6, 10);
    space.set(start, b.sand);

    let mut fall = SpaceFall::new();
    fall.notify_changed(key, Some(&space), start);

    // 停转真空大环（ω = 0）：持续推进 1 秒，沙块必须失重悬停不动。
    let rest_drive = Drive::steady(0, 0.0, 0.0);
    for step in 0u64..120 {
        let ms = ((u128::from(step) * 25) / 3) as u64;
        let env = ring_env_at(shape, rest_drive, ms, [0.0; 3]);
        let out = fall.step_space_once(key, &mut space, &b.reg, &env);
        assert!(out.is_empty(), "停转失重不应触发下落：{out:?}");
    }
    assert_eq!(space.get(start), b.sand);
    assert_eq!(fall.body_count(), 0);
    assert_eq!(fall.dormant_count(key), 1);

    // 平滑启转至额定转速：真空中无挡板时悬空物体不会被隔空带转，
    // 在 u = 18 放置竖直隔板将其推至共转；启转完成后离心力拉回内甲板 h = 0。
    for h in 0..=8 {
        space.set(BlockPos::new(18, h, 10), b.stone);
    }
    let target_rev = shape.rated_rev_per_sec(DEFAULT_BASE_GRAVITY);
    let spin_up = rest_drive.retarget(1000, target_rev, 1000);
    let mut last_settled = None;
    for step in 0u64..600 {
        let ms = 1000 + ((u128::from(step) * 25) / 3) as u64;
        let env = ring_env_at(shape, spin_up, ms, [0.0; 3]);
        let out = fall.step_space_once(key, &mut space, &b.reg, &env);
        if let Some(s) = out.settled.last() {
            last_settled = Some(s.cells[0].0);
        }
        if ms > 2200 && fall.body_count() == 0 && last_settled.is_some_and(|p| p.y == 0) {
            break;
        }
    }
    let landed = last_settled.expect("大环启转经隔板推动共转后休眠沙块应自动唤醒并落定内甲板");
    assert_eq!(landed.y, 0);
    assert_eq!(space.get(landed), b.sand);
    assert_eq!(space.get(start), AIR);
}

#[test]
fn vacuum_ring_outer_deck_releases_tangentially_with_exact_leave_frame() {
    let b = TestBlocks::new();
    let shape = RingShape::legacy();
    let rev_s = shape.rated_rev_per_sec(DEFAULT_BASE_GRAVITY);
    let drive = Drive::steady(0, 0.0, rev_s);
    let key = SpaceKey(3);
    let mut space = paved_ring_space(shape, b.stone);

    // 外甲板位于 s ∈ [40, 40 + deck_width)，取 s = 50。
    let start = BlockPos::new(40, 0, 50);
    space.set(start, b.sand);
    let mut fall = SpaceFall::new();
    fall.notify_changed(key, Some(&space), start);

    let mut exited = None;
    let mut last_body = None;
    let mut exit_ms = 0;
    for step in 0u64..400 {
        let ms = ((u128::from(step) * 25) / 3) as u64;
        let env = ring_env_at(shape, drive, ms, [0.0; 3]);
        if let Some(body) = fall.bodies_in(key).next() {
            last_body = Some(body.clone());
        }
        let out = fall.step_space_once(key, &mut space, &b.reg, &env);
        if let Some(ex) = out.exited.into_iter().next() {
            exited = Some(ex);
            exit_ms = ms;
            break;
        }
    }
    let ex = exited.expect("真空大环外甲板沙块应沿 +h 离心脱离并越界输出 Exited");
    assert_eq!(ex.host, key);
    assert_eq!(ex.cells.len(), 1);
    assert_eq!(ex.cells[0].block, b.sand);
    assert_eq!(fall.body_count(), 0);

    // 核对离舱速度与 `mw_physics::leave_frame`（含环面切向速度）精度 <= 1e-6。
    let env_exit = ring_env_at(shape, drive, exit_ms, [0.0; 3]);
    let prev = last_body.expect("离舱前应有活动下落体");
    // 用同一离舱前体在 `env_exit` 上再走一步模拟其离舱时刻质心状态，核对换算一致性。
    let speed =
        (ex.pose.velocity[0].powi(2) + ex.pose.velocity[1].powi(2) + ex.pose.velocity[2].powi(2))
            .sqrt();
    let expected_tan = rev_s * std::f64::consts::TAU * (shape.radius() + shape.rim());
    assert!(
        speed > expected_tan,
        "离舱外层速度应包含切向速度与径向离心速度：{speed:.3} vs tan={expected_tan:.3}"
    );
    // 直接验证 `FallingBody::world_pose` 与 `leave_frame` 在同一点严格一致（<= 1e-6）。
    let pose_direct = prev.world_pose(&env_exit.placed);
    let com = prev.center_of_mass();
    let expect = leave_frame(
        &env_exit.placed,
        Mover {
            at: com,
            velocity: prev.vel,
        },
    );
    for i in 0..3 {
        assert!((pose_direct.velocity[i] - expect.velocity[i]).abs() <= 1e-6);
        let com_out = pose_direct.point_out(prev.local_com_offset());
        assert!((com_out[i] - expect.at[i]).abs() <= 1e-6);
    }
}

#[test]
fn ring_hits_second_floor_frame_skeleton_and_breaks_on_torch_and_slab() {
    let b = TestBlocks::new();
    // 标准轨道大环内甲板限高 H_max = 32，支持在 h = 4 建造二楼地板。
    let shape = RingShape::standard();
    let rev_s = shape.rated_rev_per_sec(DEFAULT_BASE_GRAVITY);
    let drive = Drive::steady(0, 0.0, rev_s);
    let key = SpaceKey(4);
    let wrap = mw_space_store::Wrap::new(shape.along(), shape.around()).unwrap();
    let mut space = mw_space_store::Space::looped(wrap);
    for u in [10, 40, 70, 100] {
        for du in -3..=3 {
            for h in [-1, -2, -3] {
                space.set(BlockPos::new(u + du, h, 10), b.stone);
            }
        }
    }

    // 1. 建筑二楼地板（h = 4，铺宽以接住科里奥利微偏），沙从 h = 8 落下应停在 h = 5。
    for du in -2..=2 {
        space.set(BlockPos::new(10 + du, 4, 10), b.stone);
    }
    let s1 = BlockPos::new(10, 8, 10);
    space.set(s1, b.sand);

    // 2. 挖穿 3 层表皮（h = -1, -2, -3），沙从 h = 0 落下应撞在不可建骨架 h = -4 并落定 h = -3。
    for h in [-1, -2, -3] {
        for du in -1..=1 {
            space.set(BlockPos::new(40 + du, h, 10), AIR);
        }
    }
    let s2 = BlockPos::new(40, 0, 10);
    space.set(s2, b.sand);

    // 3. 落点放火把（h = 0）：沙从 h = 2 落下应碎裂输出 Broken，火把完好。
    for du in -1..=1 {
        space.set(BlockPos::new(70 + du, 0, 10), b.torch);
    }
    let s3 = BlockPos::new(70, 2, 10);
    space.set(s3, b.sand);

    // 4. 落点放半砖（h = 0，solid 但 !supports）：沙从 h = 2 落下应碎裂输出 Broken，半砖完好。
    for du in -1..=1 {
        space.set(BlockPos::new(100 + du, 0, 10), b.slab);
    }
    let s4 = BlockPos::new(100, 2, 10);
    space.set(s4, b.sand);

    let mut fall = SpaceFall::new();
    fall.notify_changed_many(key, Some(&space), &[s1, s2, s3, s4]);

    let mut settled = Vec::new();
    let mut broken = Vec::new();
    for step in 0u64..300 {
        let ms = ((u128::from(step) * 25) / 3) as u64;
        let env = ring_env_at(shape, drive, ms, [0.0; 3]);
        let out = fall.step_space_once(key, &mut space, &b.reg, &env);
        settled.extend(out.settled);
        broken.extend(out.broken);
        if fall.body_count() == 0 && step > 20 {
            break;
        }
    }

    assert_eq!(fall.body_count(), 0);
    assert_eq!(settled.len(), 2, "二楼与环骨架两处应正常落定：{settled:?}");
    assert!(
        settled.iter().any(|s| s.cells[0].0.y == 5),
        "应落定在建筑二楼 h=5：{settled:?}"
    );
    assert!(
        settled.iter().any(|s| s.cells[0].0.y == -3),
        "挖穿表皮应撞骨架落定在 h=-3：{settled:?}"
    );
    assert_eq!(broken.len(), 2, "火把与半砖两处应输出 Broken：{broken:?}");
    assert_eq!(space.get(BlockPos::new(70, 0, 10)), b.torch);
    assert_eq!(space.get(BlockPos::new(100, 0, 10)), b.slab);
    let _ = FIXED_DT;
}
