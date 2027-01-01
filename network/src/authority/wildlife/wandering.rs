//! 服务端的流浪商人调度：受 `doTraderSpawning` 门控，定期携两只饰毯驮兽到访并按期离场。

mod spot;

use super::ground::Ground;
use super::{ActorOp, ActorsRead, Wildlife};
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::dimension::DimensionId;
use anyhow::{Context, Result};
use mw_behavior::Cell;
use mw_coord::Coord;
use mw_runtime::{ActorPose, ActorSpec, Residency};
use mw_village::{
    follow_step, plan_spawn, OfferBook, PACK_BEAST_HALF_WIDTH_MM, PACK_BEAST_HEIGHT_MM,
    PACK_BEAST_KIND, PACK_BEAST_SPEED_MM_S, WANDERER_HALF_WIDTH_MM, WANDERER_HEIGHT_MM,
    WANDERER_SPEED_MM_S, WANDERING_OFFERS_JSON, WANDERING_TRADER_KIND,
};
use mw_world::environment::DEFAULT_DAY_MS;
use mw_world::sim_range::SimRange;
use mw_world::ChunkPos;

/// 附近没有干地时隔多久再找一次。
const RETRY_MS: u64 = 30_000;

pub(super) const WANDERING_SPEC: ActorSpec = ActorSpec {
    half_width_mm: WANDERER_HALF_WIDTH_MM,
    height_mm: WANDERER_HEIGHT_MM,
    speed_mm_s: WANDERER_SPEED_MM_S as i32,
    residency: Residency::Persistent,
};

pub(super) const PACK_BEAST_SPEC: ActorSpec = ActorSpec {
    half_width_mm: PACK_BEAST_HALF_WIDTH_MM,
    height_mm: PACK_BEAST_HEIGHT_MM,
    speed_mm_s: PACK_BEAST_SPEED_MM_S as i32,
    residency: Residency::Persistent,
};

impl Wildlife {
    /// 推进两只饰毯驮兽沿拴绳跟随在场流浪商人（纯 64 位整数运算）。
    pub(super) fn tend_wandering(
        &mut self,
        _cells: &dyn Fn([Coord; 3]) -> Option<Cell>,
        dt_ms: u64,
        sim: Option<&SimRange>,
    ) {
        let Some(visit) = self.village.state.wandering.active().cloned() else {
            return;
        };
        let Some(trader_pose) = self.villager_pose(visit.trader_id) else {
            return;
        };
        let tc = trader_pose.chunk();
        if sim.is_some_and(|r| !r.contains(ChunkPos::new(tc.x, tc.y, tc.z))) {
            return;
        }
        let mut ops = Vec::with_capacity(2);
        for (slot, &escort_id) in visit.escorts.iter().enumerate() {
            let Some(cur) = self
                .actors
                .book()
                .active()
                .find(|r| r.id == escort_id)
                .map(|r| r.pose)
            else {
                continue;
            };
            let next_pos = follow_step(trader_pose.pos_mm, cur.pos_mm, slot, dt_ms);
            if next_pos != cur.pos_mm {
                ops.push(ActorOp::SetPose {
                    id: escort_id,
                    pose: ActorPose {
                        pos_mm: next_pos,
                        vel_mm_s: [0, cur.vel_mm_s[1], 0],
                        yaw_mdeg: cur.yaw_mdeg,
                    },
                });
            }
        }
        if !ops.is_empty() {
            self.run_actor_ops(ops);
        }
    }
}

impl AuthorityState {
    /// 检查流浪商人到期离场与定期生成（仅主维度、尊重 `doTraderSpawning` 规则）。
    pub(in crate::authority) fn step_wandering(&mut self) -> Result<()> {
        if self.route.cur_dim != DimensionId::main() {
            return Ok(());
        }
        let now_ms = self.wildlife.environment().sim_ms();
        if self.wildlife.village.state.wandering.is_expired(now_ms) {
            if let Some((trader_id, escorts)) = self.wildlife.village.state.wandering.clear() {
                self.wildlife.despawn(trader_id);
                for id in escorts {
                    self.wildlife.despawn(id);
                }
            }
            return Ok(());
        }
        if !self.server.srv_world.gamerules.do_trader_spawning {
            return Ok(());
        }
        // 新建世界首拍先登记首个到访延迟（1 个游戏日），避免开档瞬间在出生点贴脸生成。
        {
            let w = &mut self.wildlife.village.state.wandering;
            if w.active.is_none() && w.visit_index == 0 && w.next_spawn_ms == 0 {
                w.next_spawn_ms = now_ms.saturating_add(DEFAULT_DAY_MS);
                return Ok(());
            }
        }
        if !self.wildlife.village.state.wandering.should_spawn(now_ms) {
            return Ok(());
        }
        let Some((_, feet)) = self.online_feet().into_iter().next() else {
            return Ok(());
        };
        let player_cell = [
            feet[0].floor() as Coord,
            feet[1].floor() as Coord,
            feet[2].floor() as Coord,
        ];
        let seed = self.tools.angling.dim_seed(&self.route.cur_dim) as u64;
        let visit_idx = self.wildlife.village.state.wandering.visit_index;
        let book = OfferBook::from_json(WANDERING_OFFERS_JSON)
            .map_err(|e| anyhow::anyhow!("wandering offers: {e:?}"))?;
        let mut plan = plan_spawn(seed, visit_idx, player_cell, now_ms, DEFAULT_DAY_MS, &book);
        // 玩家在海上或半空时不能照搬脚位高度，挪到干地上；附近没有就过一会儿再来。
        let (_, terrain) = self
            .dim
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain unavailable")?;
        let ground = Ground::new(&terrain.chunks, &self.catalog.block_table);
        let cells = |p: [Coord; 3]| ground.block(p).map(|id| ground.cell(p, id));
        let Some(trader_cell) = spot::dry_spot(&cells, plan.trader_cell) else {
            self.wildlife.village.state.wandering.next_spawn_ms = now_ms.saturating_add(RETRY_MS);
            return Ok(());
        };
        plan.trader_cell = trader_cell;
        plan.escort_cells = plan
            .escort_cells
            .map(|want| spot::dry_spot(&cells, want).unwrap_or(trader_cell));
        let to_mm = |c: [Coord; 3]| {
            [
                c[0].saturating_mul(1_000).saturating_add(500),
                c[1].saturating_mul(1_000),
                c[2].saturating_mul(1_000).saturating_add(500),
            ]
        };
        let Ok(trader_id) = self
            .wildlife
            .spawn_persistent(WANDERING_TRADER_KIND, to_mm(plan.trader_cell))
        else {
            return Ok(());
        };
        let Ok(e0) = self
            .wildlife
            .spawn_persistent(PACK_BEAST_KIND, to_mm(plan.escort_cells[0]))
        else {
            self.wildlife.despawn(trader_id);
            return Ok(());
        };
        let Ok(e1) = self
            .wildlife
            .spawn_persistent(PACK_BEAST_KIND, to_mm(plan.escort_cells[1]))
        else {
            self.wildlife.despawn(trader_id);
            self.wildlife.despawn(e0);
            return Ok(());
        };
        self.wildlife.village.state.wandering.install(
            trader_id,
            [e0, e1],
            &plan,
            now_ms,
            DEFAULT_DAY_MS,
        );
        Ok(())
    }
}
