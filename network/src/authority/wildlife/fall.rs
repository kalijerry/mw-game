//! 联机：每个固定步长按地形挪一下生物。牲畜自己走动，脚下空了的生物往下掉；
//! 在轨的矿车、工程单位和被骑着的载具不掉；空船交给 `boats`。

use super::Wildlife;
use crate::authority::block_table::reference;
use crate::authority::husbandry::{Round, FENCE, FODDER};
use crate::authority::presence::TerrainView;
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
use mw_world::{coord, BlockPos, BlockRegistry, ChunkPos, Coord, AIR, CHUNK_SIZE};

pub(super) fn is_rail(name: &str) -> bool {
    name == RAIL_BLOCK || name == BOOSTER_BLOCK
}

impl AuthorityState {
    /// 每个固定步长让牲畜走一步，再让悬空的生物下落一段。
    pub(in crate::authority) fn step_falls(&mut self) -> Result<()> {
        let lures = self.fodder_holders();
        let sim = self.sim_range();
        let now_ms = self.world.now_ms();
        let (_, terrain) = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain unavailable")?;
        let reference = reference()?;
        let names = &self.block_names;
        let (table, view) = (&self.block_table, TerrainView(&terrain.chunks));
        let cells = |p: [Coord; 3]| {
            let [x, y, z] = p.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
            let chunk = terrain.chunks.get(&ChunkPos::new(x, y, z))?;
            let id = chunk.get(BlockPos::new(p[0], p[1], p[2]).local());
            let found = names.get(id.0 as usize).and_then(|n| reference.lookup(n));
            // 参考表里没有的名称按实心处理，与敌怪的地面读数一致。
            let whole = || {
                Cell::whole(
                    id != AIR && found.is_none_or(|b| reference.is_solid(b)),
                    found.is_some_and(|b| reference.is_liquid(b)),
                )
            };
            let top = table.hull_top(&view, BlockPos::new(p[0], p[1], p[2]));
            Some(top.map_or_else(whole, Cell::up_to))
        };
        // 脚下这格或上一格（下坡段车底低于轨面）有铁轨，矿车就还受轨道约束。
        let railed = |p: [Coord; 3]| {
            let [x, y, z] = p.map(|v| v.div_euclid(1_000));
            [y, y + 1].into_iter().any(|y| {
                let [cx, cy, cz] = [x, y, z].map(|v| v.div_euclid(coord(CHUNK_SIZE)));
                let chunk = terrain.chunks.get(&ChunkPos::new(cx, cy, cz));
                // 区块没载入时当作还在轨上，原地不动。
                chunk.is_none_or(|c| {
                    let id = c.get(BlockPos::new(x, y, z).local());
                    names.get(id.0 as usize).is_some_and(|n| is_rail(n))
                })
            })
        };
        if let Some(husbandry) = self.husbandry.as_mut() {
            let fenced = |p: [Coord; 3]| {
                let [x, y, z] = p.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
                let chunk = terrain.chunks.get(&ChunkPos::new(x, y, z))?;
                let id = chunk.get(BlockPos::new(p[0], p[1], p[2]).local());
                if names.get(id.0 as usize).is_some_and(|n| n == FENCE) {
                    return Some(Cell::whole(true, true));
                }
                cells(p)
            };
            let round = Round {
                lures: &lures,
                now_ms,
                dt_ms: u64::from(self.world.tick_ms()),
                sim: sim.as_ref(),
            };
            husbandry.graze(&mut self.wildlife, &fenced, round);
        }
        let tick_ms = u64::from(self.world.tick_ms());
        self.wildlife.fall(&cells, &railed, tick_ms, sim.as_ref());
        self.step_boats()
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
        railed: &dyn Fn([Coord; 3]) -> bool,
        dt_ms: u64,
        sim: Option<&mw_world::sim_range::SimRange>,
    ) {
        // 箭的位置由战斗宿主写，插住了不能掉下来；船在 `boats` 里按浮力推进。
        let still = [DRONE_KIND, TRUCK_KIND, "base:shot_arrow", BOAT_KIND];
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
                let other = name.is_some_and(|n| {
                    still.contains(&n)
                        || n.starts_with("base:mob_")
                        || (n == CART_KIND && railed(r.pose.pos_mm))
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
        for (id, pose) in fallen {
            self.run_actor_op(ActorOp::SetPose { id, pose });
        }
    }
}
