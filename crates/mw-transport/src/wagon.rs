//! 一辆矿车的两种处境：在轨上受轨道约束，或者脱了轨，只剩重力、惯性和与地面的摩擦。
//!
//! 冲出尽头或脚下的铁轨没了时带着当时的速度飞出去；落回铁轨上又接着走。

use crate::cart::{Cart, CartDrive, CartParams};
use crate::ground::{grip, Sole};
use crate::rail::{Heading, RailView};
use crate::GRAVITY;
use glam::{DVec3, Vec3};
use mw_physics::PhysicsRegistry;
use mw_player::collide::{sweep, Aabb};
use mw_player::{cell_at, Medium, VoxelView};

/// 脱轨矿车的状态。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LooseCart {
    /// 车底中心。
    pub pos: DVec3,
    /// 速度，格/秒。
    pub vel: Vec3,
    /// 车头朝向，按视角约定。
    pub yaw: f32,
}

/// 一辆矿车。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wagon {
    /// 在铁轨上。
    Railed(Cart),
    /// 脱了轨。
    Loose(LooseCart),
}

/// 单次调用最多补算的时间。
const MAX_FRAME: f32 = 0.25;
const MAX_STEP: f32 = 1.0 / 60.0;
/// 最快下落速度。
const TERMINAL: f32 = 30.0;
/// 泡在水里每秒被拖慢的比例。
const WATER_DRAG: f32 = 3.0;

/// 矿车在单步推进中发生的最大碰撞速度（格/秒），供炸药矿车判断是否起爆。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CartImpact {
    /// 脱轨后垂直落地时的速度大小。
    pub fell_speed: f32,
    /// 水平撞墙或撞到轨道尽头挡块时的速度大小。
    pub wall_speed: f32,
}

impl Wagon {
    /// 停在 `pos`、车头朝 `yaw` 的矿车：那里有铁轨就在轨上，没有就算脱了轨。
    pub fn at<R: RailView + ?Sized>(rails: &R, pos: DVec3, yaw: f32) -> Self {
        match Cart::at(rails, pos, yaw) {
            Some(cart) => Self::Railed(cart),
            None => Self::Loose(LooseCart {
                pos,
                vel: Vec3::ZERO,
                yaw,
            }),
        }
    }

    /// 当前是否仍在铁轨上。
    pub fn is_railed(&self) -> bool {
        matches!(self, Self::Railed(_))
    }

    /// 沿轨速度（脱轨时返回速度向量长度）。
    pub fn speed(&self) -> f32 {
        match self {
            Self::Railed(c) => c.speed,
            Self::Loose(l) => l.vel.length(),
        }
    }

    /// 设置在轨速度（用于动力炉矿车推动前车），夹取到 `0..=max_speed`。
    pub fn set_speed(&mut self, speed: f32, max_speed: f32) {
        if let Self::Railed(c) = self {
            c.speed = speed.clamp(0.0, max_speed);
        }
    }

    /// 车底中心。
    pub fn pos(&self) -> DVec3 {
        match self {
            Self::Railed(c) => c.pos(),
            Self::Loose(l) => l.pos,
        }
    }

    /// 车头朝向，按视角约定（`yaw = 0` 朝 -z）。
    pub fn yaw(&self) -> f32 {
        match self {
            Self::Railed(c) => c.yaw(),
            Self::Loose(l) => l.yaw,
        }
    }

    /// 速度，格/秒。
    pub fn vel(&self) -> Vec3 {
        match self {
            Self::Railed(c) => c.vel(),
            Self::Loose(l) => l.vel,
        }
    }

    /// 推进 `dt` 秒。脱轨后 `drive` 不起作用：轮子不在轨上，推不动也刹不住。
    pub fn step<W: VoxelView + ?Sized, R: RailView + ?Sized>(
        &mut self,
        world: &W,
        rails: &R,
        p: &CartParams,
        physics: &PhysicsRegistry,
        drive: CartDrive,
        dt: f32,
    ) {
        let _ = self.step_with_impact(world, rails, p, physics, drive, dt);
    }

    /// 推进 `dt` 秒并返回本步记录的最高落地与撞墙速度。
    pub fn step_with_impact<W: VoxelView + ?Sized, R: RailView + ?Sized>(
        &mut self,
        world: &W,
        rails: &R,
        p: &CartParams,
        physics: &PhysicsRegistry,
        drive: CartDrive,
        dt: f32,
    ) -> CartImpact {
        let mut impact = CartImpact::default();
        if let Self::Railed(c) = self {
            if drive.flip && c.speed == 0.0 {
                c.reverse();
            }
        }
        let mut left = dt.clamp(0.0, MAX_FRAME);
        while left > 0.0 {
            let h = left.min(MAX_STEP);
            match self {
                Self::Railed(c) if rails.rail(c.cell).is_none() => {
                    if world.medium(c.cell) == Medium::Solid {
                        // 没载入，或者铁轨被方块换掉了。
                        impact.wall_speed = impact.wall_speed.max(c.speed);
                        c.speed = 0.0;
                        return impact;
                    }
                    *self = Self::Loose(c.let_go());
                    continue;
                }
                Self::Railed(c) => {
                    let before = c.speed;
                    if let Some(loose) = c.advance(rails, p, drive, h) {
                        // 尽头顶着方块就是停车挡；没载入的地方也读作实心，原地等着。
                        if world.medium(cell_at(loose.pos)) != Medium::Solid {
                            *self = Self::Loose(loose);
                        } else {
                            impact.wall_speed = impact.wall_speed.max(before);
                        }
                    } else if c.t == 1.0 && c.speed == 0.0 && before > 0.0 {
                        impact.wall_speed = impact.wall_speed.max(before);
                    }
                }
                Self::Loose(l) => {
                    let step_hit = l.advance(world, p, physics, h);
                    impact.fell_speed = impact.fell_speed.max(step_hit.fell_speed);
                    impact.wall_speed = impact.wall_speed.max(step_hit.wall_speed);
                    if let Some(cart) = l.catch_rail(rails, p) {
                        *self = Self::Railed(cart);
                    }
                }
            }
            left -= h;
        }
        impact
    }
}

impl LooseCart {
    fn aabb(&self) -> Aabb {
        let [half, height] =
            [crate::CART_HALF_WIDTH_MM, crate::CART_HEIGHT_MM].map(|mm| mm as f32 / 1_000.0);
        Aabb::from_feet(self.pos, half, height)
    }

    fn advance<W: VoxelView + ?Sized>(
        &mut self,
        world: &W,
        p: &CartParams,
        physics: &PhysicsRegistry,
        dt: f32,
    ) -> CartImpact {
        let mut impact = CartImpact::default();
        if world.medium(cell_at(self.pos)) == Medium::Liquid {
            self.vel /= 1.0 + WATER_DRAG * dt;
        }
        // 位置按前后速度的平均走，自由落体与步长无关。
        let was = self.vel.y;
        self.vel.y = (was - GRAVITY * dt).max(-TERMINAL);
        let dy = f64::from((was + self.vel.y) * 0.5 * dt);
        let got = sweep(world, &self.aabb(), 1, dy);
        self.pos.y += got;
        if (got - dy).abs() > 1e-6 {
            if dy < 0.0 {
                impact.fell_speed = (-self.vel.y).max(0.0);
            }
            self.vel.y = 0.0;
            if dy < 0.0 {
                let sole = Sole {
                    id: "base:cart_wheel",
                    def: p.wheel,
                };
                let slip = self.vel;
                self.vel += grip(world, physics, &self.aabb(), &sole, slip, GRAVITY, dt);
            }
        }
        for axis in [0, 2] {
            let want = f64::from(self.vel[axis] * dt);
            let got = sweep(world, &self.aabb(), axis, want);
            self.pos[axis] += got;
            if (got - want).abs() > 1e-5 {
                impact.wall_speed = impact.wall_speed.max(self.vel[axis].abs());
                self.vel[axis] = 0.0;
            }
        }
        impact
    }

    /// 落到铁轨上就接着走，只留下顺着轨道的那部分速度。
    fn catch_rail<R: RailView + ?Sized>(&self, rails: &R, p: &CartParams) -> Option<Cart> {
        rails.rail(cell_at(self.pos))?;
        let flat = self.vel.with_y(0.0);
        let yaw = if flat.length() > 0.1 {
            flat.x.atan2(-flat.z)
        } else {
            self.yaw
        };
        let mut cart = Cart::at(rails, self.pos, yaw)?;
        let along = Heading::from_yaw(cart.yaw()).step().as_vec3();
        cart.speed = flat.dot(along).clamp(0.0, p.max_speed);
        Some(cart)
    }
}
