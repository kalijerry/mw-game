//! 联机：没人坐的船和矿车按 `mw-transport` 的规则自己动，和单机同一套。
//!
//! 有人坐着时由那位玩家的脚步带着走，在会动的甲板上归 `mw-passengers`，这里都不碰。

use super::fall::is_rail;
use super::Wildlife;
use crate::authority::decks::Land;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_mod_actors::{ActorsRead, Op as ActorOp};
use mw_passengers::WorldView;
use mw_runtime::ActorPose;
use mw_sandbox::rail::BOOSTER_BLOCK;
use mw_transport::{drift_boat, drift_cart, CellVec, Rail, RailView, Wagon, BOAT_KIND, CART_KIND};
use mw_world::sim_range::SimRange;
use mw_world::{BlockAccess, BlockPos, ChunkPos, Coord};
use std::collections::{BTreeMap, BTreeSet};

/// 没人坐的载具此刻的运动状态，按实体编号。停稳的不记；重开服务端后从静止算起。
#[derive(Default)]
pub(super) struct Adrift {
    /// 船的速度，格/秒。
    boats: BTreeMap<u64, [f32; 3]>,
    carts: BTreeMap<u64, Wagon>,
}

/// 地形里的铁轨。没载入的区块读不到。
struct Rails<'a> {
    land: Land<'a>,
    names: &'a [String],
}

impl RailView for Rails<'_> {
    fn rail(&self, c: CellVec) -> Option<Rail> {
        let id = self.land.block(BlockPos::new(c.x, c.y, c.z))?;
        match self.names.get(id.0 as usize)? {
            n if n == BOOSTER_BLOCK => Some(Rail::Booster),
            n if is_rail(n) => Some(Rail::Plain),
            _ => None,
        }
    }
}

impl AuthorityState {
    /// 每个固定步长一次。
    pub(super) fn step_adrift(&mut self) -> Result<()> {
        let sim = self.sim_range();
        let boats = self.wildlife.unridden(BOAT_KIND, sim.as_ref());
        let carts = self.wildlife.unridden(CART_KIND, sim.as_ref());
        self.wildlife.adrift.keep(&boats, &carts);
        if boats.is_empty() && carts.is_empty() {
            return Ok(());
        }
        let blocks = self.deck_blocks()?;
        let (_, terrain) = self
            .dim
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain unavailable")?;
        let land = Land(terrain);
        let view = WorldView::new(&land, &*blocks);
        let rails = Rails {
            land: Land(terrain),
            names: &self.catalog.block_names,
        };
        let dt = self.world.tick_ms() as f32 / 1_000.0;
        for (id, old) in boats {
            let known = &mut self.dim.wildlife.adrift.boats;
            let vel = known.remove(&id).unwrap_or_default();
            let (at, yaw) = (old.pos_mm, old.yaw_mdeg);
            let (pos_mm, vel) = drift_boat(&view, &self.motion.physics, at, yaw, vel, dt);
            known.extend(vel.map(|v| (id, v)));
            self.dim.wildlife.put(id, old, pos_mm, yaw);
        }
        for (id, old) in carts {
            let known = &mut self.dim.wildlife.adrift.carts;
            let was = known.remove(&id);
            let at = (old.pos_mm, old.yaw_mdeg);
            let (pos_mm, yaw, now) = drift_cart(&view, &rails, &self.motion.physics, at, was, dt);
            known.extend(now.map(|c| (id, c)));
            self.dim.wildlife.put(id, old, pos_mm, yaw);
        }
        Ok(())
    }
}

impl Adrift {
    /// 有人坐上去、被甲板带走或收走的，丢掉旧速度。
    fn keep(&mut self, boats: &[(u64, ActorPose)], carts: &[(u64, ActorPose)]) {
        let [boats, carts] =
            [boats, carts].map(|l| l.iter().map(|(id, _)| *id).collect::<BTreeSet<_>>());
        self.boats.retain(|id, _| boats.contains(id));
        self.carts.retain(|id, _| carts.contains(id));
    }
}

impl Wildlife {
    fn unridden(&self, kind: &str, sim: Option<&SimRange>) -> Vec<(u64, ActorPose)> {
        let names = self.actors.names();
        let active = self.actors.book().active();
        active
            .filter(|r| names.name(r.kind) == Some(kind))
            .filter(|r| !self.ridden(r.id) && !self.carried(r.id))
            .filter(|r| {
                let c = r.pose.chunk();
                sim.is_none_or(|s| s.contains(ChunkPos::new(c.x, c.y, c.z)))
            })
            .map(|r| (r.id, r.pose))
            .collect()
    }

    /// 挪到新位置。速度只记在内存里：台账会按水平速度再推一遍。
    fn put(&mut self, id: u64, old: ActorPose, pos_mm: [Coord; 3], yaw_mdeg: i32) {
        let pose = ActorPose {
            pos_mm,
            vel_mm_s: [0; 3],
            yaw_mdeg,
        };
        if pose != old {
            self.run_actor_op(ActorOp::SetPose { id, pose });
        }
    }
}
