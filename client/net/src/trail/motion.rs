//! 没有显式运动状态时，从最后两步推出运动模式和相对速度。
use super::Step;
use mw_network::authority::{MotionMode, MotionState};

/// 推出来的速度最大报到这里：服务端拒收自称超过 55 米每秒的整段路。两步挨得太近时
/// 这个推算很不准（半格路隔几毫秒就是上百米每秒），走没走得通仍由服务端按位移核对。
const MAX_INFERRED: f32 = 54.0;

pub(super) fn infer(steps: &[Step]) -> MotionState {
    if steps.len() < 2 {
        return MotionState::default();
    }
    let (prev, last) = (&steps[steps.len() - 2], &steps[steps.len() - 1]);
    let same_space = prev.pose.aboard.map(|a| a.space) == last.pose.aboard.map(|a| a.space);
    let dt = last.at.duration_since(prev.at).as_secs_f32();
    if !same_space || !dt.is_finite() || dt <= 1e-4 {
        return MotionState::default();
    }
    let place = |s: &Step| {
        let aboard = s.pose.aboard.map(|a| a.feet.map(f64::from));
        aboard.unwrap_or(s.pose.feet)
    };
    let (p0, p1) = (place(prev), place(last));
    let raw: [f32; 3] = std::array::from_fn(|i| (p1[i] - p0[i]) as f32 / dt);
    let speed = raw.iter().map(|v| v * v).sum::<f32>().sqrt();
    let keep = (MAX_INFERRED / speed.max(f32::EPSILON)).min(1.0);
    let rel_vel = raw.map(|v| v * keep);
    let mode = if rel_vel.iter().any(|v| v.abs() > 0.05) {
        MotionMode::Active
    } else {
        MotionMode::Passive
    };
    MotionState {
        mode,
        rel_vel,
        constraint_active: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trail::Mark;
    use mw_network::authority::PlayerPose;
    use std::time::{Duration, Instant};

    #[test]
    fn steps_a_few_millis_apart_never_claim_a_refused_speed() {
        let at = Instant::now();
        let step = |sequence, y, ms| Step {
            sequence,
            at: Mark::Wall(at + Duration::from_millis(ms)),
            pose: PlayerPose {
                feet: [0.0, y, 0.0],
                ..Default::default()
            },
            motion: None,
        };
        let told = infer(&[step(1, 82.0, 0), step(2, 81.5, 4)]);
        assert_eq!(told.rel_vel, [0.0, -MAX_INFERRED, 0.0]);
    }

    #[test]
    fn virtual_steps_infer_velocity_from_game_milliseconds() {
        let step = |sequence, x, ms| Step {
            sequence,
            at: Mark::Virtual(ms),
            pose: PlayerPose {
                feet: [x, 64.0, 0.0],
                ..Default::default()
            },
            motion: None,
        };
        let told = infer(&[step(1, 0.0, 100), step(2, 0.25, 150)]);
        assert_eq!(told.mode, MotionMode::Active);
        assert!((told.rel_vel[0] - 5.0).abs() < 1e-3);
    }
}
