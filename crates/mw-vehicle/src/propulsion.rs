//! 推进与浮力耦合：螺旋桨随空气密度衰减、竖直升力桨倾斜余弦、滑流尾流锥与热力气囊浮力。
//!
//! 遵循决策 0013 §2.3（方案 A：`k_buoy = 10.0`）与 §5.3（`T(rho) = T_0 * (rho / rho_0)`）：
//! - 真空中（`rho_air == 0.0`）空气螺旋桨推力与气囊浮力均严格为零；
//! - 无人驾驶（`!c.manned`）时所有螺旋桨（含竖直升力桨）停止输出，不再自动悬停；
//! - 加热器具备有限升温速率与热惯性冷却，避免“1 个加热器与 10 个加热器无差别瞬时悬停”。
use crate::body::Frame;
use crate::cell::{Cell3, Part, DIRS};
use crate::drive::Controls;
use crate::grid::{mid, Grid};
use crate::skin::point;
use crate::tune::Tune;
use mw_physics::{
    gas_buoyancy_delta, MediumSample, DEFAULT_SEA_AIR_DENSITY, DEFAULT_WATER_DENSITY,
};
use rapier3d::prelude::Vector;

/// 飞艇热力/轻气浮力倍率 `k_buoy`（见决策 0013 §2.3 方案 A，待实机校准）。
pub const GAS_BUOYANCY_GAIN: f32 = 10.0;
/// 加热器满温相对环境温度的最大温升（K；海平面 288 K 时温差密度比恰好为 `0.5`）。
pub const BURNER_MAX_DELTA_K: f32 = 288.0;
/// 单个加热器每秒最大升温速率（`heat` 归一化单位/秒）。
pub const BURNER_HEAT_RATE: f32 = 0.55;
/// 关闭加热器后的自然冷却速率（`heat` 归一化单位/秒）。
pub const GAS_COOLING_RATE: f32 = 0.15;
/// 水中螺旋桨螺距速度上限相对空气螺旋桨的比例。
const WATER_PROP_SPEED_FACTOR: f32 = 0.42;
/// 水中高速滑移产生的空化效率衰减系数。
const WATER_CAVITATION_LOSS: f32 = 0.25;
/// 螺旋桨滑流尾流锥有效长度（格）。
const WASH_LEN: f32 = 18.0;
/// 螺旋桨滑流尾流锥起点半径（格）。
const WASH_BASE_RADIUS: f32 = 1.6;
/// 滑流尾流锥随下游距离的扩散率。
const WASH_SPREAD: f32 = 0.07;

/// 单个水平螺旋桨产生的下游滑流尾流锥。
#[derive(Clone, Copy, Debug)]
pub(crate) struct PropWash {
    /// 螺旋桨世界坐标位置。
    pub origin: Vector,
    /// 螺旋桨推力方向（世界坐标单位向量；下游尾流方向为 `-thrust_dir`）。
    pub thrust_dir: Vector,
    /// 螺旋桨出口处的等效滑流速度（格/秒，已随空气密度缩放）。
    pub speed: f32,
}

impl PropWash {
    /// 返回世界点 `p` 处在尾流锥内时叠加到翼面相对空速的矢量。
    #[must_use]
    pub fn velocity_at(&self, p: Vector) -> Vector {
        if self.speed <= 0.0 {
            return Vector::ZERO;
        }
        let rel = p - self.origin;
        // 下游位于推力反方向 `-thrust_dir`。
        let downstream = -rel.dot(self.thrust_dir);
        if downstream <= 0.0 || downstream > WASH_LEN {
            return Vector::ZERO;
        }
        let radial = (rel + self.thrust_dir * downstream).length();
        let radius = WASH_BASE_RADIUS + downstream * WASH_SPREAD;
        if radial > radius {
            return Vector::ZERO;
        }
        let axial_fade = 1.0 - downstream / WASH_LEN;
        let radial_fade = 1.0 - radial / radius;
        self.thrust_dir * (self.speed * axial_fade * radial_fade)
    }
}

/// 空气螺旋桨推进器随当地空气密度的衰减系数。
///
/// 真空（`rho_air <= 0.0`）时严格返回 `0.0`。
#[must_use]
pub fn air_thrust_factor(rho_air: f32) -> f32 {
    if !rho_air.is_finite() || rho_air <= 0.0 {
        return 0.0;
    }
    (rho_air / DEFAULT_SEA_AIR_DENSITY as f32).clamp(0.0, 2.0)
}

/// 根据当地介质样本与加热状态 `heat` 计算单格气室的浮力。
///
/// 调用 [`mw_physics::gas_buoyancy_delta`] 并乘以 `k_buoy = 10.0`；在海平面 `288 K`、`heat = 1.0`
/// 下精确等于 `5.20`，在真空中严格等于 `0.0`。
#[must_use]
pub fn gas_lift_per_cell(med: &MediumSample, gravity: f32, heat: f32) -> f32 {
    let h = if heat.is_finite() {
        heat.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if h <= 0.0 || gravity <= 0.0 || !gravity.is_finite() || med.air_density <= 0.0 {
        return 0.0;
    }
    let t_amb = med.temperature_k;
    let t_gas = t_amb + f64::from(h) * f64::from(BURNER_MAX_DELTA_K);
    let delta_rho = gas_buoyancy_delta(med.air_density, t_amb, t_gas);
    // 归一化系数 2.0 使海平面满温（温差比 0.5）精确匹配 ADR-0013 方案 A 的 k_buoy * rho_0 * g。
    (f64::from(GAS_BUOYANCY_GAIN) * (delta_rho * 2.0) * f64::from(gravity)) as f32
}

/// 推进器与加热器的几何与数量。
#[derive(Clone, Debug, Default)]
pub(crate) struct Propulsors {
    pub engines: usize,
    pub motors: Vec<Cell3>,
    pub props: Vec<(Vector, Vector)>,
    pub twin: bool,
    pub center: Vector,
    pub burners: usize,
    pub gyros: usize,
}

impl Propulsors {
    pub(crate) fn read(
        grid: &Grid,
        center: Vector,
        ballast: &mut crate::drive::ballast::Ballast,
    ) -> Self {
        let (mut tanks, mut pumps) = (Vec::new(), Vec::new());
        let mut p = Self {
            center,
            twin: !grid.iter().any(|(_, c)| c.part == Part::Wheel),
            ..Self::default()
        };
        for (c, cell) in grid.iter() {
            let at = point(mid(c));
            match cell.part {
                Part::Engine => p.engines += 1,
                Part::Motor => p.motors.push(c),
                Part::Ballast => tanks.push(c),
                Part::Pump => pumps.push(at),
                Part::Burner => p.burners += 1,
                Part::Gyro => p.gyros += 1,
                Part::Propeller(d) => {
                    let d = DIRS[usize::from(d).min(5)];
                    p.props
                        .push((at, Vector::new(d[0] as f32, d[1] as f32, d[2] as f32)));
                }
                _ => {}
            }
        }
        ballast.refresh(tanks, pumps);
        p
    }

    pub(crate) fn push(&self, current: f32, tune: &Tune) -> f32 {
        let live = current.clamp(0.0, self.motors.len() as f32);
        self.engines as f32 * tune.engine_push + live * tune.motor_push
    }

    /// 电动机此刻请求的输出比例（`0.0..=1.0`）；无人驾驶时严格返回 `0.0`。
    pub(crate) fn effort(&self, c: &Controls) -> f32 {
        if self.motors.is_empty() || !c.manned {
            return 0.0;
        }
        if self.props.iter().any(|(_, d)| d.y != 0.0) {
            1.0
        } else if self.twin && !self.props.is_empty() {
            c.throttle.abs().max(c.steer.abs())
        } else {
            c.throttle.abs()
        }
    }

    /// 车轮分到的地面驱动力：带水平螺旋桨的飞机仍保留低速滑行驱动份额。
    pub(crate) fn wheel_push(&self, current: f32, tune: &Tune) -> f32 {
        let total = self.push(current, tune);
        if self.props.iter().any(|(_, d)| d.y == 0.0) {
            total * 0.2
        } else {
            total
        }
    }

    /// 步进加热器温度（`0.0..=1.0`），体现有限加热速率与自然冷却热惯性。
    pub(crate) fn step_heat(
        &self,
        current_heat: f32,
        f: &Frame,
        weight: f32,
        full_lift: f32,
        c: &Controls,
        dt: f32,
    ) -> f32 {
        let heat = if current_heat.is_finite() {
            current_heat.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if self.burners == 0 || full_lift <= 0.0 || dt <= 0.0 {
            return (heat - GAS_COOLING_RATE * dt.max(0.0)).max(0.0);
        }
        let target_heat = if !c.manned {
            0.0
        } else {
            let want_vy = c.lift * 5.0;
            let u = (weight / full_lift * (1.0 + 0.12 * (want_vy - f.velocity.y))).clamp(0.0, 1.0);
            // 反解 `2 * h / (1 + h) = u`，使目标悬停比对应准确温升档位。
            (u / (2.0 - u)).clamp(0.0, 1.0)
        };
        if target_heat > heat {
            let rate = self.burners as f32 * BURNER_HEAT_RATE;
            (heat + rate * dt).min(target_heat)
        } else {
            let vent = if c.manned && c.lift < 0.0 {
                (-c.lift) * BURNER_HEAT_RATE
            } else {
                0.0
            };
            let cool = GAS_COOLING_RATE + vent;
            (heat - cool * dt).max(target_heat)
        }
    }

    /// 施加所有螺旋桨推力并收集水平螺旋桨产生的滑流尾流锥。
    pub(crate) fn apply_props(
        &self,
        f: &mut Frame,
        (c, current): (&Controls, f32),
        weight: f32,
        med: &MediumSample,
        tune: &Tune,
    ) -> Vec<PropWash> {
        let mut washes = Vec::new();
        if !c.manned || self.props.is_empty() {
            return washes;
        }
        let share = self.push(current, tune) / self.props.len().max(1) as f32;
        if share <= 0.0 {
            return washes;
        }
        let stream = 16.7 * (share / tune.engine_push.max(1e-3)).min(1.0);
        let air_f = air_thrust_factor(med.air_density as f32);
        let water_f = (med.water_density as f32 / DEFAULT_WATER_DENSITY as f32).clamp(0.0, 2.0);
        for &(at, dir) in &self.props {
            let (p, d) = (f.out(at), f.turn(dir));
            let wet = f.wet(p);
            let medium_f = air_f * (1.0 - wet) + water_f * wet;
            if medium_f <= 0.0 {
                continue;
            }
            let flow = (f.velocity_at(p) - f.water().orbital(p) * wet).dot(d);
            let level = if dir.y != 0.0 {
                // 竖直桨按倾斜后的真实矢量施力，垂向分量自然乘以 cos(tilt)。
                let available = (share * self.props.len() as f32 * medium_f).max(1e-6);
                let hover = weight / available;
                hover * (1.0 + 0.25 * (c.lift * 5.0 - f.velocity.y))
            } else {
                let x = at.x - self.center.x;
                let split = if self.twin && x.abs() > 0.6 {
                    -c.steer * x.signum()
                } else {
                    0.0
                };
                -(c.throttle + split) * dir.z + c.steer * dir.x
            };
            let level = level.clamp(-1.0, 1.0);
            let air_top = tune.propeller_speed;
            let water_top = tune.propeller_speed * WATER_PROP_SPEED_FACTOR;
            let top = air_top * (1.0 - wet) + water_top * wet;
            let slip_ratio = (flow.abs() / water_top.max(1e-3)).clamp(0.0, 1.0);
            let cav_eff = 1.0 - wet * WATER_CAVITATION_LOSS * slip_ratio * slip_ratio;
            let fade = (1.0 - flow * level.signum() / top.max(1e-3)).clamp(0.0, 1.2) * cav_eff;
            f.push_thrust(d * (share * level * fade * medium_f), p);
            if dir.y == 0.0 && level.abs() > 1e-4 {
                washes.push(PropWash {
                    origin: p,
                    thrust_dir: d,
                    speed: level.abs() * stream * fade.min(1.0) * medium_f,
                });
            }
        }
        washes
    }
}
