//! 刚性水密压载格共用管路。泵改变总质量，定深调节器只发流量指令，不直接施力。

use crate::body::Frame;
use crate::craft::CraftId;
use crate::{Cell3, Controls, Mass, World};
use rapier3d::prelude::Vector;
mod distribution;

/// 每台泵的最大体积流量（格³/秒）。
const RATE: f32 = 1.5;
/// 保压与控制的持续功耗（项目功率单位/台），即使静止定深也要供给。
const IDLE: f32 = 0.5;
/// 机械效率及管路损失水头（格）。
const EFFICIENCY: f32 = 0.75;
const LOSS: f32 = 1.0;

/// 压载泵控制模式。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum BallastControl {
    /// 关泵、闭阀，保留现有水量。
    #[default]
    Off,
    /// 手动流量比例。正值注水，负值排水，绝对值上限为 1。
    Flow(f32),
    /// 将质心保持在静水面下指定深度（格）。
    Depth(f32),
    /// 跟随驾驶升降杆，松杆锁定当前深度，无人驾驶时关泵。
    Pilot,
}

/// 最近一次固定物理步的压载读数。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BallastStatus {
    /// 压载水质量。与受损船舱的非主动进水分开记录。
    pub mass: f32,
    /// 压载水体积（格³）。
    pub volume: f32,
    /// 连通压载格总容积（格³）。
    pub capacity: f32,
    /// 定深目标（格）。手动、升降中或无水时无目标。
    pub target_depth: Option<f32>,
    /// 质心相对静水面的深度（格）。
    pub depth: Option<f32>,
    /// 本步请求的总功率，包括保压和流量功。
    pub requested_power: f32,
    /// 实际使用的功率，供给不足时停泵并返回零。
    pub used_power: f32,
    /// 实际流量（格³/秒），正入负出。
    pub flow: f32,
}

#[derive(Default)]
pub(crate) struct Ballast {
    distribution: distribution::Distribution,
    pub changed: bool,
    pub hatches: Vec<crate::seal::Hatch>,
    pub hold_count: usize,
    pub control: BallastControl,
    pub available: f32,
    pub status: BallastStatus,
    pub tanks: Vec<Cell3>,
    pub pumps: Vec<Vector>,
}

pub(crate) struct Load {
    pub rho: f32,
    pub gravity: f32,
    pub dt: f32,
    pub displacement: f32,
    pub fixed_mass: f32,
}

impl Ballast {
    pub fn refresh(&mut self, tanks: Vec<Cell3>, pumps: Vec<Vector>) {
        // 改船时移除的舱带走本舱水，新舱为空；连通后再均分。
        if self.tanks != tanks {
            let kept = tanks
                .iter()
                .filter(|c| self.tanks.binary_search(c).is_ok())
                .count();
            let retained = kept as f32 / self.status.capacity.max(1.0);
            self.status.mass *= retained;
            // 满舱拆格时，比例乘回去可能向上舍入到比新容量多一个浮点间距。
            self.status.volume = (self.status.volume * retained).min(kept as f32);
            self.status.capacity = tanks.len() as f32;
            self.distribution = distribution::Distribution::of(&tanks);
            self.tanks = tanks;
            if self.tanks.is_empty() {
                self.status = BallastStatus::default();
                self.control = BallastControl::Off;
            }
        }
        self.pumps = pumps;
        self.changed = false;
    }

    pub fn active(&self, ctl: &Controls) -> bool {
        self.control != BallastControl::Off
            && (self.control != BallastControl::Pilot || ctl.manned)
            && !self.pumps.is_empty()
            && !self.tanks.is_empty()
    }

    pub fn combine(&self, base: Mass) -> Mass {
        self.distribution.combine(base, self.status.mass)
    }

    /// 先用上一步实测排水量配平，再按深度偏差和垂向速度修正所需的水重。
    /// 速度目标和流量分别限幅，泵饱和时不累积积分误差。
    fn request(&self, f: &Frame, ctl: &Controls, load: &Load, depth: f32) -> (f32, Option<f32>) {
        let old = self.status;
        let (target, speed) = match self.control {
            BallastControl::Off => return (0.0, None),
            BallastControl::Flow(flow) => return (flow * self.pumps.len() as f32 * RATE, None),
            BallastControl::Depth(target) => (Some(target), 0.0),
            BallastControl::Pilot if ctl.lift != 0.0 => (None, ctl.lift * 1.5),
            BallastControl::Pilot => (Some(old.target_depth.unwrap_or(depth)), 0.0),
        };
        if load.displacement <= 0.0 || load.gravity <= 0.0 {
            return (0.0, target);
        }
        let vy = target.map_or(speed, |d| (0.65 * (depth - d)).clamp(-1.5, 1.5));
        let accel = (vy - f.velocity.y) * 2.4;
        let neutral = load.displacement * load.rho;
        let delta = neutral - load.fixed_mass - neutral * accel / load.gravity - old.mass;
        let rho = if delta < 0.0 && old.volume > 0.0 {
            old.mass / old.volume
        } else {
            load.rho
        };
        (delta / (rho * load.dt), target)
    }

    pub fn step(&mut self, f: &Frame, ctl: &Controls, load: Load) {
        let old = self.status;
        let mut next = BallastStatus {
            mass: old.mass,
            volume: old.volume,
            capacity: old.capacity,
            depth: f.water().level_at(f.center).map(|h| h - f.center.y),
            ..BallastStatus::default()
        };
        let depth = next
            .depth
            .or(matches!(self.control, BallastControl::Flow(_)).then_some(0.0));
        if let Some(depth) = depth.filter(|_| self.active(ctl) && load.rho > 0.0 && load.dt > 0.0) {
            let (rate, target) = self.request(f, ctl, &load, depth);
            next.target_depth = target;
            // 每台泵在各自吸排口取水，按浸没台数限制注水，排水按各泵局地压头均摊。
            let mut wet = 0.0;
            let mut pressure = 0.0;
            for &port in &self.pumps {
                let local = f.water().depth(f.out(port));
                if local > 0.0 {
                    wet += 1.0;
                    pressure += local;
                }
            }
            let count = self.pumps.len() as f32;
            let flow = rate.clamp(-count * RATE, wet * RATE);
            let proposed = (old.volume + flow * load.dt).clamp(0.0, old.capacity);
            let actual = (proposed - old.volume) / load.dt;
            let head = LOSS + if actual < 0.0 { pressure / count } else { 0.0 };
            next.requested_power =
                IDLE * count + load.rho * load.gravity * actual.abs() * head / EFFICIENCY;
            if self.available >= next.requested_power {
                next.used_power = next.requested_power;
                next.flow = actual;
                next.mass = if proposed < old.volume {
                    old.mass * (proposed / old.volume)
                } else {
                    old.mass + (proposed - old.volume) * load.rho
                };
                next.volume = proposed;
            }
        }
        self.changed = next.mass != old.mass;
        self.status = next;
    }
}

impl World {
    /// 设定压载泵模式，忽略无效目标。压载格和泵缺一不可。
    pub fn set_ballast(&mut self, id: CraftId, control: BallastControl) -> bool {
        let Some(c) = self.crafts.get_mut(&id) else {
            return false;
        };
        let b = &mut c.ballast;
        if b.tanks.is_empty() || b.pumps.is_empty() {
            return false;
        }
        let clean = match control {
            BallastControl::Flow(v) if v.is_finite() => BallastControl::Flow(v.clamp(-1.0, 1.0)),
            BallastControl::Depth(v) if v >= 0.0 && v.is_finite() => control,
            BallastControl::Off | BallastControl::Pilot => control,
            _ => return false,
        };
        if b.control != clean {
            b.status.target_depth = None;
            b.control = clean;
            self.bodies[c.body].wake_up(true);
        }
        true
    }

    /// 供给压载泵的总功率（项目质量单位·格²/秒³），持续有效直到下一次设定。
    pub fn supply_pumps(&mut self, id: CraftId, power: f32) {
        if let Some(c) = self.crafts.get_mut(&id) {
            c.ballast.available = if power.is_finite() {
                power.max(0.0)
            } else {
                0.0
            };
        }
    }

    /// 读取压载水量、定深目标和泵功率需求。
    #[must_use]
    pub fn ballast_status(&self, id: CraftId) -> Option<BallastStatus> {
        self.crafts.get(&id).map(|c| c.ballast.status)
    }
}
