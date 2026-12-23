//! 附着空间重力方块 120 Hz 步进、参考系唤醒、落定回写与外层 `Fleet::spawn_loose` 交接。

use super::FrameSig;
use crate::game::VoxelGame;
use crate::spaces::SpaceHost;
use crate::survival::Survival;
use mw_motion::Time;
use mw_physics::PhysicsRegistry;
use mw_space::{Grid, Placed};
use mw_space_fall::{SpaceEnv, StepOutcome};
use mw_space_store::SpaceKey;
use mw_space_walk::ring_shape_of;
use std::collections::BTreeSet;

impl SpaceHost {
    /// 构造指定附着空间在 `step_ms` 时刻的真实物理 [`SpaceEnv`]（严禁使用渲染插值姿态 `shown`）。
    ///
    /// - 大环：使用 `ring.frame_sample_for(shape, now, self.ring_external_gravity(key))`，
    ///   不引入假重力特判（真空环外层重力为零，熔星炉/花园环按维度统一重力表与旋转叠加）；
    /// - 载具：仅对有核心载具启用（避免外层无核心碎块递归触发），使用 `fleet.pose` 与 `fleet.frame_sample`。
    pub(super) fn fall_env<'a>(
        &self,
        key: SpaceKey,
        step_ms: u64,
        physics: &'a PhysicsRegistry,
    ) -> Option<SpaceEnv<'a>> {
        let space = self.spaces.get(key)?;
        if let Some(ring) = self.rings.get(&key) {
            let now = Time::from_ms(i64::try_from(step_ms).unwrap_or(i64::MAX));
            let ext_g = self.ring_external_gravity(key);
            let shape = ring_shape_of(space);
            let (placed, sample) = ring.frame_sample_for(shape, now, ext_g)?;
            return Some(SpaceEnv::new(placed, sample).with_physics(physics));
        }
        let fleet = &self.yard.as_ref()?.fleet;
        fleet.core(key)?;
        let pose = fleet.pose(key)?;
        let sample = fleet.frame_sample(key)?;
        let (min, max) = fleet.bounds(key)?;
        let placed = Placed {
            grid: Grid::Straight,
            pose,
        };
        Some(
            SpaceEnv::new(placed, sample)
                .with_bounds(min, max)
                .with_physics(physics),
        )
    }

    /// 获取指定附着空间此刻的真实 `Placed`（供移除/停车撤出时换算外层速度）。
    pub(in crate::spaces) fn real_placed(&self, key: SpaceKey, now_ms: u64) -> Option<Placed> {
        let space = self.spaces.get(key)?;
        if let Some(ring) = self.rings.get(&key) {
            let now = Time::from_ms(i64::try_from(now_ms).unwrap_or(i64::MAX));
            return ring.placed_for(ring_shape_of(space), now);
        }
        let pose = self.yard.as_ref()?.fleet.pose(key)?;
        Some(Placed {
            grid: Grid::Straight,
            pose,
        })
    }
}

impl VoxelGame {
    /// 推进单机所有附着空间内的掉落物与重力方块物理（每帧一次，与模拟时钟对齐）。
    pub(crate) fn step_space_physics(
        &mut self,
        from_ms: u64,
        to_ms: u64,
        survival: Option<&mut Survival<'_>>,
    ) {
        self.step_active_space_drops(from_ms, to_ms);
        self.step_space_fall(from_ms, to_ms, survival);
    }

    /// 推进所有活跃附着空间的 `mw-space-fall` 120 Hz 物理，并结算落定、碎裂与离舱交接。
    pub(super) fn step_space_fall(
        &mut self,
        from_ms: u64,
        to_ms: u64,
        mut survival: Option<&mut Survival<'_>>,
    ) {
        if to_ms <= from_ms || self.remote_life.is_some() {
            return;
        }
        self.evacuate_missing_fall_bodies();
        let keys = self.active_fall_keys();
        if keys.is_empty() {
            return;
        }
        let sim_range = self.sim_range();
        let riding = self.on_space_motion().map(|(k, _)| k);
        let registry = self.registry.clone();
        let physics = self.physics.clone();

        for key in keys {
            if !self
                .dim
                .spaces
                .drop_space_active(key, to_ms, riding, &sim_range)
            {
                self.dim.spaces.fall.sim.reset_space_clock(key, to_ms);
                continue;
            }
            let Some(cur_env) = self.dim.spaces.fall_env(key, to_ms, &physics) else {
                continue;
            };
            let sig = FrameSig::from_sample(&cur_env.sample);
            let woke = self
                .dim
                .spaces
                .fall
                .last_sig
                .insert(key, sig)
                .is_some_and(|prev| sig.changed_from(prev));
            if woke {
                self.dim.spaces.fall.wake_space(key);
            }
            self.dim.spaces.fall.last_placed.insert(key, cur_env.placed);

            let outcome = self.advance_one_fall_space(key, to_ms, &registry, &physics);
            self.settle_fall_outcome(key, outcome, survival.as_deref_mut());
        }
    }

    fn active_fall_keys(&self) -> Vec<SpaceKey> {
        let host = &self.dim.spaces;
        let mut keys = BTreeSet::new();
        for &key in host.rings.keys() {
            if host.fall.has_work(key) {
                keys.insert(key);
            }
        }
        if let Some(yard) = host.yard.as_ref() {
            for key in yard.fleet.keys() {
                if yard.fleet.core(key).is_some() && host.fall.has_work(key) {
                    keys.insert(key);
                }
            }
        }
        keys.into_iter().collect()
    }

    fn advance_one_fall_space(
        &mut self,
        key: SpaceKey,
        to_ms: u64,
        registry: &mw_world::Registry,
        physics: &PhysicsRegistry,
    ) -> StepOutcome {
        let host = &mut self.dim.spaces;
        let ext_g = host.ring_external_gravity(key);
        let ring = host.rings.get(&key).copied();
        let vehicle_env = if ring.is_none() {
            host.fall_env(key, to_ms, physics)
        } else {
            None
        };
        let Some(space) = host.spaces.get_mut(key) else {
            return StepOutcome::default();
        };
        if let Some(ring) = ring {
            let shape = ring_shape_of(space);
            let fallback = vehicle_env.or_else(|| {
                let now = Time::from_ms(i64::try_from(to_ms).unwrap_or(i64::MAX));
                let (placed, sample) = ring.frame_sample_for(shape, now, ext_g)?;
                Some(SpaceEnv::new(placed, sample).with_physics(physics))
            });
            let Some(fallback) = fallback else {
                return StepOutcome::default();
            };
            host.fall
                .sim
                .advance_space_to(key, space, registry, to_ms, |step_ms| {
                    let now = Time::from_ms(i64::try_from(step_ms).unwrap_or(i64::MAX));
                    ring.frame_sample_for(shape, now, ext_g)
                        .map_or(fallback, |(placed, sample)| {
                            SpaceEnv::new(placed, sample).with_physics(physics)
                        })
                })
        } else if let Some(env) = vehicle_env {
            host.fall
                .sim
                .advance_space_to(key, space, registry, to_ms, |_| env)
        } else {
            StepOutcome::default()
        }
    }
}
