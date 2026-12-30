//! 矿车：沿铁轨一格一格走。轨道形状不存状态，走到哪格就看四周有没有铁轨。
//!
//! 一格里的路线是“进口边中点 → 格心 → 出口边中点”，长度按 1 格算。相邻铁轨可以高一格
//! 或低一格（上下坡）。没有下一段铁轨时慢车停在出口边上，快车冲出去，之后归 [`crate::Wagon`]。

use crate::rail::{neighbor, Heading, Rail, RailView};
use crate::wagon::LooseCart;
use crate::GRAVITY;
use glam::{DVec3, Vec3};
use mw_coord::delta;
use mw_physics::MaterialDef;
use mw_player::{cell_at, CellVec};

/// 矿车手感参数，单位 格、秒。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CartParams {
    /// 手推能达到的速度。
    pub push_speed: f32,
    /// 手推加速度。
    pub push_accel: f32,
    /// 最高速度。
    pub max_speed: f32,
    /// 加速铁轨的加速度。
    pub boost_accel: f32,
    /// 滚动阻力。
    pub friction: f32,
    /// 刹车减速度。
    pub brake: f32,
    /// 断电加速铁轨的急刹减速度。
    pub booster_brake: f32,
    /// 上下坡的加速度。
    pub slope_accel: f32,
    /// 轨道尽头的卡口挡得住多快的车。
    pub end_hold: f32,
    /// 脱轨后轮子蹭着地面的摩擦系数。
    pub wheel: MaterialDef,
}

impl Default for CartParams {
    fn default() -> Self {
        Self {
            push_speed: 4.0,
            push_accel: 3.0,
            max_speed: 12.0,
            boost_accel: 12.0,
            // 轨道约束下的滚动阻力、刹车和坡道分量都按重力的比例给。
            friction: 0.015 * GRAVITY,
            brake: 0.4 * GRAVITY,
            booster_brake: 1.2 * GRAVITY,
            slope_accel: 0.2 * GRAVITY,
            // 手推到头停住，坐过加速铁轨的才冲得出去。
            end_hold: 4.0,
            wheel: MaterialDef {
                static_friction: 0.5,
                kinetic_friction: 0.4,
                restitution: 0.0,
            },
        }
    }
}

/// 一次驾驶输入。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CartDrive {
    /// 正为推车，负为刹车。
    pub throttle: f32,
    /// 停住时掉头。由宿主只在按下刹车键的那一帧置位。
    pub flip: bool,
    /// 岔路口的选择：正为右，负为左。
    pub turn: f32,
}

/// 铁轨面在所在格里的高度。
pub const RAIL_TOP: f32 = 0.125;

/// 一辆矿车的运动状态。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cart {
    /// 所在铁轨格。
    pub cell: CellVec,
    /// 从哪一边进来（指向进口的走向）。
    pub from: Heading,
    /// 朝哪一边出去。
    pub to: Heading,
    /// 出口相对本格的高度差：-1、0、1。
    pub rise: i32,
    /// 在本格路线上的进度，0..=1。
    pub t: f32,
    /// 沿路线的速度，恒非负。
    pub speed: f32,
}

impl Cart {
    /// 放在 `cell` 这段铁轨上，车头尽量朝 `heading`。那里不是铁轨时返回 `None`。
    pub fn new<R: RailView + ?Sized>(rails: &R, cell: CellVec, heading: Heading) -> Option<Self> {
        rails.rail(cell)?;
        let linked = |h: Heading| neighbor(rails, cell, h).is_some();
        let to = [0, 1, 3, 2]
            .map(|q| heading.turned(q))
            .into_iter()
            .find(|&h| linked(h))
            .unwrap_or(heading);
        let from = [2, 1, 3]
            .map(|q| to.turned(q))
            .into_iter()
            .find(|&h| linked(h))
            .unwrap_or(to.turned(2));
        Some(Self {
            cell,
            from,
            to,
            rise: neighbor(rails, cell, to).map_or(0, |c| delta(c.y, cell.y)),
            t: 0.5,
            speed: 0.0,
        })
    }

    /// 车底在 `pos`、车头朝 `yaw` 的静止矿车。那里没有铁轨时返回 `None`。
    pub fn at<R: RailView + ?Sized>(rails: &R, pos: DVec3, yaw: f32) -> Option<Self> {
        // 停在尽头时正好压着格子边；坡上的车底会高过或低过本格的轨面。
        const EDGE: f64 = 0.01;
        let sides = [
            [0.0, 0.0],
            [EDGE, 0.0],
            [-EDGE, 0.0],
            [0.0, EDGE],
            [0.0, -EDGE],
        ];
        let cells = sides.map(|[x, z]| cell_at(pos + DVec3::new(x, 0.0, z)));
        let near = cells
            .into_iter()
            .flat_map(|c| [c, c + CellVec::Y, c - CellVec::Y]);
        near.filter_map(|cell| Self::new(rails, cell, Heading::from_yaw(yaw)))
            .map(|mut cart| {
                let off = (pos - cart.pos()).as_vec3();
                let ahead = off.dot(cart.to.step().as_vec3());
                let behind = off.dot(cart.from.step().as_vec3());
                cart.t += if ahead >= behind {
                    ahead.clamp(0.0, 0.5)
                } else {
                    -behind.clamp(0.0, 0.5)
                };
                // 尽头外面没有铁轨，新放的车会朝回来的方向；停在那儿的车头还朝外。
                let backwards = Heading::from_yaw(cart.yaw()) == Heading::from_yaw(yaw).turned(2);
                if backwards && (cart.t < 0.5 || cart.rise == 0) {
                    cart.reverse();
                }
                cart
            })
            .find(|cart| (cart.pos().y - pos.y).abs() < 0.3)
    }

    /// 车底中心。
    pub fn pos(&self) -> DVec3 {
        let center = self.cell.as_dvec3() + DVec3::new(0.5, f64::from(RAIL_TOP), 0.5);
        let off = if self.t < 0.5 {
            self.from.step().as_vec3() * (0.5 - self.t)
        } else {
            let along = self.t - 0.5;
            self.to.step().as_vec3() * along + Vec3::Y * self.rise as f32 * along * 2.0
        };
        center + off.as_dvec3()
    }

    /// 车头朝向，按视角约定（`yaw = 0` 朝 -z）。
    pub fn yaw(&self) -> f32 {
        let d = if self.t < 0.5 {
            -self.from.step()
        } else {
            self.to.step()
        };
        (d.x as f32)
            .atan2(-d.z as f32)
            .rem_euclid(std::f32::consts::TAU)
    }

    /// 掉头。
    pub fn reverse(&mut self) {
        // 过了格心掉头时进出口互换，上下坡按原样走回格内。
        std::mem::swap(&mut self.from, &mut self.to);
        self.t = 1.0 - self.t;
        self.rise = 0;
    }

    /// 沿轨道的速度，格/秒。
    pub fn vel(&self) -> Vec3 {
        let way = if self.t < 0.5 {
            -self.from.step().as_vec3()
        } else {
            self.to.step().as_vec3() + Vec3::Y * (self.rise * 2) as f32
        };
        way * self.speed
    }

    /// 推进一小步。冲过尽头时停在原处，并给出脱轨后的样子，由调用方决定放不放它走。
    pub(crate) fn advance<R: RailView + ?Sized>(
        &mut self,
        rails: &R,
        p: &CartParams,
        d: CartDrive,
        dt: f32,
    ) -> Option<LooseCart> {
        let rail = rails.rail(self.cell)?;
        let mut v = self.speed;
        if d.throttle > 0.0 && v < p.push_speed {
            v = (v + p.push_accel * d.throttle.min(1.0) * dt).min(p.push_speed);
        }
        if d.throttle < 0.0 {
            v -= p.brake * dt;
        }
        // 停在通电加速铁轨上也会起步；断电加速铁轨强力急刹。
        if rail == Rail::Booster && d.throttle >= 0.0 {
            v += p.boost_accel * dt;
        } else if rail == Rail::BoosterOff {
            v -= p.booster_brake * dt;
        }
        let slope = if self.t >= 0.5 { self.rise } else { 0 };
        v -= slope as f32 * p.slope_accel * dt;
        v -= p.friction * dt;
        self.speed = v.clamp(0.0, p.max_speed);

        let mut t = self.t + self.speed * dt;
        // 过格心时按当下的铁轨重新选出口。
        if self.t < 0.5 && t >= 0.5 {
            self.choose_exit(rails, d.turn);
        }
        if t >= 1.0 {
            match neighbor(rails, self.cell, self.to) {
                Some(next) => {
                    t -= 1.0;
                    self.cell = next;
                    self.from = self.to.turned(2);
                    self.rise = 0;
                }
                None => {
                    self.t = 1.0;
                    // 尽头的卡口挡得住手推的速度；更快就冲过去，被它吃掉同样多的动能。
                    let kept = (self.speed.powi(2) - p.end_hold.powi(2)).max(0.0).sqrt();
                    let loose = (kept > 0.0).then(|| self.derail(kept, (t - 1.0).max(1e-3)));
                    self.speed = 0.0;
                    return loose;
                }
            }
        }
        self.t = t;
        None
    }

    /// 脚下的铁轨没了，带着现在的速度脱轨。
    pub(crate) fn let_go(&self) -> LooseCart {
        self.derail(self.speed, 0.0)
    }

    /// 带着 `speed` 离开轨道，已经多走了 `past` 格。
    fn derail(&self, speed: f32, past: f32) -> LooseCart {
        let way = Self {
            speed: 1.0,
            ..*self
        }
        .vel();
        LooseCart {
            pos: self.pos() + (way * past).as_dvec3(),
            vel: way * speed,
            yaw: self.yaw(),
        }
    }

    /// 直行优先；驾驶者主动转向时服从驾驶者，否则服从信号道岔，最后按常规弯道自动连接。
    fn choose_exit<R: RailView + ?Sized>(&mut self, rails: &R, turn: f32) {
        let ahead = self.from.turned(2);
        let (right, left) = (ahead.turned(1), ahead.turned(3));
        if turn == 0.0 {
            if let Some(switched) = rails.switch_heading(self.cell, self.from) {
                if let Some(next) = neighbor(rails, self.cell, switched) {
                    (self.to, self.rise) = (switched, delta(next.y, self.cell.y));
                    return;
                }
            }
        }
        let order = if turn > 0.0 {
            [right, ahead, left]
        } else if turn < 0.0 {
            [left, ahead, right]
        } else {
            [ahead, right, left]
        };
        let found = order
            .into_iter()
            .find_map(|h| neighbor(rails, self.cell, h).map(|c| (h, delta(c.y, self.cell.y))));
        (self.to, self.rise) = found.unwrap_or((ahead, 0));
    }
}
