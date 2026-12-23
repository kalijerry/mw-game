//! 两个空间姿态之间的线性与最短弧四元数插值（仅供渲染/过渡使用）。
use mw_motion::{Pose, Quat};

/// 在两个姿态之间取一个，`k` 从 0 到 1。
pub(crate) fn between(a: &Pose, b: &Pose, k: f64) -> Pose {
    let dot: f64 = (0..4).map(|i| a.turn.0[i] * b.turn.0[i]).sum();
    // 同一个朝向有正负两种写法，取近的那种。
    let sign = if dot < 0.0 { -1.0 } else { 1.0 };
    let mix = |a: f64, b: f64| a + (b - a) * k;
    let turn: [f64; 4] = std::array::from_fn(|i| mix(a.turn.0[i] * sign, b.turn.0[i]));
    let size = turn.iter().map(|v| v * v).sum::<f64>().sqrt();
    Pose {
        at: std::array::from_fn(|i| mix(a.at[i], b.at[i])),
        turn: if size > 1e-9 {
            Quat(turn.map(|v| v / size))
        } else {
            b.turn
        },
        ..*b
    }
}
