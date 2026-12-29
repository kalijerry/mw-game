//! 搭桥水平进展判定、零帧停滞分类与带坐标错误信息构造。

use crate::bot::Stuck;
use glam::Vec3;
use mw_world::BlockPos;

/// 连续无进展的步数上限（防止卡在墙角、空隙或岩浆边缘无限重试）。
pub(crate) const MAX_STALL_STEPS: u32 = 4;

/// 搭桥水平到达阈值（从当前格中心计算，格）。
pub(super) const BRIDGE_ARRIVE_HORIZ: f32 = 2.2;

/// 计算目标点相对指定格中心的水平距离（格）。
pub(super) fn horiz_dist_from_cell(cell: BlockPos, goal: Vec3) -> f32 {
    let dx = f64::from(goal.x) - (cell.x as f64 + 0.5);
    let dz = f64::from(goal.z) - (cell.z as f64 + 0.5);
    dx.hypot(dz) as f32
}

/// 判断当前距目标的水平距离是否相对历史最佳距离有实质缩短。
pub(crate) fn made_horiz_progress(best_dist: f32, cur_dist: f32) -> bool {
    cur_dist + 0.25 < best_dist
}

/// 更新水平进展跟踪：返回 `(new_best, new_stall_steps, stalled)`。
pub(crate) fn advance_bridge_progress(
    best_dist: f32,
    cur_dist: f32,
    stall_steps: u32,
    max_stall: u32,
) -> (f32, u32, bool) {
    if made_horiz_progress(best_dist, cur_dist) {
        (cur_dist, 0, false)
    } else {
        let next_stall = stall_steps.saturating_add(1);
        (best_dist, next_stall, next_stall >= max_stall)
    }
}

/// `step_bridge` 一次尝试的分类结果。
#[derive(Debug, PartialEq, Eq)]
pub(super) enum StepOutcome {
    /// 已真实推进游戏时间或切换了维度，可重置停滞计数。
    Progressed,
    /// 未推进或报错但尚未达停滞上限。
    Stalled { next_stalls: u32, reason: Stuck },
    /// 超时或达到停滞上限，必须中止并报错。
    Failed(Stuck),
}

pub(super) fn no_frame_stall_msg(label: &str, feet: Vec3, goal: Vec3) -> Stuck {
    let horiz = (goal.x - feet.x).hypot(goal.z - feet.z);
    let dy = goal.y - feet.y;
    format!(
        "{label}未推进帧（目标 {:.3},{:.3},{:.3}，当前 {:.3},{:.3},{:.3}，水平距离 {horiz:.3}，高差 {dy:.3}）",
        goal.x, goal.y, goal.z, feet.x, feet.y, feet.z
    )
}

/// 根据 `bridge_toward` 返回值与是否真实推进帧/切维决定停滞计数更新。
pub(super) fn classify_step_bridge(
    res: Result<(), Stuck>,
    progressed: bool,
    late: bool,
    stalls: u32,
    label: &str,
    feet: Vec3,
    goal: Vec3,
) -> StepOutcome {
    let reason = match res {
        Ok(()) if progressed => return StepOutcome::Progressed,
        Ok(()) => no_frame_stall_msg(label, feet, goal),
        Err(e) => e,
    };
    let next_stalls = stalls.saturating_add(1);
    if late || next_stalls >= MAX_STALL_STEPS {
        StepOutcome::Failed(reason)
    } else {
        StepOutcome::Stalled {
            next_stalls,
            reason,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        advance_bridge_progress, classify_step_bridge, horiz_dist_from_cell, made_horiz_progress,
        StepOutcome, BRIDGE_ARRIVE_HORIZ, MAX_STALL_STEPS,
    };
    use glam::Vec3;
    use mw_world::BlockPos;

    #[test]
    fn horiz_progress_requires_minimum_gain() {
        assert!(made_horiz_progress(10.0, 9.7));
        assert!(!made_horiz_progress(10.0, 9.8));
        assert!(!made_horiz_progress(10.0, 10.5));
    }

    #[test]
    fn bridge_progress_resets_and_stalls_at_cap() {
        let (best, stall, stalled) = advance_bridge_progress(10.0, 9.0, 2, MAX_STALL_STEPS);
        assert_eq!((best, stall, stalled), (9.0, 0, false));
        let mut cur = (best, stall, stalled);
        for step in 1..MAX_STALL_STEPS {
            cur = advance_bridge_progress(cur.0, 9.0, cur.1, MAX_STALL_STEPS);
            assert_eq!(cur, (9.0, step, false));
        }
        cur = advance_bridge_progress(cur.0, 9.0, cur.1, MAX_STALL_STEPS);
        assert_eq!(cur, (9.0, MAX_STALL_STEPS, true));
    }

    #[test]
    fn zero_frame_ok_does_not_reset_stalls_and_fails_with_coords() {
        let feet = Vec3::new(-20.391_314, 46.000_1, 30.229_834);
        let cell = BlockPos::new(-21, 46, 30);
        let goal = Vec3::new(-22.154, 29.0, 31.098);
        let horiz = horiz_dist_from_cell(cell, goal);
        assert!(horiz < BRIDGE_ARRIVE_HORIZ, "horiz={horiz}");
        assert!(feet.distance(goal) > 17.0);

        let mut stalls = 0u32;
        for expected in 1..MAX_STALL_STEPS {
            let out = classify_step_bridge(Ok(()), false, false, stalls, "追击守卫", feet, goal);
            match out {
                StepOutcome::Stalled {
                    next_stalls,
                    reason,
                } => {
                    assert_eq!(next_stalls, expected);
                    assert!(reason.contains("未推进帧"), "{reason}");
                    assert!(reason.contains("-22.154,29.000,31.098"), "{reason}");
                    assert!(reason.contains("-20.391,46.000,30.230"), "{reason}");
                    assert!(reason.contains("-17.000"), "{reason}");
                    stalls = next_stalls;
                }
                other => panic!("预期 Stalled，实际 {other:?}"),
            }
        }
        match classify_step_bridge(Ok(()), false, false, stalls, "追击守卫", feet, goal) {
            StepOutcome::Failed(reason) => {
                assert!(reason.contains("未推进帧"), "{reason}");
                assert!(reason.contains("-22.154,29.000,31.098"), "{reason}");
            }
            other => panic!("预期 Failed，实际 {other:?}"),
        }
    }

    #[test]
    fn progressed_ok_resets_and_err_or_late_fails_bounded() {
        let feet = Vec3::new(-20.0, 46.0, 30.0);
        let goal = Vec3::new(-30.0, 45.0, 30.0);
        assert_eq!(
            classify_step_bridge(Ok(()), true, false, 3, "追击守卫", feet, goal),
            StepOutcome::Progressed
        );
        assert_eq!(
            classify_step_bridge(Ok(()), false, true, 0, "追击守卫", feet, goal),
            StepOutcome::Failed(
                "追击守卫未推进帧（目标 -30.000,45.000,30.000，当前 -20.000,46.000,30.000，水平距离 10.000，高差 -1.000）".into()
            )
        );
        assert_eq!(
            classify_step_bridge(Err("阻挡".into()), true, false, 2, "追击守卫", feet, goal),
            StepOutcome::Stalled {
                next_stalls: 3,
                reason: "阻挡".into()
            }
        );
    }
}
