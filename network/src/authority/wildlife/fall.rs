//! 联机：每个固定步长按地形挪一下生物。牲畜自己走动，脚下空了的生物往下掉；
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
use mw_mod_husbandry::host::float_draft_mm;
use mw_runtime::ActorPose;
use mw_sandbox::rail::{BOOSTER_BLOCK, RAIL_BLOCK};
use mw_transport::{BOAT_KIND, CART_KIND};
use mw_world::{ChunkPos, Coord};

pub(super) fn is_rail(name: &str) -> bool {
    name == RAIL_BLOCK || name == BOOSTER_BLOCK
}

impl AuthorityState {
    /// 每个固定步长让牲畜走一步，再让悬空的生物下落一段。
    pub(in crate::authority) fn step_falls(&mut self) -> Result<()> {
        let lures = self.fodder_holders();
        let people = self.people_feet();
        let sim = self.sim_range();
        let now_ms = self.world.now_ms();
        let (_, terrain) = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain unavailable")?;
        let ground = Ground::new(&terrain.chunks, &self.block_table);
        let cells = |p: [Coord; 3]| ground.block(p).map(|id| ground.cell(p, id));
        if let Some(husbandry) = self.husbandry.as_mut() {
            let fence = self.block_table.id(FENCE);
            let fenced = |p: [Coord; 3]| {
                let id = ground.block(p)?;
                if Some(id) == fence {
                    return Some(Cell::whole(true, true));
                }
                Some(ground.cell(p, id))
            };
            let round = Round {
                lures: &lures,
                people: &people,
                now_ms,
                dt_ms: u64::from(self.world.tick_ms()),
                sim: sim.as_ref(),
            };
            husbandry.graze(&mut self.wildlife, &fenced, round);
        }
        let tick_ms = u64::from(self.world.tick_ms());
        self.wildlife.tend_villagers(&cells, tick_ms, sim.as_ref());
        self.wildlife.fall(&cells, tick_ms, sim.as_ref());
        self.step_adrift()
    }

    /// 主维度在线玩家的脚位，毫米。
    fn people_feet(&self) -> Vec<[Coord; 3]> {
        if !self.cur_dim.is_main() {
            return Vec::new();
        }
        self.online_feet()
            .into_iter()
            .filter(|(id, _)| self.dims.current(*id).dim.is_main())
            .map(|(_, feet)| feet.map(|v| (v * 1_000.0) as Coord))
            .collect()
    }

    /// 手里拿着饲料的在线玩家脚位，毫米。牲畜只在主维度认饲料。
    fn fodder_holders(&self) -> Vec<[Coord; 3]> {
        if !self.cur_dim.is_main() {
            return Vec::new();
        }
        let items = self.players.registry();
        self.online_feet()
            .into_iter()
            .filter(|(id, _)| self.dims.current(*id).dim.is_main())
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
    ) {
        // 箭的位置由战斗宿主写，插住了不能掉下来；船和矿车在 `adrift` 里推进。
        let still = [
            DRONE_KIND,
            TRUCK_KIND,
            "base:shot_arrow",
            BOAT_KIND,
            CART_KIND,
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
                // 敌怪的下落与击退在战斗宿主里一起结算。
                let other = name.is_some_and(|n| still.contains(&n) || n.starts_with("base:mob_"));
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
        for (id, pose) in fallen {
            self.run_actor_op(ActorOp::SetPose { id, pose });
        }
    }
}
