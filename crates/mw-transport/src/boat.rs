//! 小船：浮力、水阻、桨的推力和地面摩擦各算各的，最高速度和吃水都是它们平衡出来的。

use crate::ground::{grip, Sole};
use crate::GRAVITY;
use glam::{DVec3, Vec3};
use mw_coord::Coord;
use mw_physics::{MaterialDef, PhysicsRegistry};
use mw_player::collide::{sweep, Aabb};
use mw_player::{cell_at, CellVec};
use mw_player::{Medium, VoxelView};
mod substep;

/// 小船的尺寸与受力参数。速度单位 格/秒，加速度 格/秒²，阻力系数按单位质量给。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoatParams {
    /// 船体半宽。
    pub half_width: f32,
    /// 船体高度。
    pub height: f32,
    /// 吃水：浮稳时船底在水面下多深，浮力在这个深度等于重力。
    pub draft: f32,
    /// 静水里使劲往前划，推力和水阻平衡时的速度。
    pub water_speed: f32,
    /// 静水里往后划的平衡速度。
    pub reverse_speed: f32,
    /// 在陆地上用桨撑着走的最高速度。
    pub land_speed: f32,
    /// 在普通冰上划行的目标高速。
    pub ice_speed: f32,
    /// 在浮冰上划行的目标高速。
    pub pack_ice_speed: f32,
    /// 在蓝冰干线上划行的目标超高速。
    pub blue_ice_speed: f32,
    /// 冰道划桨驱动加速度，每单位质量。
    pub ice_accel: f32,
    /// 冰道高速气动阻尼，每秒。
    pub ice_drag: f32,
    /// 冰道转向时的侧向龙骨阻力，每秒（保持可控漂移）。
    pub ice_side_grip: f32,
    /// 往前划的推力，每单位质量。
    pub accel: f32,
    /// 往后划的最大推力，每单位质量。
    pub back_accel: f32,
    /// 顺船身方向与速度成正比的水阻，每秒。其余部分与速度平方成正比，由 `water_speed` 定出。
    pub drag: f32,
    /// 横着走的水阻，每秒。
    pub side_drag: f32,
    /// 上下晃动的水阻，每秒。
    pub heave_drag: f32,
    /// 转向角速度，弧度/秒。
    pub turn_rate: f32,
    /// 重力加速度。
    pub gravity: f32,
    /// 船底的摩擦材质。
    pub hull: MaterialDef,
}

impl Default for BoatParams {
    fn default() -> Self {
        Self {
            half_width: 0.7,
            height: 0.55,
            draft: 0.25,
            water_speed: 8.0,
            reverse_speed: 2.5,
            land_speed: 0.8,
            ice_speed: 24.0,
            pack_ice_speed: 40.0,
            blue_ice_speed: 72.0,
            ice_accel: 12.0,
            ice_drag: 0.02,
            ice_side_grip: 2.5,
            accel: 6.0,
            back_accel: 4.0,
            drag: 0.35,
            side_drag: 3.0,
            heave_drag: 10.0,
            turn_rate: 2.2,
            gravity: GRAVITY,
            hull: MaterialDef {
                static_friction: 0.6,
                kinetic_friction: 0.5,
                restitution: 0.0,
            },
        }
    }
}

impl BoatParams {
    /// 顺船身方向、与速度平方成正比的水阻系数，每格。
    fn wave_drag(&self) -> f32 {
        (self.accel / self.water_speed - self.drag).max(0.0) / self.water_speed
    }

    /// 桨在 `throttle` 下给的推力，每单位质量，往前为正；`along` 是船相对水往前走多快。
    ///
    /// 倒着划时船退得越快桨越吃不上水：往前走时用足 `back_accel` 刹船，退到 `reverse_speed` 正好和水阻平衡。
    fn thrust(&self, throttle: f32, along: f32) -> f32 {
        if throttle >= 0.0 {
            return throttle * self.accel;
        }
        let v = self.reverse_speed;
        let need = (self.drag + self.wave_drag() * v) * v;
        let fade = (self.back_accel - need).max(0.0) * (-along / v).max(0.0);
        throttle * (self.back_accel - fade).max(0.0)
    }
}

/// 一次划船输入，两项都取 -1..=1。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BoatDrive {
    /// 正为前进。
    pub throttle: f32,
    /// 正为右转。
    pub turn: f32,
}

/// 一条船的运动状态。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boat {
    /// 船底中心。
    pub pos: DVec3,
    /// 朝向，弧度。
    pub yaw: f32,
    /// 速度，格/秒。
    pub vel: Vec3,
    /// 上一步船底是否压着地面。
    pub grounded: bool,
}

/// 单次积分步长上限：更长的帧分成几步，避免穿过薄墙。
const MAX_STEP: f32 = 1.0 / 60.0;
/// 单次调用最多补算的时间，卡顿后不瞬移。
const MAX_FRAME: f32 = 0.25;
/// 下落速度上限。
const MAX_FALL: f32 = 30.0;

impl Boat {
    /// 放在 `pos`、朝 `yaw` 的静止小船。
    pub fn new(pos: impl Into<DVec3>, yaw: f32) -> Self {
        Self {
            pos: pos.into(),
            yaw,
            vel: Vec3::ZERO,
            grounded: false,
        }
    }

    /// 接着上次的速度继续：`grounded` 按脚下有没有地面补上。
    pub(crate) fn resume<V: VoxelView + ?Sized>(
        v: &V,
        p: &BoatParams,
        pos: DVec3,
        yaw: f32,
        vel: Vec3,
    ) -> Self {
        let mut boat = Self::new(pos, yaw);
        boat.vel = vel;
        boat.grounded = vel.y <= 0.0 && sweep(v, &boat.aabb(p), 1, -0.01) > -0.009;
        boat
    }

    /// 船头方向，水平单位向量。
    pub fn heading(&self) -> Vec3 {
        let (s, c) = self.yaw.sin_cos();
        Vec3::new(s, 0.0, -c)
    }

    /// 沿船头方向的速度，倒退为负。
    pub fn speed(&self) -> f32 {
        self.vel.dot(self.heading())
    }

    /// 脚下水面的高度；船底附近没有液体时为 `None`。
    pub fn water_surface<V: VoxelView + ?Sized>(&self, v: &V) -> Option<f32> {
        // 从船底下方半格找起，向上追到液柱顶。
        let mut cell = cell_at(self.pos - DVec3::Y * 0.49);
        let liquid = |c: CellVec| v.medium(c) == Medium::Liquid;
        if !liquid(cell) {
            cell.y = (self.pos.y + 0.01).floor() as Coord;
            if !liquid(cell) {
                return None;
            }
        }
        for _ in 0..4 {
            if !liquid(cell + CellVec::Y) {
                break;
            }
            cell.y += 1;
        }
        Some(cell.y as f32 + v.fluid_height(cell))
    }

    /// 推进 `dt` 秒。`physics` 是启动时冻结的材质表。
    pub fn step<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        p: &BoatParams,
        physics: &PhysicsRegistry,
        drive: BoatDrive,
        dt: f32,
    ) {
        let mut left = dt.clamp(0.0, MAX_FRAME);
        while left > 0.0 {
            let h = left.min(MAX_STEP);
            self.substep(v, p, physics, drive, h);
            left -= h;
        }
    }
}
