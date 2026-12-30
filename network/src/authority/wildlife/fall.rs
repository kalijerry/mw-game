//! 联机：每个固定步长按地形挪一下生物。牲畜自己走动（远处降频且按游戏时间补足），脚下空了的生物往下掉；
//! 工程单位和被骑着的载具不掉；空船和空矿车交给 `adrift`。

use super::ground::Ground;
use super::Wildlife;
use crate::authority::husbandry::{Round, FENCE, FODDER};
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_behavior::{fall, float, Cell};
use mw_crew::{DRONE_KIND, TRUCK_KIND};
use mw_mod_actors::{ActorsRead, Op as ActorOp};
#[cfg(feature = "husbandry")]
use mw_mod_husbandry::host::{float_draft_mm, walker};
#[cfg(not(feature = "husbandry"))]
fn float_draft_mm(_: &str) -> Option<i32> {
    None
}
#[cfg(not(feature = "husbandry"))]
fn walker(_: &str) -> Option<()> {
    None
}
use mw_runtime::ActorPose;
use mw_sandbox::rail::is_rail_block;
use mw_transport::{
    BOAT_KIND, CART_CHEST_KIND, CART_FURNACE_KIND, CART_HOPPER_KIND, CART_KIND, CART_TNT_KIND,
};
use mw_world::{ChunkPos, Coord};

pub(super) fn is_rail(name: &str) -> bool {
    is_rail_block(name)
}

impl AuthorityState {
    /// 每个固定步长让牲畜走一步，再让悬空的生物下落一段。
    pub(in crate::authority) fn step_falls(&mut self) -> Result<()> {
        let now_ms = self.world.now_ms();
        let tick_ms = u64::from(self.world.tick_ms());
        self.step_falls_span(now_ms.saturating_sub(tick_ms), now_ms)
    }

    /// 推进游戏时间区间 `[from_ms, to_ms]` 内的牲畜行为、村民与下落。
    pub(in crate::authority) fn step_falls_span(&mut self, from_ms: u64, to_ms: u64) -> Result<()> {
        let people = self.people_feet();
        self.step_falls_with_people(from_ms, to_ms, &people)
    }

    /// 测试用：显式给定玩家脚位列表推进 `[from_ms, to_ms]`。
    #[cfg(test)]
    pub(in crate::authority) fn step_falls_span_with_people(
        &mut self,
        from_ms: u64,
        to_ms: u64,
        people: &[[Coord; 3]],
    ) -> Result<()> {
        self.step_falls_with_people(from_ms, to_ms, people)
    }

    fn step_falls_with_people(
        &mut self,
        from_ms: u64,
        to_ms: u64,
        people: &[[Coord; 3]],
    ) -> Result<()> {
        let lures = self.fodder_holders();
        let sim = self.sim_range();
        let dt_ms = to_ms.saturating_sub(from_ms);
        let (_, terrain) = self
            .dim
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain unavailable")?;
        let ground = Ground::new(&terrain.chunks, &self.catalog.block_table);
        let cells = |p: [Coord; 3]| ground.block(p).map(|id| ground.cell(p, id));
        let mut skip_husbandry = false;
        if let Some(husbandry) = self.dim.husbandry.as_mut() {
            let fence = self.catalog.block_table.id(FENCE);
            let fenced = |p: [Coord; 3]| {
                let id = ground.block(p)?;
                if Some(id) == fence {
                    return Some(Cell::whole(true, true));
                }
                Some(ground.cell(p, id))
            };
            let round = Round {
                lures: &lures,
                people,
                from_ms,
                now_ms: to_ms,
                dt_ms,
                sim: sim.as_ref(),
            };
            husbandry.graze(&mut self.dim.wildlife, &fenced, &cells, round);
            skip_husbandry = true;
        }
        self.dim
            .wildlife
            .tend_villagers(&cells, dt_ms, sim.as_ref());
        self.dim
            .wildlife
            .tend_wandering(&cells, dt_ms, sim.as_ref());
        self.dim
            .wildlife
            .fall(&cells, dt_ms, sim.as_ref(), skip_husbandry);
        self.step_adrift()
    }

    /// 主维度在线玩家的脚位，毫米。
    fn people_feet(&self) -> Vec<[Coord; 3]> {
        if !self.route.cur_dim.is_main() {
            return Vec::new();
        }
        self.online_feet()
            .into_iter()
            .filter(|(id, _)| self.route.dims.current(*id).dim.is_main())
            .map(|(_, feet)| feet.map(|v| (v * 1_000.0) as Coord))
            .collect()
    }

    /// 手里拿着饲料的在线玩家脚位，毫米。牲畜只在主维度认饲料。
    fn fodder_holders(&self) -> Vec<[Coord; 3]> {
        if !self.route.cur_dim.is_main() {
            return Vec::new();
        }
        let items = self.players.registry();
        self.online_feet()
            .into_iter()
            .filter(|(id, _)| self.route.dims.current(*id).dim.is_main())
            .filter(|(id, _)| {
                let held = self.players.core(*id).and_then(|c| c.active().held());
                held.is_some_and(|s| items.get(s.item).key == FODDER)
            })
            .map(|(_, feet)| feet.map(|v| (v * 1_000.0) as Coord))
            .collect()
    }
}

impl Wildlife {
    fn fall(
        &mut self,
        cells: &dyn Fn([Coord; 3]) -> Option<Cell>,
        dt_ms: u64,
        sim: Option<&mw_world::sim_range::SimRange>,
        skip_husbandry: bool,
    ) {
        // 箭的位置由战斗宿主写，插住了不能掉下来；船和矿车在 `adrift` 里推进。
        let still = [
            DRONE_KIND,
            TRUCK_KIND,
            "base:shot_arrow",
            BOAT_KIND,
            CART_KIND,
            CART_CHEST_KIND,
            CART_HOPPER_KIND,
            CART_FURNACE_KIND,
            CART_TNT_KIND,
            // 首领自己飞，重力归它的招式管。
            mw_mainline::ENTITY_SANCTUM_WARDEN,
        ];
        let fallen: Vec<(u64, ActorPose)> = self
            .actors
            .book()
            .active()
            .filter(|r| {
                let c = r.pose.chunk();
                if sim.is_some_and(|range| !range.contains(ChunkPos::new(c.x, c.y, c.z))) {
                    return false;
                }
                let name = self.actors.names().name(r.kind);
                // 敌怪的下落与击退在战斗宿主里一起结算；畜牧生物已在降频调度中完成下落。
                let other = name.is_some_and(|n| {
                    still.contains(&n)
                        || n.starts_with("base:mob_")
                        || (skip_husbandry && walker(n).is_some())
                });
                !other && !self.ridden(r.id) && !self.carried(r.id)
            })
            .filter_map(|r| {
                let mut next = r.pose;
                let draft = self.actors.names().name(r.kind).and_then(float_draft_mm);
                let (pos_mm, vy) = match draft {
                    Some(d) => float(cells, next.pos_mm, next.vel_mm_s[1], dt_ms, d),
                    None => fall(cells, next.pos_mm, next.vel_mm_s[1], dt_ms),
                };
                next.pos_mm = pos_mm;
                next.vel_mm_s[1] = vy;
                (next != r.pose).then_some((r.id, next))
            })
            .collect();
        if !fallen.is_empty() {
            let ops = fallen
                .into_iter()
                .map(|(id, pose)| ActorOp::SetPose { id, pose });
            self.run_actor_ops(ops);
        }
    }
}
