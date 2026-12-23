//! 小船：浮力、水阻、桨的推力和地面摩擦各算各的，最高速度和吃水都是它们平衡出来的。

use crate::ground::{grip, Sole};
use crate::GRAVITY;
use glam::{DVec3, Vec3};
use mw_coord::Coord;
use mw_physics::{MaterialDef, PhysicsRegistry};
use mw_player::collide::{sweep, Aabb};
use mw_player::{cell_at, CellVec};
use mw_player::{Medium, VoxelView};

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

    fn substep<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        p: &BoatParams,
        physics: &PhysicsRegistry,
        d: BoatDrive,
        dt: f32,
    ) {
        let sunk = self.water_surface(v).map_or(0.0, |top| {
            ((f64::from(top) - self.pos.y) as f32).clamp(0.0, p.height)
        });
        // 船身有多少泡在水里：桨和水阻按它打折，到吃水线就算全泡着。
        let wet = (sunk / p.draft).min(1.0);
        if wet > 0.0 || self.grounded {
            self.yaw = (self.yaw + d.turn.clamp(-1.0, 1.0) * p.turn_rate * dt)
                .rem_euclid(std::f32::consts::TAU);
        }
        let throttle = d.throttle.clamp(-1.0, 1.0);
        if wet > 0.0 {
            self.row(v, p, throttle, wet, dt);
        }
        let lift = p.gravity * sunk / p.draft;
        if self.grounded {
            self.scrape(v, p, physics, throttle, p.gravity - lift, dt);
        }

        // 竖直：重力、浮力和上下晃的水阻。位移取前后速度的平均，自由落体不带积分误差。
        let before = self.vel.y;
        self.vel.y = (before + (lift - p.gravity) * dt) / (1.0 + p.heave_drag * wet * dt);
        self.vel.y = self.vel.y.max(-MAX_FALL);
        let dy = f64::from((before + self.vel.y) * 0.5 * dt);
        let got = sweep(v, &self.aabb(p), 1, dy);
        self.pos.y += got;
        let hit = (got - dy).abs() > 1e-6;
        self.grounded = hit && dy < 0.0;
        if hit {
            self.vel.y = 0.0;
        }

        for axis in [0, 2] {
            let want = f64::from(self.vel[axis] * dt);
            let got = sweep(v, &self.aabb(p), axis, want);
            self.pos[axis] += got;
            if (got - want).abs() > 1e-5 {
                self.vel[axis] = 0.0;
            }
        }
    }

    /// 桨的推力和水阻。水阻看的是相对水流的速度，所以静止的船会被水带走。
    fn row<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        p: &BoatParams,
        throttle: f32,
        wet: f32,
        dt: f32,
    ) {
        let flow = v.current(cell_at(self.pos + DVec3::Y * 0.01));
        let flow = Vec3::new(flow.x, 0.0, flow.y);
        let ahead = self.heading();
        let side = Vec3::new(-ahead.z, 0.0, ahead.x);
        let rel = self.vel - flow;
        let along = rel.dot(ahead);
        let push = p.thrust(throttle, along) * wet;
        let drag = (p.drag + p.wave_drag() * along.abs()) * wet;
        let along = (along + push * dt) / (1.0 + drag * dt);
        let across = rel.dot(side) / (1.0 + p.side_drag * wet * dt);
        self.vel = (flow + ahead * along + side * across).with_y(self.vel.y);
    }

    /// 船底蹭着地面：用桨撑着慢慢挪，其余全靠摩擦停下。
    fn scrape<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        p: &BoatParams,
        physics: &PhysicsRegistry,
        throttle: f32,
        load: f32,
        dt: f32,
    ) {
        let flat = self.vel.with_y(0.0);
        let goal = self.heading() * (throttle * p.land_speed);
        let want = if throttle == 0.0 {
            Vec3::ZERO
        } else {
            flat + (goal - flat).clamp_length_max(p.accel * dt)
        };
        let sole = Sole {
            id: "base:boat_hull",
            def: p.hull,
        };
        self.vel += grip(v, physics, &self.aabb(p), &sole, flat - want, load, dt);
    }

    /// 船体碰撞盒。
    pub fn aabb(&self, p: &BoatParams) -> Aabb {
        Aabb::from_feet(self.pos, p.half_width, p.height)
    }
}
