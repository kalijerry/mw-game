//! 随体参考系局部加速度采样、弯曲环面无接触步进与三维矢量运算。
use mw_coord::{coord, delta};
use mw_physics::{frame_accel, project_to_grid, restore_ring_state, FrameSample};
use mw_ring::{Cell as RingCell, Flat};
use mw_space::{Grid, Mover};
use mw_world::BlockPos;

/// 参考系变化唤醒阈值：重力、平动加速度、角速度或角加速度任一项变化超过该值即唤醒休眠方块。
const SAMPLE_CHANGE_EPS: f64 = 1e-4;

#[inline]
pub(crate) fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
pub(crate) fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
pub(crate) fn scale(v: [f64; 3], s: f64) -> [f64; 3] {
    [v[0] * s, v[1] * s, v[2] * s]
}

#[inline]
pub(crate) fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
pub(crate) fn len_sq(v: [f64; 3]) -> f64 {
    dot(v, v)
}

#[inline]
pub(crate) fn len(v: [f64; 3]) -> f64 {
    len_sq(v).sqrt()
}

#[inline]
pub(crate) fn all_finite(v: [f64; 3]) -> bool {
    v.iter().all(|c| c.is_finite())
}

/// 在给定网格（直格或弯曲环面）与参考系样本下，采样局部格子正交轴上的真实无接触加速度（格/秒²）。
///
/// - 直格空间直接调用 `mw_physics::frame_accel`；
/// - 弯曲环面先经 `restore_ring_state` 还原真实半径与直角基底，调用 `frame_accel` 后再投回
///   当地正交基底 `[along, up, around]`，完整包含外层重力、离心、科里奥利与欧拉项。
#[must_use]
pub fn local_accel_at(grid: &Grid, sample: &FrameSample, pos: [f64; 3], vel: [f64; 3]) -> [f64; 3] {
    match grid {
        Grid::Straight => frame_accel(sample, pos, vel),
        Grid::Ring(_) => {
            let phys = restore_ring_state(
                grid,
                Mover {
                    at: pos,
                    velocity: vel,
                },
            );
            let a_phys = frame_accel(sample, phys.pos_local, phys.vel_local);
            phys.axes.map(|axis| dot(a_phys, axis))
        }
    }
}

/// 无接触状态下推进一个固定步长 `dt`，返回 `(dp_grid, v_free_local, a_local)`。
///
/// 弯曲环面在环心物理直角系内按半隐式欧拉积分，再经 `project_to_grid` 与 `RingShape::delta`
/// 求出无接缝跳变的局部格子位移 `dp_grid`。
pub(crate) fn free_step(
    grid: &Grid,
    sample: &FrameSample,
    com: [f64; 3],
    vel: [f64; 3],
    dt: f64,
) -> ([f64; 3], [f64; 3], [f64; 3]) {
    match grid {
        Grid::Straight => {
            let a = frame_accel(sample, com, vel);
            let v1 = add(vel, scale(a, dt));
            let dp = scale(v1, dt);
            (dp, v1, a)
        }
        Grid::Ring(shape) => {
            let phys = restore_ring_state(
                grid,
                Mover {
                    at: com,
                    velocity: vel,
                },
            );
            let a_phys = frame_accel(sample, phys.pos_local, phys.vel_local);
            let a_local = phys.axes.map(|axis| dot(a_phys, axis));
            let v_phys1 = add(phys.vel_local, scale(a_phys, dt));
            let p_phys1 = add(phys.pos_local, scale(v_phys1, dt));
            let next = project_to_grid(grid, p_phys1, v_phys1);
            let d = shape.delta(
                Flat {
                    u: com[0],
                    h: com[1],
                    s: com[2],
                },
                Flat {
                    u: next.at[0],
                    h: next.at[1],
                    s: next.at[2],
                },
            );
            let dp = [d.u, d.h, d.s];
            if all_finite(dp) && all_finite(next.velocity) {
                (dp, next.velocity, a_local)
            } else {
                let v1 = add(vel, scale(a_local, dt));
                let pace = grid.pace(com, v1);
                (scale(pace, dt), v1, a_local)
            }
        }
    }
}

/// 返回矢量 `v` 绝对值最大的主坐标轴单位整数方向；零矢量返回 `None`。
///
/// 同值时按 `Y -> X -> Z` 确定性决胜。
#[must_use]
pub(crate) fn dominant_axis_dir(v: [f64; 3]) -> Option<[i32; 3]> {
    let ax = v[0].abs();
    let ay = v[1].abs();
    let az = v[2].abs();
    let max_v = ay.max(ax).max(az);
    if !max_v.is_finite() || max_v <= 1e-12 {
        return None;
    }
    let axis = if ay >= ax && ay >= az {
        1
    } else if ax >= az {
        0
    } else {
        2
    };
    let mut dir = [0; 3];
    dir[axis] = if v[axis] >= 0.0 { 1 } else { -1 };
    Some(dir)
}

/// 两个参考系样本的受力参数是否发生显著变化（用于自动唤醒失重或静止休眠方块）。
pub(crate) fn sample_changed(prev: &FrameSample, curr: &FrameSample) -> bool {
    let diff = |a: [f64; 3], b: [f64; 3]| (0..3).any(|i| (a[i] - b[i]).abs() > SAMPLE_CHANGE_EPS);
    diff(prev.gravity_local, curr.gravity_local)
        || diff(prev.origin_accel_local, curr.origin_accel_local)
        || diff(prev.spin_local, curr.spin_local)
        || diff(prev.spin_accel_local, curr.spin_accel_local)
}

/// 将空间格子坐标转换为环面格号。
pub(crate) fn to_ring_cell(p: BlockPos) -> RingCell {
    RingCell {
        u: delta(p.x, 0),
        h: delta(p.y, 0),
        s: delta(p.z, 0),
    }
}

/// 由整型三元组构造 `BlockPos`。
pub(crate) fn block_pos(p: [i32; 3]) -> BlockPos {
    BlockPos::new(coord(p[0]), coord(p[1]), coord(p[2]))
}
