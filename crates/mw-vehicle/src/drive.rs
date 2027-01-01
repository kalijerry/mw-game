//! 操作杆与动力总成调度：把推进器、有限翼展翼面与物理陀螺阻尼组合在一起。
use crate::aero::{self, AeroSurfaceSet, DEFAULT_CL_MAX};
use crate::armor::CraftArmor;
use crate::body::Frame;
use crate::cell::Cell3;
use crate::grid::Grid;
use crate::propulsion::Propulsors;
use crate::tune::Tune;
use mw_physics::MediumSample;
use rapier3d::prelude::Vector;
pub(crate) mod ballast;

/// 驾驶输入，每项在 -1 到 1 之间。没人驾驶时用默认值，等于拉着手刹。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Controls {
    /// 前进为正，后退为负。
    pub throttle: f32,
    /// 右转为正。
    pub steer: f32,
    /// 上升为正。飞艇调温度，竖直螺旋桨调推力，飞机拉杆偏转升降舵。
    pub lift: f32,
    /// 刹车。
    pub brake: bool,
    /// 有没有人在开。
    pub manned: bool,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            throttle: 0.0,
            steer: 0.0,
            lift: 0.0,
            brake: true,
            manned: false,
        }
    }
}

impl Controls {
    pub(crate) fn clean(self) -> Self {
        let f = |v: f32| {
            if v.is_finite() {
                v.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        };
        Self {
            throttle: f(self.throttle),
            steer: f(self.steer),
            lift: f(self.lift),
            ..self
        }
    }

    pub(crate) fn idle(&self) -> bool {
        self.throttle == 0.0 && self.steer == 0.0 && self.lift == 0.0
    }
}

/// 从格子里整理出来的动力与气动部件。
#[derive(Clone, Debug, Default)]
pub(crate) struct Works {
    pub propulsors: Propulsors,
    pub aero: AeroSurfaceSet,
    /// 轻蒙皮一共比钢板省下多少质量。
    pub saved: f32,
}

impl Works {
    pub fn read(grid: &Grid, center: Vector, ballast: &mut ballast::Ballast) -> Self {
        Self {
            propulsors: Propulsors::read(grid, center, ballast),
            aero: AeroSurfaceSet::read(grid, center),
            saved: grid.saved(),
        }
    }

    /// 电动机所在的格子。
    pub fn motors(&self) -> &[Cell3] {
        &self.propulsors.motors
    }

    /// 电动机此刻要出几成力，0 到 1；无人驾驶时为 0。
    pub fn effort(&self, c: &Controls) -> f32 {
        self.propulsors.effort(c)
    }

    /// 车轮分到的地面驱动力（带水平螺旋桨的飞机保留低速滑行份额）。
    pub fn wheel_push(&self, current: f32, tune: &Tune) -> f32 {
        self.propulsors.wheel_push(current, tune)
    }

    /// 失速速度 `V_s = sqrt(2 * W / (rho_air * S_main * C_Lmax))`（不含尾翼）。
    pub fn stall_speed(&self, mass: f32, tune: &Tune, med: &MediumSample) -> Option<f32> {
        aero::stall_speed(
            mass * tune.gravity,
            med.air_density as f32,
            self.aero.main_wing_area,
            DEFAULT_CL_MAX,
        )
    }

    /// 离地参考速度 `V_LOF = 1.1 * V_s`（不含尾翼与旧魔法升力系数）。
    pub fn takeoff_speed(&self, mass: f32, tune: &Tune, med: &MediumSample) -> Option<f32> {
        self.stall_speed(mass, tune, med).map(|vs| vs * 1.1)
    }

    /// 推进加热器温度（具有限升温速率与热惯性冷却）。
    pub fn step_heat(
        &self,
        current_heat: f32,
        f: &Frame,
        weight: f32,
        full: f32,
        c: &Controls,
        dt: f32,
    ) -> f32 {
        self.propulsors
            .step_heat(current_heat, f, weight, full, c, dt)
    }

    pub fn apply(
        &self,
        f: &mut Frame,
        (c, current): (&Controls, f32),
        (mass, dt): (f32, f32),
        med: &MediumSample,
        tune: &Tune,
        armor: Option<&CraftArmor>,
    ) {
        let weight = mass * tune.gravity;
        let washes = self
            .propulsors
            .apply_props(f, (c, current), weight, med, tune);
        self.aero.apply(
            f,
            c,
            &washes,
            armor,
            (
                med.air_density as f32,
                med.water_density as f32,
                Vector::ZERO,
                dt,
            ),
        );
        self.balance(f, (mass, dt), tune);
    }

    /// 陀螺仪方块：仅提供有限的物理角速度阻尼，不注入任何假压坡、抬头或偏航力矩。
    fn balance(&self, f: &mut Frame, (mass, dt): (f32, f32), tune: &Tune) {
        if self.propulsors.gyros == 0 {
            return;
        }
        let limit = self.propulsors.gyros as f32 * tune.gyro;
        let k = (mass * 20.0).min(0.4 / (dt * f.nimble()));
        let t = -f.spin * k;
        f.torque += t.clamp_length_max(limit);
    }
}
