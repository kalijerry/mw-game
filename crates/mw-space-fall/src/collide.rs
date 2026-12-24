//! 连续轴向扫掠体素碰撞与 `mw-physics` 库仑接触摩擦求解（无擦边幽灵卡滞）。
use crate::math::{block_pos, dot, free_step, len, scale};
use crate::trigger::{is_solid_at, surface_material_at};
use crate::types::{FallingBody, SpaceEnv, REST_STEPS_TO_SETTLE};
use mw_physics::contact::{resolve_material_pair, solve_contact, ContactInput};
use mw_physics::{ContactState, MaterialId};
use mw_space::Grid;
use mw_space_store::Space;
use mw_world::{BlockPos, BlockRegistry};
mod step_body_ops;
pub(crate) use step_body_ops::step_body;

/// 垂直于扫掠方向的内缩容差：严格内部重叠才判定碰撞，彻底杜绝贴墙与 1 格竖井擦边卡滞。
const GRAZE_EPS: f64 = 1e-7;
/// 扫掠端点容差，保证贴面静止（如 `face = 0.0`）时稳定命中支撑面且不抖动。
const FACE_EPS: f64 = 1e-9;
/// 判定单步相对静止的速度阈值（格/秒）。
const STILL_SPEED: f64 = 0.05;
/// 触发法向弹性恢复的最小撞击速度（格/秒），防止贴地微弹跳。
const RESTITUTION_MIN_SPEED: f64 = 0.5;
/// 防止失控速度导致单步扫掠过多格子的上限（格/秒）。
const MAX_SPEED: f64 = 200.0;

/// 单轴扫掠结果。
struct SweepHit {
    moved: f64,
    normal: Option<[i32; 3]>,
    hit_cell: Option<BlockPos>,
}

/// 单步推进后的体状态结论。
pub(crate) enum BodyStep {
    /// 仍在空间内运动或等待停稳。
    Active,
    /// 已连续受压停稳，可尝试原子写回宿主空间。
    ReadyToSettle,
    /// 已越过宿主空间边界，应经 `leave_frame` 交接给外层刚体。
    Exited,
}

/// 沿单一坐标轴 `axis` 对整簇方块执行连续体素扫掠（无穿透、无擦边卡滞）。
fn sweep_axis(
    body: &FallingBody,
    space: &Space,
    grid: &Grid,
    reg: &dyn BlockRegistry,
    axis: usize,
    delta: f64,
) -> SweepHit {
    if !delta.is_finite() || delta.abs() <= 1e-12 {
        return SweepHit {
            moved: 0.0,
            normal: None,
            hit_cell: None,
        };
    }
    let (a1, a2) = match axis {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    };
    let mut best_move = delta;
    let mut hit_normal = None;
    let mut hit_cell = None;

    for cell in &body.cells {
        let p0_1 = body.pos[a1] + f64::from(cell.offset[a1]);
        let p0_2 = body.pos[a2] + f64::from(cell.offset[a2]);
        let lo1 = (p0_1 + GRAZE_EPS).floor() as i32;
        let hi1 = (p0_1 + 1.0 - GRAZE_EPS).floor() as i32;
        let lo2 = (p0_2 + GRAZE_EPS).floor() as i32;
        let hi2 = (p0_2 + 1.0 - GRAZE_EPS).floor() as i32;
        if lo1 > hi1 || lo2 > hi2 {
            continue;
        }
        if delta < 0.0 {
            let face0 = body.pos[axis] + f64::from(cell.offset[axis]);
            let face1 = face0 + best_move;
            let k_start = (face0 - 1.0 + FACE_EPS).floor() as i32;
            let k_end = face1.floor() as i32;
            if k_start < k_end {
                continue;
            }
            'neg: for k in (k_end..=k_start).rev() {
                let stop_face = f64::from(k + 1);
                let allowed = (stop_face - face0).min(0.0);
                if allowed < best_move {
                    break;
                }
                for c1 in lo1..=hi1 {
                    for c2 in lo2..=hi2 {
                        let mut c = [0; 3];
                        c[axis] = k;
                        c[a1] = c1;
                        c[a2] = c2;
                        let bp = space.normalize(block_pos(c));
                        if is_solid_at(space, grid, reg, bp) {
                            best_move = allowed;
                            let mut n = [0; 3];
                            n[axis] = 1;
                            hit_normal = Some(n);
                            hit_cell = Some(bp);
                            break 'neg;
                        }
                    }
                }
            }
        } else {
            let face0 = body.pos[axis] + f64::from(cell.offset[axis]) + 1.0;
            let face1 = face0 + best_move;
            let k_start = (face0 - FACE_EPS).ceil() as i32;
            let k_end = (face1 - FACE_EPS).floor() as i32;
            if k_start > k_end {
                continue;
            }
            'pos: for k in k_start..=k_end {
                let stop_face = f64::from(k);
                let allowed = (stop_face - face0).max(0.0);
                if allowed > best_move {
                    break;
                }
                for c1 in lo1..=hi1 {
                    for c2 in lo2..=hi2 {
                        let mut c = [0; 3];
                        c[axis] = k;
                        c[a1] = c1;
                        c[a2] = c2;
                        let bp = space.normalize(block_pos(c));
                        if is_solid_at(space, grid, reg, bp) {
                            best_move = allowed;
                            let mut n = [0; 3];
                            n[axis] = -1;
                            hit_normal = Some(n);
                            hit_cell = Some(bp);
                            break 'pos;
                        }
                    }
                }
            }
        }
    }

    SweepHit {
        moved: best_move,
        normal: hit_normal,
        hit_cell,
    }
}

/// 按加速度主导轴排序扫掠次序，保证先结算主受压支撑面再按库仑摩擦求解切向滑移。
fn sweep_order(a_local: [f64; 3], dp: [f64; 3]) -> [usize; 3] {
    let mut axes = [1, 0, 2];
    axes.sort_by(|&a, &b| {
        a_local[b]
            .abs()
            .total_cmp(&a_local[a].abs())
            .then_with(|| dp[b].abs().total_cmp(&dp[a].abs()))
            .then_with(|| a.cmp(&b))
    });
    axes
}
