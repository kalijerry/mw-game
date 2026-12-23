//! 联机：没人坐的船按 [`mw_transport::drift_boat`] 的浮力、水阻和摩擦推进，和单机同一套规则。
//!
//! 有人坐着时由那位玩家的脚步带着走，在会动的甲板上归 `mw-passengers`，这里都不碰。

use super::Wildlife;
use crate::authority::decks::Land;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_mod_actors::{ActorsRead, Op as ActorOp};
use mw_passengers::WorldView;
use mw_runtime::ActorPose;
use mw_transport::{drift_boat, BOAT_KIND};
use mw_world::sim_range::SimRange;
use mw_world::ChunkPos;
use std::collections::BTreeMap;

impl AuthorityState {
    /// 每个固定步长一次。
    pub(super) fn step_boats(&mut self) -> Result<()> {
        let sim = self.sim_range();
        let boats = self.wildlife.loose_boats(sim.as_ref());
        self.wildlife.boats.retain(|id, _| boats.contains_key(id));
        if boats.is_empty() {
            return Ok(());
        }
        let blocks = self.deck_blocks()?;
        let (_, terrain) = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain unavailable")?;
        let land = Land(terrain);
        let view = WorldView::new(&land, &*blocks);
        let dt = self.world.tick_ms() as f32 / 1_000.0;
        for (id, old) in boats {
            let vel = self.wildlife.boats.get(&id).copied().unwrap_or_default();
            let (at, yaw) = (old.pos_mm, old.yaw_mdeg);
            let (pos_mm, vel) = drift_boat(&view, &self.physics, at, yaw, vel, dt);
            let Some(vel) = vel else {
                self.wildlife.boats.remove(&id);
                continue;
            };
            self.wildlife.boats.insert(id, vel);
            // 速度只记在内存里：台账会按水平速度再推一遍。
            let pose = ActorPose {
                pos_mm,
                vel_mm_s: [0; 3],
                yaw_mdeg: yaw,
            };
            self.wildlife.run_actor_op(ActorOp::SetPose { id, pose });
        }
        Ok(())
    }
}

/// 没人坐的船各自的速度，格/秒。停住的不记；重开服务端后从静止算起。
pub(super) type Drift = BTreeMap<u64, [f32; 3]>;

impl Wildlife {
    fn loose_boats(&self, sim: Option<&SimRange>) -> BTreeMap<u64, ActorPose> {
        let names = self.actors.names();
        let active = self.actors.book().active();
        active
            .filter(|r| names.name(r.kind) == Some(BOAT_KIND))
            .filter(|r| !self.ridden(r.id) && !self.carried(r.id))
            .filter(|r| {
                let c = r.pose.chunk();
                sim.is_none_or(|s| s.contains(ChunkPos::new(c.x, c.y, c.z)))
            })
            .map(|r| (r.id, r.pose))
            .collect()
    }
}
