//! 附着空间离环惯性换算、`path_mode` 延续与只减不增额度回归单测（#4013）。
use super::frame_drift::{entry_motion, leave_vel, path_mode, switch_with_budget};
use super::physics;
use super::tests_aboard::rig;
use super::*;
use mw_motion::{Quat, Seat, Time};
use mw_physics::UniformGravity;
use mw_ring::RingShape;
use mw_space_walk::Ring;
use mw_wire::MotionMode;

const ME: PlayerId = PlayerId(1);

fn standard_ring_sample(ms: u64) -> (mw_space::Placed, mw_physics::FrameSample) {
    let shape = RingShape::standard();
    let g = UniformGravity::overworld().magnitude();
    let ring = Ring {
        seat: Seat {
            at: [0.0, shape.radius(), 0.0],
            turn: Quat::IDENTITY,
        },
        drive: Ring::rated_drive(shape, 0, g, false),
    };
    ring.frame_sample_for(shape, Time::from_ms(ms as i64), [0.0, -g, 0.0])
        .unwrap()
}

#[test]
fn leaving_a_spinning_ring_carries_authoritative_velocity_and_never_grows() {
    let (placed, _) = standard_ring_sample(0);
    let local_eye = [0.0, 1.62, 10.0];
    let world_eye = placed.point_out(local_eye);
    let sv = placed.pose.surface_velocity(world_eye);
    let sv_horiz = sv[0].hypot(sv[2]);
    assert!(sv_horiz > 100.0, "standard ring speed={sv_horiz}");

    // 主动行走速度不得滚雪球带出环外：只保留服务端算出的表面速度。
    let active_out = leave_vel(&placed, local_eye, [18.0, 0.0, 0.0], MotionMode::Active);
    assert!(
        (active_out[0] as f64 - sv[0]).abs() < 0.05 && (active_out[2] as f64 - sv[2]).abs() < 0.05,
        "active={active_out:?} sv={sv:?}"
    );

    // 经 switch_with_budget 离开到主世界时，写入只减不增的水平惯性额度。
    let mut budget = Budget::new(0);
    let (mode, vel) = switch_with_budget(
        &mut budget,
        Some((&placed, local_eye)),
        None,
        world_eye,
        ([0.0; 3], MotionMode::Passive),
        (false, [0.0; 3], 0.05),
        22.0,
    );
    assert_eq!(mode, MotionMode::Passive);
    let dt = 0.05_f32;
    let mut ms = 0_u64;
    let full = budget.carry_passive(dt);
    assert!(
        full[0].hypot(full[2]) > 5.0,
        "carry must cover ~113 m/s ring exit: {full:?}"
    );
    // 同向按实测离环速度飞行不耗主动额度；模拟单拍抖动（89ms/36ms）不得误压塌额度。
    let exit_speed = full[0].hypot(full[2]) / dt;
    for dms in [50_u64, 89, 36, 38, 52, 47] {
        ms += dms;
        let d = dms as f32 * 0.001;
        let nominal = [
            exit_speed * d * (full[0] / full[0].hypot(full[2])),
            -0.2,
            exit_speed * d * (full[2] / full[0].hypot(full[2])),
        ];
        // 在 89ms 那一拍按正常 50ms 位移上报（模拟单拍墙钟抖动）。
        let reported = if dms == 89 {
            [full[0], -0.2, full[2]]
        } else {
            nominal
        };
        budget =
            physics::consume_with_passive(&budget, ms, reported, budget.carry_passive(d), false)
                .expect("jittered ring exit must not reject")
                .shrink_carry(reported, d, 22.0);
    }
    // 持续降速满两个收敛窗口（500ms）后额度必须单调下调至 0.6 倍附近且绝不回升。
    let before_slow = budget.carry_passive(dt);
    for _ in 0..10 {
        ms += 50;
        let slow_way = [full[0] * 0.6, -0.2, full[2] * 0.6];
        budget =
            physics::consume_with_passive(&budget, ms, slow_way, budget.carry_passive(dt), false)
                .expect("decelerating carry consumes zero active budget")
                .shrink_carry(slow_way, dt, 22.0);
    }
    let shrunk = budget.carry_passive(dt);
    assert!(
        shrunk[0].hypot(shrunk[2]) <= full[0].hypot(full[2]) * 0.62
            && shrunk[0].hypot(shrunk[2]) <= before_slow[0].hypot(before_slow[2]),
        "carry must shrink on sustained slowdown: full={full:?} before={before_slow:?} shrunk={shrunk:?}"
    );
    // 尝试同向提速超过已收紧的额度：额外部分必须消耗主动额度并最终被拒。
    let mut rejected = false;
    for _ in 0..20 {
        ms += 50;
        let allow = budget.carry_passive(dt);
        let boost = [allow[0] + allow[0].signum() * 35.0 * dt, 0.0, allow[2]];
        let Some(next) = physics::consume_with_passive(&budget, ms, boost, allow, false) else {
            rejected = true;
            break;
        };
        budget = next.shrink_carry(boost, dt, 22.0);
        assert!(
            budget.carry_passive(dt)[0].abs() <= shrunk[0].abs() + 1e-4,
            "carry must never grow"
        );
    }
    assert!(rejected, "超额加速必须被预算拒绝");
    // 降到普通限速以内（22 格/秒，或反向急停）后清零。
    let mut below = budget;
    for _ in 0..6 {
        below = below.shrink_carry([0.5, 0.0, 0.0], dt, 22.0);
    }
    assert_eq!(below.carry_passive(dt), [0.0; 3]);
    let reversed = budget.shrink_carry([-full[0], 0.0, -full[2]], dt, 22.0);
    assert_eq!(reversed.carry_passive(dt), [0.0; 3]);
    let mut reset = Budget::new(0);
    reset.set_carry([vel[0], vel[2]], 22.0);
    assert_ne!(reset.carry_passive(dt), [0.0; 3]);
    assert_eq!(reset.restart(100).carry_passive(dt), [0.0; 3]);
    let _ = switch_with_budget(
        &mut reset,
        None,
        Some(&placed),
        world_eye,
        ([0.0; 3], MotionMode::Passive),
        (false, [0.0; 3], 0.05),
        22.0,
    );
    assert_eq!(reset.carry_passive(dt), [0.0; 3]);
}

#[test]
fn path_mode_keeps_passive_when_leaving_ring_so_counter_slip_grants_zero_carry() -> Result<()> {
    let mut rig = rig(&[], &[])?;
    assert!(rig.ride([0.0; 3])?);
    let (placed, _) = standard_ring_sample(0);
    let eye = placed.point_out([0.0, 1.62, 10.0]);
    let (in_mode, in_vel) = entry_motion(
        None,
        &placed,
        eye,
        [0.0; 3],
        MotionMode::Passive,
        false,
        [0.0; 3],
        0.05,
    );
    assert_eq!(in_mode, MotionMode::Passive);
    rig.st.presence.0.get_mut(&ME).unwrap().mode = in_mode;
    rig.st.presence.0.get_mut(&ME).unwrap().rel_vel = in_vel;
    let mode_leaving = path_mode(&rig.st.presence.0[&ME]);
    assert_eq!(mode_leaving, MotionMode::Passive);
    let mut budget = Budget::new(0);
    let (_, out_vel) = switch_with_budget(
        &mut budget,
        Some((&placed, [0.0, 1.62, 10.0])),
        None,
        eye,
        (in_vel, mode_leaving),
        (false, [0.0; 3], 0.05),
        22.0,
    );
    assert!(out_vel[0].hypot(out_vel[2]) < 0.1, "out_vel={out_vel:?}");
    assert_eq!(budget.carry_passive(0.05), [0.0; 3]);
    rig.st.presence.0.get_mut(&ME).unwrap().pose.aboard = None;
    assert_eq!(path_mode(&rig.st.presence.0[&ME]), MotionMode::Active);
    Ok(())
}
