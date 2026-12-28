//! 服务端附着空间重力方块 120 Hz 权威步进与模拟距离冻结门控。

use super::Decks;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::ChunkEdits;
use anyhow::Result;
use mw_motion::Time;
use mw_physics::PhysicsRegistry;
use mw_space::{Grid, Placed};
use mw_space_fall::{SpaceEnv, StepOutcome};
use mw_space_store::SpaceKey;
use mw_space_walk::{
    decode_ring_state, placed_intersects_sim_range, ring_shape_of, RING_VACUUM_TAG,
};
use mw_world::sim_range::SimRange;
use mw_world::{BlockPos, BlockRegistry};
use std::collections::BTreeSet;

impl Decks {
    /// 该大环是否显式声明为真空/轨道环境（熔星炉环忽略真空标记）。
    pub(in crate::authority) fn ring_vacuum(&self, key: SpaceKey) -> bool {
        if self.owners.contains_key(&key) {
            return false;
        }
        self.vacuum.contains(&key)
            || self.spaces.get(key).is_some_and(|s| {
                decode_ring_state(s.note())
                    .is_ok_and(|st| st.extensions.iter().any(|l| l == RING_VACUUM_TAG))
            })
    }

    /// 指定大环的外层重力加速度：显式真空环为零，其余取维度统一重力表（零假重力特判）。
    pub(in crate::authority) fn ring_external_gravity(&self, key: SpaceKey) -> [f64; 3] {
        if self.ring_vacuum(key) {
            [0.0; 3]
        } else {
            self.dim_gravity_accel()
        }
    }

    /// 获取指定附着空间此刻的真实 `Placed`（供移除或停车撤出时换算外层速度）。
    pub(in crate::authority) fn real_placed(&self, key: SpaceKey, now_ms: u64) -> Option<Placed> {
        let space = self.spaces.get(key)?;
        if let Some(ring) = self.rings.get(&key) {
            let now = Time::from_ms(i64::try_from(now_ms).ok()?);
            return ring.placed_for(ring_shape_of(space), now);
        }
        let pose = self.yard.as_ref()?.fleet.pose(key)?;
        Some(Placed {
            grid: Grid::Straight,
            pose,
        })
    }

    /// 构造指定附着空间在 `step_ms` 时刻的真实物理 [`SpaceEnv`]。
    ///
    /// - 大环：使用 `ring.frame_sample_for(shape, now, self.ring_external_gravity(key))`；
    /// - 载具：仅对有核心载具启用，避免外层无核心下落碎块递归触发。
    pub(super) fn fall_env<'a>(
        &self,
        key: SpaceKey,
        step_ms: u64,
        physics: &'a PhysicsRegistry,
    ) -> Option<SpaceEnv<'a>> {
        let space = self.spaces.get(key)?;
        if let Some(ring) = self.rings.get(&key) {
            let now = Time::from_ms(i64::try_from(step_ms).ok()?);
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

    /// 通知空间内指定格变更，唤醒其与 6 邻格的重力判定。
    pub(in crate::authority) fn notify_fall_cell(&mut self, key: SpaceKey, pos: BlockPos) {
        let space = self.spaces.get(key);
        self.fall.notify_changed(key, space, pos);
    }
}

impl AuthorityState {
    /// 推进当前维度全部活跃附着空间的 `mw-space-fall` 120 Hz 权威模拟。
    pub(in crate::authority) fn step_space_fall(&mut self) -> Result<()> {
        let now_ms = self.world.now_ms();
        self.dim
            .decks
            .fall
            .align_clocks_if_needed(&self.dim.decks.spaces, now_ms);
        self.evacuate_missing_space_falls()?;
        let keys = self.active_fall_hosts();
        if keys.is_empty() {
            return Ok(());
        }
        let blocks = self.deck_blocks()?;
        let sim_range = self.sim_range();
        let occupied = self.occupied_spaces();
        let mut any_space_change = false;
        for key in keys {
            let Some(env) = self.dim.decks.fall_env(key, now_ms, &self.motion.physics) else {
                continue;
            };
            if !self.fall_space_active(key, env.placed, &occupied, sim_range.as_ref()) {
                self.decks.fall.sim.reset_space_clock(key, now_ms);
                continue;
            }
            if self.dim.decks.fall.observe_sig(key, &env.sample) {
                self.dim.decks.fall.wake_space(key);
            }
            self.dim.decks.fall.record_placed(key, env.placed);
            let outcome = self.advance_fall_space(key, now_ms, &*blocks);
            if !outcome.removed_cells.is_empty() || !outcome.settled.is_empty() {
                any_space_change = true;
            }
            self.settle_space_fall_outcome(key, outcome)?;
        }
        if any_space_change {
            self.commit_decks(None, &ChunkEdits::new(), Vec::new())?;
        }
        Ok(())
    }

    fn active_fall_hosts(&self) -> Vec<SpaceKey> {
        let mut keys = BTreeSet::new();
        for &key in self.decks.rings.keys() {
            if self.decks.fall.has_work(key) {
                keys.insert(key);
            }
        }
        if let Some(yard) = self.decks.yard.as_ref() {
            for key in yard.fleet.keys() {
                if yard.fleet.core(key).is_some() && self.decks.fall.has_work(key) {
                    keys.insert(key);
                }
            }
        }
        keys.into_iter().collect()
    }

    fn occupied_spaces(&self) -> BTreeSet<u32> {
        let mut set: BTreeSet<u32> = self
            .online_feet()
            .into_iter()
            .filter(|(id, _)| self.route.dims.current(*id).dim == self.route.cur_dim)
            .filter_map(|(id, _)| self.aboard(id).map(|a| a.space))
            .collect();
        if let Some(yard) = self.decks.yard.as_ref() {
            for (&key, driver) in &yard.drivers {
                if self.route.dims.current(driver.player).dim == self.route.cur_dim {
                    set.insert(key.0);
                }
            }
        }
        set
    }

    fn fall_space_active(
        &self,
        key: SpaceKey,
        placed: Placed,
        occupied: &BTreeSet<u32>,
        sim_range: Option<&SimRange>,
    ) -> bool {
        let Some(range) = sim_range else {
            return true;
        };
        if occupied.contains(&key.0) {
            return true;
        }
        placed_intersects_sim_range(placed, self.decks.craft_bounds(key.0), range)
    }

    fn advance_fall_space(
        &mut self,
        key: SpaceKey,
        now_ms: u64,
        blocks: &dyn BlockRegistry,
    ) -> StepOutcome {
        let ext_g = self.decks.ring_external_gravity(key);
        let ring = self.decks.rings.get(&key).copied();
        let physics = &self.motion.physics;
        let vehicle_env = if ring.is_none() {
            self.decks.fall_env(key, now_ms, physics)
        } else {
            None
        };
        let Some(space) = self.dim.decks.spaces.get_mut(key) else {
            return StepOutcome::default();
        };
        if let Some(ring) = ring {
            let shape = ring_shape_of(space);
            let fallback = Time::from_ms(i64::try_from(now_ms).unwrap_or(i64::MAX));
            let Some((p0, s0)) = ring.frame_sample_for(shape, fallback, ext_g) else {
                return StepOutcome::default();
            };
            let base = SpaceEnv::new(p0, s0).with_physics(physics);
            self.dim
                .decks
                .fall
                .sim
                .advance_space_to(key, space, blocks, now_ms, |step_ms| {
                    let t = Time::from_ms(i64::try_from(step_ms).unwrap_or(i64::MAX));
                    ring.frame_sample_for(shape, t, ext_g)
                        .map_or(base, |(p, s)| SpaceEnv::new(p, s).with_physics(physics))
                })
        } else if let Some(env) = vehicle_env {
            self.dim
                .decks
                .fall
                .sim
                .advance_space_to(key, space, blocks, now_ms, |_| env)
        } else {
            StepOutcome::default()
        }
    }
}
