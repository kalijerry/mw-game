//! 一个物理步里载具的运动状态，和攒起来的力。
use crate::centers::ForceLedger;
use crate::terrain::Ground;
use rapier3d::prelude::{AngularInertia, RigidBody, Rotation, Vector};
use std::cell::RefCell;
use std::collections::HashMap;

type WaterCache = HashMap<(i32, i32), (i32, i32, Option<f32>)>;

/// 局地水面取样：按世界体素列懒查询并缓存各点水面高度，避免跨岸线时对整船套用均值水面。
pub(crate) struct Water<'a> {
    /// 本步共用的波数、频率和相位，未注入涌浪时直接用静水路径。
    pub waves: Option<mw_physics::medium::WaveFrame>,
    /// 局地水面单位法向（指向水上，与当地重力相反）。
    pub normal: Vector,
    /// 是否接近水域（载具最低点可能触水或部分构件在水中）。
    pub near: bool,
    ground: Option<&'a dyn Ground>,
    ask: i32,
    cache: RefCell<WaterCache>,
}

impl<'a> Water<'a> {
    /// 构造干燥无水状态。
    pub fn dry(normal: Vector) -> Self {
        Self {
            waves: None,
            normal,
            near: false,
            ground: None,
            ask: 0,
            cache: RefCell::new(HashMap::new()),
        }
    }

    /// 构造按世界体素列查询水面的局地水场。
    pub fn new(
        normal: Vector,
        near: bool,
        ground: &'a dyn Ground,
        ask: i32,
        cache: HashMap<(i32, i32), (i32, i32, Option<f32>)>,
    ) -> Self {
        Self {
            waves: None,
            normal,
            near,
            ground: near.then_some(ground),
            ask,
            cache: RefCell::new(cache),
        }
    }

    /// 世界坐标点 `p` 所在列的局地水面高度；该列无水或远离水域时返回 `None`。
    #[inline]
    pub fn level_at(&self, p: Vector) -> Option<f32> {
        if !self.near || !p.is_finite() {
            return None;
        }
        let ground = self.ground?;
        let cell = [p.x, p.y, p.z].map(|v| v.floor() as i32);
        let col = (cell[0], cell[2]);
        if let Some(&(lo, hi, level)) = self.cache.borrow().get(&col) {
            if (lo..=hi).contains(&cell[1]) {
                return level;
            }
        }
        let span = ground.water_span(cell, self.ask);
        self.cache.borrow_mut().insert(col, span);
        span.2
    }

    /// 世界坐标点 `p` 在局地水面以下的有符号深度（正值为水下，负值为水上；无水返回 `NEG_INFINITY`）。
    #[inline]
    pub fn depth(&self, p: Vector) -> f32 {
        let Some(level) = self.level_at(p) else {
            return f32::NEG_INFINITY;
        };
        self.depth_at(p, level)
    }

    /// 水位在这里取波动值；相邻区域共享周期，岸线无水列不会凭空产生波浪。
    pub fn depth_at(&self, p: Vector, level: f32) -> f32 {
        let d = (level - p.y) * self.normal.y;
        d + self.waves.as_ref().map_or(0.0, |w| {
            w.sample([p.x.into(), 0.0, p.z.into()], 0.0).height as f32
        })
    }

    pub fn orbital(&self, p: Vector) -> Vector {
        if let Some(w) = &self.waves {
            if let Some(level) = self.level_at(p) {
                let sample = w.sample([p.x.into(), p.y.into(), p.z.into()], level.into());
                return Vector::from(sample.velocity.map(|v| v as f32));
            }
        }
        Vector::ZERO
    }
}

/// 载具此刻的状态。力都攒在这里，最后一次交给求解器。
pub(crate) struct Frame<'a> {
    at: Vector,
    rotation: Rotation,
    pub center: Vector,
    pub velocity: Vector,
    pub spin: Vector,
    water: Water<'a>,
    lightness: f32,
    turning: AngularInertia,
    pub force: Vector,
    pub torque: Vector,
    pub ledger: ForceLedger,
}

impl<'a> Frame<'a> {
    pub fn new(body: &RigidBody, water: Water<'a>) -> Self {
        Self {
            at: body.translation(),
            rotation: *body.rotation(),
            center: body.center_of_mass(),
            velocity: body.linvel(),
            spin: body.angvel(),
            water,
            lightness: 1.0 / body.mass().max(1e-6),
            turning: body
                .mass_properties()
                .local_mprops
                .world_inv_inertia(body.rotation()),
            force: Vector::ZERO,
            torque: Vector::ZERO,
            ledger: ForceLedger::default(),
        }
    }

    /// 载具在进水质量更新后同步更新质心与逆质量/逆惯量，保证本步浮力力矩使用最新质心。
    pub fn sync_mass(&mut self, body: &RigidBody) {
        self.center = body.center_of_mass();
        self.lightness = 1.0 / body.mass().max(1e-6);
        self.turning = body
            .mass_properties()
            .local_mprops
            .world_inv_inertia(body.rotation());
    }

    /// 格子里的点换到外面。
    pub fn out(&self, p: Vector) -> Vector {
        self.at + self.rotation * p
    }

    /// 格子里的方向换到外面。
    pub fn turn(&self, d: Vector) -> Vector {
        self.rotation * d
    }

    /// 外面方向换回载具局部坐标系。
    pub fn un_turn(&self, d: Vector) -> Vector {
        self.rotation.inverse() * d
    }

    /// 外面坐标换回载具局部格子坐标系。
    pub fn un_out(&self, p: Vector) -> Vector {
        self.rotation.inverse() * (p - self.at)
    }

    /// 外面某点跟着载具走的速度。
    pub fn velocity_at(&self, p: Vector) -> Vector {
        self.velocity + self.spin.cross(p - self.center)
    }

    pub fn push_at(&mut self, force: Vector, p: Vector) {
        self.force += force;
        self.torque += (p - self.center).cross(force);
    }

    /// 施加升力并记入升力中心（CoL）账本。
    pub fn push_lift(&mut self, force: Vector, p: Vector) {
        self.push_at(force, p);
        self.ledger.lift.record(self.un_out(p), self.un_turn(force));
    }

    /// 施加阻力并记入阻力中心（CoD）账本。
    pub fn push_drag(&mut self, force: Vector, p: Vector) {
        self.push_at(force, p);
        self.ledger.drag.record(self.un_out(p), self.un_turn(force));
    }

    /// 施加推力并记入推力中心（CoT）账本。
    pub fn push_thrust(&mut self, force: Vector, p: Vector) {
        self.push_at(force, p);
        self.ledger
            .thrust
            .record(self.un_out(p), self.un_turn(force));
    }

    /// 施加浮力并记入浮心（CoB）账本。
    pub fn push_buoyancy(&mut self, force: Vector, p: Vector) {
        self.push_at(force, p);
        self.ledger
            .buoyancy
            .record(self.un_out(p), self.un_turn(force));
    }

    /// 记录本步所有翼面中的最大失速混合因子。
    pub fn note_stall(&mut self, stall: f32) {
        if stall.is_finite() {
            self.ledger.max_stall = self.ledger.max_stall.max(stall);
        }
    }

    /// 在 `p` 沿单位方向 `n` 推，相当于推多重的东西。
    pub fn heft(&self, p: Vector, n: Vector) -> f32 {
        let arm = (p - self.center).cross(n);
        1.0 / (self.lightness + arm.dot(self.turning * arm))
    }

    /// 最容易转的方向上，每单位力矩带来多少角加速度（取上界）。
    pub fn nimble(&self) -> f32 {
        [Vector::X, Vector::Y, Vector::Z]
            .iter()
            .map(|&a| (self.turning * a).length())
            .fold(0.0, f32::max)
    }

    pub fn water(&self) -> &Water<'a> {
        &self.water
    }

    pub fn near_water(&self) -> bool {
        self.water.near
    }

    /// 以这一点为中心的一格沿局地水面法向有多少没在水里，0 到 1。
    pub fn wet(&self, p: Vector) -> f32 {
        if self.water.near {
            (self.water.depth(p) + 0.5).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}
