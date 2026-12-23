//! 单机：脚下空了的生物按统一重力往下掉。船和在轨的矿车由载具自己管，正被骑着的也一样；
//! 脱了轨的矿车没有约束，一样下落。敌怪的下落与击退在战斗宿主里一起结算。

use crate::actor_glide::STEP_MS;
use crate::game::VoxelGame;
use crate::vehicles::motion::cart_at;
use mw_behavior::{fall, float, Cell};
use mw_runtime::local::Interval;
use mw_runtime::ActorPose;
use mw_scene::voxel::arrow_mesh::ARROW_KIND;
use mw_transport::{BOAT_KIND, CART_KIND};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Coord, Registry, World};

/// 一次推进最多补这么多步，停了很久之后不用从头掉起。
const MAX_STEPS: u64 = 20;

#[cfg(feature = "husbandry")]
use mw_mod_husbandry::host::{float_draft_mm, walker};

// 不带畜牧包的构建里没有牲畜，生物照旧落在水面上。
#[cfg(not(feature = "husbandry"))]
fn float_draft_mm(_: &str) -> Option<i32> {
    None
}
#[cfg(not(feature = "husbandry"))]
fn walker(_: &str) -> Option<(i32, i64)> {
    None
}

/// 生物认路和下落时看到的一格。整机按真实外形，其余方块按整格；没载入返回 `None`。
pub(crate) fn creature_cell(world: &World, registry: &Registry, p: [Coord; 3]) -> Option<Cell> {
    let at = BlockPos::new(p[0], p[1], p[2]);
    let b = world.block(at)?;
    Some(match mw_world::hull_top_mm(world, registry, at) {
        Some(top) => Cell::up_to(top),
        None => Cell::whole(registry.is_solid(b), registry.is_liquid(b)),
    })
}

impl VoxelGame {
    /// 清掉脚下已经变成水的牲畜。场景在铺好海面之前，超平坦草地上已经放过牲畜群。
    pub fn clear_animals_over_water(&mut self) {
        let (world, registry) = (self.dim.streamer.world(), &self.registry);
        let wet = |p: [Coord; 3]| {
            let at = [p[0], p[1] - 1, p[2]].map(|v| v.div_euclid(1_000));
            creature_cell(world, registry, at).is_some_and(|c| c.liquid)
        };
        let gone: Vec<u64> = self
            .dim
            .actors
            .active_iter()
            .filter(|r| {
                let kind = self.dim.actors.kind_name(r.kind);
                kind.and_then(walker).is_some() && wet(r.pose.pos_mm)
            })
            .map(|r| r.id)
            .collect();
        for id in gone {
            self.dim.actors.remove_actor(id);
        }
    }

    /// 按 `time` 里跨过的步数让悬空的生物下落，只由游戏时间决定。
    pub(crate) fn drop_actors(&mut self, time: Interval) {
        let steps = (time.to / STEP_MS - time.from / STEP_MS).min(MAX_STEPS);
        if steps == 0 {
            return;
        }
        let sim = self.sim_range();
        let riding = self.riding();
        let (world, registry) = (self.dim.streamer.world(), &self.registry);
        let cells = |p: [Coord; 3]| creature_cell(world, registry, p);
        let actors = &self.dim.actors;
        let fallen: Vec<(u64, ActorPose)> = actors
            .active_iter()
            .filter(|r| {
                let c = r.pose.chunk();
                if !sim.contains(mw_world::ChunkPos::new(c.x, c.y, c.z)) {
                    return false;
                }
                let kind = actors.kind_name(r.kind);
                let railed = || {
                    let at = r.pose.pos_mm.map(|v| v as f32 / 1_000.0);
                    cart_at(self, glam::Vec3::from(at).as_dvec3(), 0.0).is_some()
                };
                let other = kind.is_some_and(|k| {
                    k == BOAT_KIND
                        || k == ARROW_KIND
                        || k.starts_with("base:mob_")
                        || (k == CART_KIND && railed())
                });
                Some(r.id) != riding && !other && !actors.crew.holds(r.id)
            })
            .filter_map(|r| {
                let mut next = r.pose;
                let draft = actors.kind_name(r.kind).and_then(float_draft_mm);
                for _ in 0..steps {
                    let (pos_mm, vy) = match draft {
                        Some(d) => float(&cells, next.pos_mm, next.vel_mm_s[1], STEP_MS, d),
                        None => fall(&cells, next.pos_mm, next.vel_mm_s[1], STEP_MS),
                    };
                    next.pos_mm = pos_mm;
                    next.vel_mm_s[1] = vy;
                }
                (next != r.pose).then_some((r.id, next))
            })
            .collect();
        for (id, pose) in fallen {
            self.dim.actors.glide_actor(id, pose);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_behavior::{standable_mm, steer, Heading, Stride};
    use mw_world::coord;
    use mw_world::{Chunk, ChunkPos, AIR};

    const STRIDE: Stride = Stride {
        half_width_mm: 350,
        length_mm: 100,
        drop: 1,
    };

    /// 釜的底板顶面，毫米。
    const BASE: i32 = 1_281;

    /// 平地上放一台聚合釜，主格在 (16, 1, 16)。
    fn still_on_ground() -> (World, Registry) {
        let mut reg = Registry::new();
        mw_packs::register_machine_bodies(&mut reg).unwrap();
        let block = reg.lookup("base:refinery_polymerizer_t4").unwrap();
        let ground = reg.lookup("base:stone").unwrap_or(block);
        let mut world = World::new();
        for x in 0..2 {
            for z in 0..2 {
                world.insert_chunk(ChunkPos::new(x, 0, z), Chunk::filled(AIR));
            }
        }
        for x in 0..32 {
            for z in 0..32 {
                world.set_block_with(BlockPos::new(x, 0, z), ground, &reg);
            }
        }
        world.drain_events();
        world.set_block_with(BlockPos::new(16, 1, 16), block, &reg);
        let events = world.drain_events();
        assert!(mw_world::body::mend(&mut world, &reg, &events).is_empty());
        (world, reg)
    }

    /// 生物从釜底下走得过去，落在平台上停在台面，不停在格子顶。
    #[test]
    fn creatures_follow_the_real_shape_of_a_machine() {
        let (world, reg) = still_on_ground();
        let cells = |p: [Coord; 3]| creature_cell(&world, &reg, p);
        let home = BlockPos::new(16, 1, 16);
        let block = world.block(home).unwrap();
        let taken: Vec<BlockPos> = mw_world::body::cells_of(&reg, home, block).collect();
        let east = Heading::new(4);
        let on = |x: Coord, z: Coord| taken.iter().any(|c| (c.x, c.z) == (x, z));

        // 釜底下是薄薄一层底板，好些列能踩着它站。
        let under = (0..32)
            .flat_map(|x| (0..32).map(move |z| (x, z)))
            .filter(|&(x, z)| on(x, z) && standable_mm(&cells, x, z, 2, 1) == Some(coord(BASE)))
            .count();
        assert!(under > 0, "釜底下没有能走的地方");

        // 从半空落下，至少有一处停在不满一格的台面上，而且再往下掉也不动。
        let mut partial = 0;
        for (x, z) in (0..32).flat_map(|x| (0..32).map(move |z| (x, z))) {
            if !on(x, z) {
                continue;
            }
            let (mut at, mut vy) = ([x * 1_000 + 500, 15_000, z * 1_000 + 500], 0);
            for _ in 0..200 {
                (at, vy) = fall(&cells, at, vy, STEP_MS);
            }
            assert_eq!(vy, 0, "({x}, {z}) 还在掉");
            partial += usize::from(at[1] % 1_000 != 0);
        }
        assert!(partial > 0, "没有一处停在台面上");

        // 往东走，绕开支腿和泵，踩着底板从机器占地里穿过去。
        let through = (14..24).any(|z| {
            let (mut at, mut facing) = ([12_500, 1_000, z * 1_000 + 500], east);
            let mut inside = std::collections::BTreeSet::new();
            for _ in 0..400 {
                let Some((next, heading)) = steer(&cells, at, facing, east, STRIDE) else {
                    return false;
                };
                (at, facing) = (next, heading);
                if at[1] > coord(BASE) {
                    return false;
                }
                let column = (at[0].div_euclid(1_000), at[2].div_euclid(1_000));
                if on(column.0, column.1) {
                    inside.insert(column);
                }
                if at[0] > 21_000 {
                    return inside.len() >= 4;
                }
            }
            false
        });
        assert!(through, "没有一条能从机器底下穿过去的路");
    }
}
