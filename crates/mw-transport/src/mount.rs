//! 坐骑：蹄子蹬地往前走，遇到一格高的坎自己跨上去，按跳跃键起跳。
//!
//! 起步、刹车和拐弯都受蹄子与地面的摩擦限制，冰上会打滑；在空中只能小幅修正。

use crate::ground::{grip, Sole};
use crate::GRAVITY;
use glam::{DVec3, Vec3};
use mw_physics::{MaterialDef, PhysicsRegistry};
use mw_player::collide::{sweep, Aabb};
use mw_player::VoxelView;

/// 坐骑的尺寸与手感参数。速度单位 格/秒，加速度 格/秒²。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MountParams {
    /// 身体半宽。
    pub half_width: f32,
    /// 身体高度。
    pub height: f32,
    /// 最高前进速度。
    pub speed: f32,
    /// 最高后退速度。
    pub back_speed: f32,
    /// 蹄子的摩擦系数。
    pub hoof: MaterialDef,
    /// 悬空时能修正多快。
    pub air_accel: f32,
    /// 转向角速度，弧度/秒。
    pub turn_rate: f32,
    /// 重力加速度。
    pub gravity: f32,
    /// 起跳的竖直速度。
    pub jump_speed: f32,
    /// 能直接跨上的最大高度。
    pub step_up: f32,
}

impl Default for MountParams {
    fn default() -> Self {
        Self {
            half_width: 0.45,
            height: 1.1,
            speed: 7.5,
            back_speed: 2.5,
            // 石头上约 √(0.75·1.2)·20 = 19 格/秒²，冰上约三分之一。
            hoof: MaterialDef {
                static_friction: 1.2,
                kinetic_friction: 1.2,
                restitution: 0.0,
            },
            air_accel: 2.0,
            turn_rate: 2.6,
            gravity: GRAVITY,
            // 重力 20 下跳到约 1.45 格高。
            jump_speed: 7.6,
            step_up: 1.0,
        }
    }
}

/// 一次驾驭输入。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MountDrive {
    /// -1..=1，正为前进。
    pub throttle: f32,
    /// -1..=1，正为右转。
    pub turn: f32,
    /// 跳跃键按着。
    pub jump: bool,
}

/// 一只坐骑的运动状态。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mount {
    /// 脚底中心。
    pub pos: DVec3,
    /// 朝向，弧度。
    pub yaw: f32,
    /// 速度，格/秒。打滑时和朝向不一致。
    pub vel: Vec3,
    /// 上一步是否踩在地上。
    pub grounded: bool,
}

/// 单次积分步长上限。
const MAX_STEP: f32 = 1.0 / 60.0;
/// 单次调用最多补算的时间。
const MAX_FRAME: f32 = 0.25;

impl Mount {
    /// 站在 `pos`、朝 `yaw` 的静止坐骑。
    pub fn new(pos: impl Into<DVec3>, yaw: f32) -> Self {
        Self {
            pos: pos.into(),
            yaw,
            vel: Vec3::ZERO,
            grounded: false,
        }
    }

    /// 身体碰撞盒。
    pub fn aabb(&self, p: &MountParams) -> Aabb {
        Aabb::from_feet(self.pos, p.half_width, p.height)
    }

    /// 推进 `dt` 秒。
    pub fn step<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        p: &MountParams,
        physics: &PhysicsRegistry,
        drive: MountDrive,
        dt: f32,
    ) {
        let mut left = dt.clamp(0.0, MAX_FRAME);
        while left > 0.0 {
            let h = left.min(MAX_STEP);
            self.substep(v, p, physics, drive, h);
            left -= h;
        }
    }

    fn substep<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        p: &MountParams,
        physics: &PhysicsRegistry,
        d: MountDrive,
        dt: f32,
    ) {
        self.yaw = (self.yaw + d.turn.clamp(-1.0, 1.0) * p.turn_rate * dt)
            .rem_euclid(std::f32::consts::TAU);
        let throttle = d.throttle.clamp(-1.0, 1.0);
        let top = if throttle >= 0.0 {
            p.speed
        } else {
            p.back_speed
        };
        if d.jump && self.grounded {
            self.vel.y = p.jump_speed;
        }
        self.vel.y = (self.vel.y - p.gravity * dt).max(-30.0);
        let dy = self.vel.y * dt;
        let got = sweep(v, &self.aabb(p), 1, f64::from(dy));
        self.pos.y += got;
        let hit = (got - f64::from(dy)).abs() > 1e-6;
        self.grounded = hit && dy < 0.0;
        if hit {
            self.vel.y = 0.0;
        }

        let (s, c) = self.yaw.sin_cos();
        self.push_off(v, p, physics, Vec3::new(s, 0.0, -c) * (throttle * top), dt);
        let step = self.vel * dt;
        for axis in [0, 2] {
            let want = f64::from(step[axis]);
            let got = sweep(v, &self.aabb(p), axis, want);
            if (got - want).abs() <= 1e-5 {
                self.pos[axis] += got;
            } else if !(self.grounded && self.climb(v, p, axis, want)) {
                self.pos[axis] += got;
                self.vel[axis] = 0.0;
            }
        }
    }

    /// 朝想要的速度 `want` 蹬：踩着地靠摩擦，悬空时保持惯性，只能小幅修正，也不能越修越快。
    fn push_off<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        p: &MountParams,
        physics: &PhysicsRegistry,
        want: Vec3,
        dt: f32,
    ) {
        let flat = self.vel.with_y(0.0);
        if self.grounded {
            let sole = Sole {
                id: "base:hoof",
                def: p.hoof,
            };
            self.vel += grip(v, physics, &self.aabb(p), &sole, flat - want, p.gravity, dt);
        } else if want != Vec3::ZERO {
            let cap = flat.length().max(want.length());
            let next = (flat + want.normalize() * p.air_accel * dt).clamp_length_max(cap);
            self.vel = next.with_y(self.vel.y);
        }
    }

    /// 抬高一级后能走通就跨上去。
    fn climb<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        p: &MountParams,
        axis: usize,
        delta: f64,
    ) -> bool {
        let rise = f64::from(p.step_up + 0.01);
        if sweep(v, &self.aabb(p), 1, rise) < rise - 1e-5 {
            return false;
        }
        let mut lifted = *self;
        lifted.pos.y += rise;
        if (sweep(v, &lifted.aabb(p), axis, delta) - delta).abs() > 1e-5 {
            return false;
        }
        lifted.pos[axis] += delta;
        let drop = sweep(v, &lifted.aabb(p), 1, -rise);
        lifted.pos.y += drop;
        *self = lifted;
        true
    }
}
