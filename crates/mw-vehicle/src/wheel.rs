//! 车轮：几条射线拼出轮子的圆弧，弹簧托住车身，轮胎给抓地力。
use crate::body::Frame;
use crate::cell::{Cell3, Part};
use crate::drive::Controls;
use crate::grid::{mid, Grid};
use crate::skin::point;
use crate::tune::Tune;
use rapier3d::prelude::{Ray, RigidBodyHandle, Vector};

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

/// 着地的轮子踩出的地面朝哪边，车身坐标。只有一排轮子着地时看不出来。
///
/// 台阶一样的坡每一级都是平的，要看几个轮子高低差多少才知道坡度。各轮高低用上一步的。
fn bed(wheels: &[Wheel]) -> Option<Vector> {
    let feet: Vec<Vector> = (wheels.iter().filter(|w| w.ground))
        .map(|w| point(mid(w.cell)) - Vector::Y * w.droop)
        .collect();
    let mean = feet.iter().copied().sum::<Vector>() / feet.len().max(1) as f32;
    let sum = |a: fn(Vector) -> f32, b: fn(Vector) -> f32| {
        let each = feet.iter().map(|p| a(*p - mean) * b(*p - mean));
        each.sum::<f32>()
    };
    let (xx, xz, zz) = (
        sum(|d| d.x, |d| d.x),
        sum(|d| d.x, |d| d.z),
        sum(|d| d.z, |d| d.z),
    );
    let (xy, zy) = (sum(|d| d.x, |d| d.y), sum(|d| d.z, |d| d.y));
    let det = xx * zz - xz * xz;
    let slope = Vector::new(zy * xz - xy * zz, det, xy * xz - zy * xx);
    (det > 0.1).then(|| slope.normalize())
}

/// 推进所有车轮，返回压在别的载具上的力。
pub(crate) fn apply(
    wheels: &mut [Wheel],
    f: &mut Frame,
    c: &Controls,
    (mass, push, dt): (f32, f32, f32),
    tune: &Tune,
    cast: impl Fn(Ray, f32) -> Option<Touch>,
) -> Vec<Press> {
    let mut presses = Vec::new();
    let count = wheels.len() as f32;
    let share = mass / count.max(1.0);
    let up = f.turn(Vector::Y);
    let r = tune.wheel_radius;
    // 静止时压下行程的四成。
    let spring = share * tune.gravity / (tune.travel * 0.4);
    let damp = 2.0 * 0.45 * (spring * share).sqrt();
    let speed = f.velocity.dot(f.turn(Vector::new(0.0, 0.0, -1.0)));
    let fwd_axis = f.turn(Vector::new(0.0, 0.0, -1.0));
    // 地面只能顺着自己的法线推。顺着车身推的话，机头翘着停在平地上会被自己的弹簧往后推走，
    // 急刹扎下去的车会被顶住立在那里。
    let bed = bed(wheels).map(|n| f.turn(n));
    for w in wheels {
        let hub = point(mid(w.cell));
        let at = f.out(hub);
        // 转向支点严格相对于实时质心（前向为 -Z），与 `cell.rs` 约定一致。
        let ahead_com = (at - f.center).dot(fwd_axis);
        let turn = if ahead_com > 0.4 {
            // 越快能打的方向越小，免得一拐就翻。
            c.steer * 0.6 / (1.0 + speed.abs() * 0.07)
        } else {
            0.0
        };
        w.steer += (turn - w.steer).clamp(-3.0 * dt, 3.0 * dt);
        let (s, k) = w.steer.sin_cos();
        let fwd = f.turn(Vector::new(s, 0.0, -k));
        let mut best: Option<(f32, Touch)> = None;
        for i in -RAYS..=RAYS {
            let x = r * 0.96 * i as f32 / RAYS as f32;
            let drop = (r * r - x * x).sqrt();
            let ray = Ray::new(at + fwd * x + up * 0.5, -up);
            let Some(t) = cast(ray, 0.5 + tune.travel + drop) else {
                continue;
            };
            // 射线起点就在墙里：那是撞墙，由车身碰撞处理。
            if t.far <= 0.0 || t.normal.dot(up) < 0.2 {
                continue;
            }
            let droop = t.far - 0.5 - drop;
            if best.as_ref().is_none_or(|b| droop < b.0) {
                best = Some((droop, t));
            }
        }
        let Some((droop, touch)) = best else {
            w.ground = false;
            w.grab = None;
            w.slip = 0.0;
            w.droop += (tune.travel - w.droop) * (dt * 12.0).min(1.0);
            let foot = at - up * (w.droop + r);
            let water_sub = wheel_submerged(f, foot, r);
            if water_sub > 0.0 {
                let wet_center = foot + up * (r * water_sub);
                apply_wheel_water_drag(f, wet_center, r, water_sub, tune.water, (count, dt));
            }
            w.roll += (if c.manned { c.throttle * 14.0 } else { 0.0 }) * dt;
            continue;
        };
        let foot = at - up * (droop + r);
        let water_sub = wheel_submerged(f, foot, r);
        if water_sub > 0.0 {
            let wet_center = foot + up * (r * water_sub);
            apply_wheel_water_drag(f, wet_center, r, water_sub, tune.water, (count, dt));
        }
        let n = touch.normal;
        let v = f.velocity_at(foot) - touch.velocity;
        // 底下也会被带着动：两边一起变，抵消得太猛就会来回抖，按两边的轻重减小。
        let ease = touch.body.map_or(1.0, |(_, m)| m / (m + mass));
        let squash = tune.travel - droop;
        let load =
            (spring * squash - damp * ease * v.dot(up)).clamp(0.0, share * tune.gravity * 5.0);
        let bear = bed.unwrap_or(n) * load;
        f.push_at(bear, at);
        let side = fwd.cross(n).normalize_or_zero();
        let ahead = n.cross(side);
        let (vf, vs) = (v.dot(ahead), v.dot(side));
        let top = tune.wheel_speed;
        let braking = c.brake || (c.manned && c.throttle * vf < -0.5);
        // 抓地力作用在真实轮胎接地点，过弯与加减速自然产生侧倾/侧翻与俯仰载荷转移力矩。
        let hold = foot;
        // 重物堆得高时，同样的力在脚下带来的速度变化大好几倍；不按这个减小，一步就推过头，在原地一直抖。
        let calm = |d: Vector| ease * (2.0 * f.heft(hold, d) / mass).min(1.0);
        let (calm_f, calm_s) = (calm(ahead), calm(side));
        let c_rr = CRR_HARD_ROAD + CRR_WATER_EXTRA * water_sub;
        let drive = if braking {
            -vf * share / dt * 0.5 * calm_f
        } else {
            let fade = (1.0 - vf * c.throttle.signum() / top).clamp(0.0, 1.0);
            push / count * c.throttle * fade + rolling_resistance(load, vf, c_rr)
        };
        let mut grip = ahead * drive - side * (vs * share / dt * 0.5 * calm_s);
        // 停住以后咬住一个地点，坡上才不会慢慢往下溜。
        let parked = c.brake && touch.body.is_none() && v.length() < 0.6;
        w.grab = parked.then(|| w.grab.unwrap_or(foot));
        if let Some(g) = w.grab {
            let off = foot - g;
            let pull =
                |d: Vector, calm: f32| -d * (share * calm * (off.dot(d) * 400.0 + v.dot(d) * 28.0));
            grip = pull(ahead, calm_f) + pull(side, calm_s);
        }
        let grip_factor = 1.0 - (1.0 - WET_GRIP_MIN_FACTOR) * water_sub;
        let limit = tune.grip * grip_factor * load;
        let ask = grip.length();
        w.slip = if ask > limit { v.length() } else { 0.0 };
        if ask > limit {
            grip *= limit / ask;
            w.grab = None;
        }
        f.push_at(grip, hold);
        if let Some((body, _)) = touch.body {
            presses.push(Press {
                body,
                force: -(bear + grip),
                at: foot,
            });
        }
        w.ground = true;
        w.droop = droop.clamp(-0.45, tune.travel);
        w.roll += vf / r * dt;
    }
    presses
}
