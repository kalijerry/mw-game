//! 战斗包的单机世界地面读数适配：方块通行、光照、洞穴判定与实心方块窒息查询。

use mw_mod_combat::host::{sky_penalty, Cell, Ground};
use mw_world::environment::EnvironmentView;
use mw_world::{coord, BlockAccess, BlockPos, BlockRegistry, Coord, Registry, World};

/// 找洞顶时最多往上看的格数，裂谷比这更高时按露天处理。
const CAVE_ROOF_REACH: i32 = 24;

/// 单机世界的地面读数：方块取世界，光照取天光扣天气后与方块光取大。
pub(crate) struct WorldGround<'a> {
    pub world: &'a World,
    pub registry: &'a Registry,
    pub env: &'a EnvironmentView,
}

impl Ground for WorldGround<'_> {
    fn cell(&self, p: [Coord; 3]) -> Option<Cell> {
        crate::actor_fall::creature_cell(self.world, self.registry, p)
    }

    fn light(&self, p: [Coord; 3]) -> u8 {
        let at = BlockPos::new(p[0], p[1], p[2]);
        let l = self.world.light_or_sky(at, self.registry);
        l.sky
            .saturating_sub(sky_penalty(self.env.sky_light_penalty, self.env.is_night))
            .max(l.block)
    }

    fn cavern(&self, feet: [Coord; 3]) -> bool {
        let at = |dy| BlockPos::new(feet[0], feet[1] + dy, feet[2]);
        if self.world.light(at(0)).sky != 0 {
            return false;
        }
        let natural = |b| self.registry.def(b).is_some_and(|d| natural_rock(&d.name));
        // 头顶第一块实心方块也要是原生岩石：玩家自己盖的屋子、矿道里的木顶不算洞穴。
        let roof = (2..2 + CAVE_ROOF_REACH)
            .filter_map(|dy| self.world.block(at(coord(dy))))
            .find(|&b| self.registry.is_solid(b));
        roof.is_some_and(natural) && self.world.block(at(-1)).is_some_and(natural)
    }

    fn suffocates(&self, p: [Coord; 3]) -> bool {
        let at = BlockPos::new(p[0], p[1], p[2]);
        self.world
            .block(at)
            .and_then(|b| self.registry.def(b))
            .is_some_and(|d| d.solid && d.opaque)
    }
}

/// 洞穴的原生岩石与嵌在其中的矿石。
fn natural_rock(name: &str) -> bool {
    matches!(
        name,
        "base:stone" | "base:deep_stone" | "base:limestone" | "base:sandstone" | "base:moss_stone"
    ) || name == "base:cave_moss"
        || name.starts_with("base:ore_")
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{BlockId, Chunk, ChunkPos};

    /// 刚装入、光照还没算的区块里，白天露天的地面不能当成暗处刷怪。
    #[test]
    fn open_ground_is_bright_by_day_before_chunk_light_is_ready() {
        let registry = Registry::new();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(BlockId(0)));
        let env = EnvironmentView {
            sim_ms: 0,
            day_index: 0,
            phase_ms: 0,
            day_length_ms: 1,
            is_night: false,
            weather: String::new(),
            sky_light_penalty: 0,
            allow_sleep: false,
            precipitation: 0,
            wetness: 0,
            thunder: false,
        };
        let ground = WorldGround {
            world: &world,
            registry: &registry,
            env: &env,
        };
        assert_eq!(ground.light([5, 3, 5]), 15);
    }
}
