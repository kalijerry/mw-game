//! 车轮：几条射线拼出轮子的圆弧，弹簧托住车身，轮胎给抓地力。
use crate::body::Frame;
use crate::cell::{Cell3, Part};
use crate::drive::Controls;
use crate::grid::{mid, Grid};
use crate::skin::point;
use crate::stance::{bed, tip_limit};
use crate::tune::Tune;
use rapier3d::prelude::{Ray, RigidBodyHandle, Vector};
mod apply_ops;
pub(crate) use apply_ops::apply;

/// 画面要用的车轮状态。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheel {
    /// 在载具哪一格。
    pub cell: Cell3,
    /// 轮心比格心低多少。
    pub droop: f32,
    /// 转向角，弧度，右转为正。
    pub steer: f32,
    /// 滚过的角度，弧度。
    pub roll: f32,
    /// 是否着地。
    pub ground: bool,
    /// 轮胎正在打滑的速度，画灰尘和胎痕用。
    pub slip: f32,
    /// 拉住手刹时轮胎咬住的地点。
    pub(crate) grab: Option<Vector>,
}

impl Wheel {
    /// 从存档字段重建车轮状态（不携带求解器内部句柄或临时抓地锚点）。
    #[must_use]
    pub const fn restored(
        cell: Cell3,
        droop: f32,
        steer: f32,
        roll: f32,
        ground: bool,
        slip: f32,
    ) -> Self {
        Self {
            cell,
            droop,
            steer,
            roll,
            ground,
            slip,
            grab: None,
        }
    }
}

/// 射线碰到的地面。
pub(crate) struct Touch {
    pub far: f32,
    pub normal: Vector,
    /// 那一点的速度。
    pub velocity: Vector,
    /// 压在别的载具上时是哪一辆，有多重。
    pub body: Option<(RigidBodyHandle, f32)>,
}

/// 轮子压在别的载具上，那辆要受的反作用力。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Press {
    pub body: RigidBodyHandle,
    pub force: Vector,
    pub at: Vector,
}

const RAYS: i32 = 4;
/// 硬质路面默认滚动阻力系数（与决策 0013 §5.6 一致）。
const CRR_HARD_ROAD: f32 = 0.015;
/// 车轮完全浸水时叠加的滚动阻力系数增量（浅水/泥泞累计至约 `0.08`）。
const CRR_WATER_EXTRA: f32 = 0.065;
/// 极低速滚动阻力线性平滑阈值（格/秒），消除停车附近符号翻转抖动。
const RR_SMOOTH_SPEED: f32 = 0.25;
/// 车轮完全浸水时的轮胎抓地系数保留比例（湿地/浅水打滑）。
const WET_GRIP_MIN_FACTOR: f32 = 0.45;
/// 车轮涉水搅水二次阻力系数（仅作用于非实心车轮，不与 `hydro.rs` 船体阻力重复）。
const WHEEL_WATER_DRAG_QUAD: f32 = 0.45;
/// 车轮涉水搅水线性阻力系数。
const WHEEL_WATER_DRAG_LIN: f32 = 0.35;
/// 单步内车轮涉水阻力的速度衰减安全上限，避免极轻载具数值反转。
const WHEEL_WATER_DRAG_CAP: f32 = 0.80;

/// 车轮相对局地水面的浸没比例（`0.0..=1.0`），基于轮底接地点到轮顶 `2 * r`。
fn wheel_submerged(f: &Frame, foot: Vector, radius: f32) -> f32 {
    if !f.near_water() {
        return 0.0;
    }
    let depth = f.water().depth(foot);
    (depth / (2.0 * radius).max(0.1)).clamp(0.0, 1.0)
}

/// 单轮库仑滚动阻力：`F_rr = -c_rr * normal_load * sign(v_f)`，低速区线性平滑过零。
fn rolling_resistance(normal_load: f32, vf: f32, c_rr: f32) -> f32 {
    let dir = (vf / RR_SMOOTH_SPEED).clamp(-1.0, 1.0);
    -c_rr * normal_load * dir
}

/// 对浸没车轮施加搅水阻力（与实心船体的 `hydro.rs` 阻力严格分工、零重复计入）。
fn apply_wheel_water_drag(
    f: &mut Frame,
    center: Vector,
    radius: f32,
    water_sub: f32,
    rho_water: f32,
    (count, dt): (f32, f32),
) {
    if water_sub <= 0.0 || rho_water <= 0.0 || dt <= 0.0 {
        return;
    }
    let v = f.velocity_at(center);
    let speed = v.length();
    if speed < 1e-4 {
        return;
    }
    let dir = v / speed;
    let area = 2.0 * radius * water_sub;
    let raw = 0.5 * rho_water * WHEEL_WATER_DRAG_QUAD * area * speed * speed
        + rho_water * WHEEL_WATER_DRAG_LIN * area * speed;
    let max_drag = f.heft(center, dir) * speed * WHEEL_WATER_DRAG_CAP / (dt * count.max(1.0));
    f.push_at(-dir * raw.min(max_drag), center);
}

pub(crate) fn read(grid: &Grid, old: &[Wheel], travel: f32) -> Vec<Wheel> {
    grid.iter()
        .filter(|(_, c)| c.part == Part::Wheel)
        .map(|(cell, _)| {
            old.iter()
                .find(|w| w.cell == cell)
                .copied()
                .unwrap_or(Wheel {
                    cell,
                    droop: travel,
                    steer: 0.0,
                    roll: 0.0,
                    ground: false,
                    slip: 0.0,
                    grab: None,
                })
        })
        .collect()
}
