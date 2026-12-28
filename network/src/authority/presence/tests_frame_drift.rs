//! 附着空间参考系被动滑移上限、上环初速度、跨维 `let_go_adrift` 守卫与反作弊边界单测（#4013）。
use super::frame_drift::{entry_motion, frame_passive_cap, passive_drift_placed};
use super::physics;
use super::tests_aboard::rig;
use super::*;
use mw_motion::{Quat, Seat, Time};
use mw_physics::UniformGravity;
use mw_ring::RingShape;
use mw_space::Grid;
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
fn frame_passive_cap_stays_strict_when_stationary_and_tracks_ring_surface_speed() {
    let shape = RingShape::standard();
    let rest = mw_space::Placed {
        grid: Grid::Ring(shape),
        pose: mw_motion::Pose::REST,
    };
    assert_eq!(frame_passive_cap(&rest, [0.0, 0.0, 10.0]), 64.0);

    let (placed, _) = standard_ring_sample(0);
    let cap = frame_passive_cap(&placed, [0.0, 0.0, 10.0]);
    let expected = (shape.inner_deck_radius() * UniformGravity::overworld().magnitude()).sqrt();
    assert!(
        (f64::from(cap) - expected).abs() < 0.5,
        "cap={cap} expected={expected}"
    );
    assert!(cap <= mw_wire::MAX_REL_SPEED);
}

#[test]
fn entry_motion_derives_authoritative_ring_slip_even_from_active_mode() {
    let (placed, _) = standard_ring_sample(0);
    let eye = placed.point_out([0.0, 1.62, 10.0]);
    let (mode, vel) = entry_motion(
        None,
        &placed,
        eye,
        [20.0, 0.0, 0.0],
        MotionMode::Active,
        false,
        [0.0; 3],
        0.05,
    );
    assert_eq!(mode, MotionMode::Passive);
    assert!(
        vel[0] < -110.0 && vel[0] > -115.0,
        "主动行走速度不得带入，只减一次环面速度：{vel:?}"
    );
    assert!(vel[1].abs() < 1e-3 && vel[2].abs() < 1e-3);

    // 静止参考系不凭空赠送被动滑移速度。
    let rest = mw_space::Placed {
        grid: Grid::Ring(RingShape::standard()),
        pose: mw_motion::Pose::REST,
    };
    let (rest_mode, rest_vel) = entry_motion(
        None,
        &rest,
        [0.0, 1.62, 10.0],
        [30.0, 0.0, 0.0],
        MotionMode::Active,
        false,
        [0.0; 3],
        0.05,
    );
    assert_eq!(rest_mode, MotionMode::Passive);
    assert_eq!(rest_vel, [0.0; 3]);
}

#[test]
fn passive_drift_placed_allows_ring_deceleration_and_rejects_cheating_boost() {
    let (placed, sample) = standard_ring_sample(0);
    let pos = [0.0f32, 0.0, 10.0];
    let eye = placed.point_out([0.0, 1.62, 10.0]);
    let (mut mode, mut vel) = entry_motion(
        None,
        &placed,
        eye,
        [0.0; 3],
        MotionMode::Passive,
        false,
        [0.0; 3],
        0.05,
    );
    let mut budget = Budget::new(0);
    let mut ms = 0u64;
    let dt = 0.05f32;
    for _ in 0..10 {
        ms += 50;
        let passive = passive_drift_placed(&placed, &sample, pos, vel, mode, dt);
        assert!(
            passive[0] < vel[0] * dt * 0.99,
            "应按真实环面速度抵扣：vel={vel:?} passive={passive:?}"
        );
        // 模拟摩擦减速（同向略慢于被动滑移）：零主动额度消耗。
        let way = [passive[0] * 0.96, 0.0, 0.0];
        budget = physics::consume_with_passive(&budget, ms, way, passive, false)
            .expect("ring friction slip must consume zero active budget");
        (mode, vel) = physics::infer_motion(false, false, way, passive, dt);
        assert_eq!(mode, MotionMode::Passive);
    }
    // 同向持续额外加速超出主动预算上限（22 格/秒）耗尽信用后必须拒绝。
    let mut rejected = false;
    for _ in 0..10 {
        ms += 50;
        let passive = passive_drift_placed(&placed, &sample, pos, vel, mode, dt);
        let cheat_way = [passive[0] - 40.0 * dt, 0.0, 0.0];
        let Some(next) = physics::consume_with_passive(&budget, ms, cheat_way, passive, false)
        else {
            rejected = true;
            break;
        };
        budget = next;
        (mode, vel) = physics::infer_motion(false, false, cheat_way, passive, dt);
    }
    assert!(rejected, "同向持续额外加速必须被预算拒绝");
}

#[test]
fn let_go_adrift_skips_players_in_other_dimensions() -> Result<()> {
    let mut rig = rig(&[], &[])?;
    assert!(rig.ride([0.0; 3])?);
    let saved = rig.st.presence.0[&ME].pose.aboard;
    assert!(saved.is_some());

    // 模拟 tick_extra 切到另一个维度：self.route.cur_dim 改变，玩家仍处于原维度，不得误清 aboard。
    let prev_dim = std::mem::replace(
        &mut rig.st.route.cur_dim,
        crate::dimension::DimensionId::parse("expedition:other").unwrap(),
    );
    rig.st.let_go_adrift();
    assert_eq!(
        rig.st.presence.0[&ME].pose.aboard, saved,
        "其他维度不得清掉主维度玩家的大环附着"
    );
    rig.st.route.cur_dim = prev_dim;
    rig.st.let_go_adrift();
    assert_eq!(rig.st.presence.0[&ME].pose.aboard, saved);
    Ok(())
}
