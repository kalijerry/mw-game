//! 没有显式运动状态时，从最后两步推出运动模式和相对速度。
use super::Step;
use mw_network::authority::{MotionMode, MotionState, MAX_REL_SPEED};

pub(super) fn infer(steps: &[Step]) -> MotionState {
    if steps.len() < 2 {
        return MotionState::default();
    }
    let (prev, last) = (&steps[steps.len() - 2], &steps[steps.len() - 1]);
    let same_space = prev.pose.aboard.map(|a| a.space) == last.pose.aboard.map(|a| a.space);
    let dt = last.at.saturating_duration_since(prev.at).as_secs_f32();
    if !same_space || !dt.is_finite() || dt <= 1e-4 {
        return MotionState::default();
    }
    let place = |s: &Step| {
        let aboard = s.pose.aboard.map(|a| a.feet.map(f64::from));
        aboard.unwrap_or(s.pose.feet)
    };
    let (p0, p1) = (place(prev), place(last));
    let rel_vel: [f32; 3] =
        std::array::from_fn(|i| ((p1[i] - p0[i]) as f32 / dt).clamp(-MAX_REL_SPEED, MAX_REL_SPEED));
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
