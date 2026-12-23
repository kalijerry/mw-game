//! 单机旋转居住舱试验场景：静止、正转、反转、平滑变速与失重区返回入口。
//!
//! 仅布置场景、材质跑道、落点标记与初态，不切换任何物理规则。
use super::{RingPlan, SpaceHost};
use crate::game::VoxelGame;
use glam::{DVec3, Vec3};
use mw_forge_ring::GardenRing;
use mw_motion::Time;
use mw_player::Carried;
use mw_ring::RingShape;
use mw_space_store::SpaceKey;
use mw_space_walk::{ring_shape_of, Ring, SurfaceConstraint};
use mw_world::{BlockPos, BlockRegistry};

/// 显式真空/轨道大环在附加数据扩展行里的持久化标记。
pub(in crate::spaces) const VACUUM_TAG: &str = mw_space_walk::RING_VACUUM_TAG;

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
    /// 在当前维度布置一座可重复进入的单机旋转居住舱试验环（含石质跑道、冰面滑道与落点标记）。
    ///
    /// 仅布置场景与初态，不切换任何物理规则。返回 `(环编号, 内甲板入口世界坐标)`。
    pub fn spawn_habitat_test_ring(
        &mut self,
        mode: RingSpinMode,
    ) -> Result<(SpaceKey, DVec3), String> {
        let feet = self.player.body.pos;
        // 摆位和表皮跟现成大环一样，只是轴朝正北、转速按试验档位。
        let ahead = GardenRing::ahead(feet.to_array(), &*self.registry)?;
        let plan = RingPlan {
            center: ahead.center,
            heading: 0.0,
            lap_seconds: mode.signed_lap_seconds(),
            skin: ahead.skin,
        };
        let key = self.spawn_ring(&plan)?;
        self.set_ring_vacuum(key, true)?;
        let ice = self.registry.lookup("base:ice");
        let stone = self.registry.lookup("base:stone");
        if let Some(space) = self.dim.spaces.spaces.get_mut(key) {
            if let Some(id) = ice {
                for u in 10..26 {
                    space.set(BlockPos::new(u, -1, 14), id);
                }
            }
            if let Some(id) = stone {
                for u in 0..8 {
                    space.set(BlockPos::new(u, -1, 10), id);
                }
                // 入口落点标记柱（位于步道旁侧，便于观察科里奥利偏移）。
                space.set(BlockPos::new(0, 0, 12), id);
            }
            space.take_changes();
        }
        let entrance = self.ring_entrance_world(key).ok_or("试验环姿态不可用")?;
        Ok((key, entrance))
    }

    /// 平滑调整大环转速（支持静止、正转、反转和平滑变速），不制造瞬时跳变。
    pub fn set_ring_spin(
        &mut self,
        key: SpaceKey,
        mode: RingSpinMode,
        over_ms: u32,
    ) -> Result<(), String> {
        let ring = self
            .dim
            .spaces
            .rings
            .get(&key)
            .copied()
            .ok_or("找不到指定大环")?;
        let now_ms = i64::try_from(self.dim.simulation.now_ms()).unwrap_or(i64::MAX);
        let lap = mode.signed_lap_seconds();
        let target_rev_s = if lap == 0.0 { 0.0 } else { 1.0 / lap };
        let next = Ring {
            drive: ring.drive.retarget(now_ms, target_rev_s, over_ms),
            ..ring
        };
        self.dim.spaces.attach(key, next)?;
        self.dim.spaces.fall.wake_space(key);
        Ok(())
    }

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

    /// 设置或移除玩家在独立大环上的显式附着约束（例如磁力靴开关）。
    pub fn set_ring_constraint(&mut self, constraint: Option<SurfaceConstraint>) {
        self.dim.spaces.rider.set_constraint(constraint);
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

    /// 从失重区或任意位置把玩家送回指定大环内甲板入口（共转、清掉路径历史）。
    pub fn return_to_ring_entrance(&mut self, key: SpaceKey) -> Result<(), String> {
        let ring = self
            .dim
            .spaces
            .rings
            .get(&key)
            .copied()
            .ok_or("找不到指定大环")?;
        let shape = self
            .dim
            .spaces
            .spaces
            .get(key)
            .map_or_else(RingShape::standard, ring_shape_of);
        let now = Time::from_ms(i64::try_from(self.dim.simulation.now_ms()).unwrap_or(i64::MAX));
        let placed = ring.placed_for(shape, now).ok_or("大环姿态不可用")?;
        let pos = DVec3::new(0.5, 0.0, 10.5);
        let carried = Carried {
            pos,
            previous: pos,
            vel: Vec3::ZERO,
            look: self.player.look,
        };
        self.player.carry(carried);
        self.player.body.on_ground = false;
        self.player.body.contact = None;
        self.dim.spaces.rider = mw_space_walk::Rider::inside(key, placed);
        self.dim.spaces.rider.forget_path();
        self.dim.spaces.stash = Some(crate::spaces::Stash {
            inner: carried,
            shown: None,
            on_ground: false,
            crouching: false,
        });
        Ok(())
    }

    fn ring_entrance_world(&self, key: SpaceKey) -> Option<DVec3> {
        let ring = self.dim.spaces.rings.get(&key)?;
        let shape = ring_shape_of(self.dim.spaces.spaces.get(key)?);
        let now = Time::from_ms(i64::try_from(self.dim.simulation.now_ms()).unwrap_or(i64::MAX));
        let placed = ring.placed_for(shape, now)?;
        let p = placed.point_out([0.5, 0.0, 10.5]);
        Some(DVec3::from(p))
    }
}
