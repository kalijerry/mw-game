//! 单机旋转居住舱试验场景：静止、正转、反转、平滑变速与失重区返回入口。
//!
//! 仅布置场景、材质跑道、落点标记与初态，不切换任何物理规则。
use super::SpaceHost;
use crate::game::VoxelGame;
use mw_motion::Time;
use mw_space_store::SpaceKey;
use mw_space_walk::{ring_shape_of, SurfaceConstraint};

impl SpaceHost {
    /// 指定大环所处的外层重力加速度：显式真空/轨道环为零，其余取本维度统一重力表加速度。
    pub(in crate::spaces) fn ring_external_gravity(&self, key: SpaceKey) -> [f64; 3] {
        if self.vacuum.contains(&key) {
            [0.0; 3]
        } else {
            self.dim_gravity_accel()
        }
    }
}

/// 可重复进入的旋转居住舱试验转速预设（只布置初态，不切换物理规则）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RingSpinMode {
    /// 静止（无转速、零离心载荷）。
    Rest,
    /// 正向旋转，给定周期（秒）。
    Forward {
        /// 旋转一周的秒数（须为正有限值）。
        lap_seconds: f64,
    },
    /// 反向旋转，给定周期（秒）。
    Reverse {
        /// 旋转一周的秒数（须为正有限值）。
        lap_seconds: f64,
    },
}

impl RingSpinMode {
    /// 换算为有符号周期（秒）；`0.0` 表示静止。
    #[must_use]
    pub fn signed_lap_seconds(self) -> f64 {
        match self {
            Self::Rest => 0.0,
            Self::Forward { lap_seconds } => lap_seconds.abs(),
            Self::Reverse { lap_seconds } => -lap_seconds.abs(),
        }
    }
}

impl VoxelGame {
    /// 设置或清除指定大环的真空/轨道环境标记（外部重力为零）；主世界环默认承受行星重力。
    pub fn set_ring_vacuum(&mut self, key: SpaceKey, vacuum: bool) -> Result<(), String> {
        if !self.dim.spaces.rings.contains_key(&key) {
            return Err("找不到指定大环".into());
        }
        if vacuum && self.dim.spaces.owners.contains_key(&key) {
            return Err("熔星炉维修环位于主世界重力场内，不能设为真空".into());
        }
        if vacuum {
            self.dim.spaces.vacuum.insert(key);
        } else {
            self.dim.spaces.vacuum.remove(&key);
        }
        if self.dim.spaces.rider.current() == Some(key) {
            let ext_g = self.dim.spaces.ring_external_gravity(key);
            self.dim.spaces.rider.set_external_gravity(ext_g);
        }
        self.dim.spaces.fall.wake_space(key);
        Ok(())
    }

    /// 指定大环是否显式声明为真空/轨道环境（外部重力为零）。
    #[must_use]
    pub fn is_ring_vacuum(&self, key: SpaceKey) -> bool {
        self.dim.spaces.vacuum.contains(&key)
    }

    /// 当前独立大环附着约束。
    #[must_use]
    pub fn ring_constraint(&self) -> Option<SurfaceConstraint> {
        self.dim.spaces.rider.constraint()
    }

    /// 读取玩家在指定大环上的法向支持载荷（格/秒²）与是否受磁力靴约束（供星航 HUD 使用）。
    #[must_use]
    pub(crate) fn ring_hud_load(&self, key: SpaceKey) -> (f64, bool) {
        let on_this = self.dim.spaces.rider.current() == Some(key);
        let contact = self.dim.spaces.rider.contact();
        let constrained = on_this && (contact.constrained || self.ring_constraint().is_some());
        if on_this && contact.normal_load_per_mass.abs() > 1e-4 {
            return (contact.normal_load_per_mass, constrained);
        }
        let spin_load = self
            .dim
            .spaces
            .rings
            .get(&key)
            .and_then(|ring| {
                let shape = ring_shape_of(self.dim.spaces.spaces.get(key)?);
                let now =
                    Time::from_ms(i64::try_from(self.dim.simulation.now_ms()).unwrap_or(i64::MAX));
                let ext_g = self.dim.spaces.ring_external_gravity(key);
                let (_, sample) = ring.frame_sample_for(shape, now, ext_g)?;
                let omega = sample.spin_local[2];
                Some(omega * omega * shape.inner_deck_radius())
            })
            .unwrap_or(0.0);
        (spin_load, constrained)
    }
}
