//! 山海林荫对自然敌怪的抑制。读取实际树叶，砍伐、种植和屋顶都会改变结果。

use super::EcologyHost;
use crate::authority::terrain::TerrainSnapshot;
use crate::authority::wildlife::Wildlife;
use mw_world::{BlockPos, Coord, AIR};
use mw_worldgen::hash::{below, hash3};
use mw_worldgen::woodland::{hostile_allowed, MAX_HEIGHT};

#[derive(Clone, Copy)]
enum Cover {
    Clear,
    Foliage,
    Roof,
}

#[derive(Clone)]
pub(super) struct Canopy {
    seed: i64,
    cover: Box<[Cover]>,
}

impl EcologyHost {
    pub(in crate::authority) fn bind_canopy(&mut self, seed: i64, names: &[String]) {
        let cover = names
            .iter()
            .enumerate()
            .map(|(i, name)| {
                if i == AIR.0 as usize || name == "base:log" || name.starts_with("base:log_") {
                    Cover::Clear
                } else if name == "base:leaves" || name.starts_with("base:leaves_") {
                    Cover::Foliage
                } else {
                    Cover::Roof
                }
            })
            .collect();
        self.canopy = Some(Canopy { seed, cover });
    }
}

impl Wildlife {
    /// 先过原有光照等筛选，遮阴失败也消耗本次自然刷新机会。
    pub(in crate::authority) fn canopy_allows(
        &self,
        terrain: &TerrainSnapshot,
        [x, y, z]: [Coord; 3],
        counter: u64,
    ) -> bool {
        let Some(c) = self.ecology().canopy.as_ref() else {
            return true;
        };
        let mut layers = 0;
        for dy in 1..=MAX_HEIGHT {
            let pos = BlockPos::new(x, y.saturating_add(dy), z);
            let Some(chunk) = terrain.chunks.get(&pos.chunk()) else {
                break;
            };
            match c.cover.get(chunk.get(pos.local()).0 as usize) {
                Some(Cover::Clear) => {}
                Some(Cover::Foliage) => layers += 1,
                _ => break,
            }
        }
        let roll = below(hash3(c.seed ^ counter as i64, 0x350c, x, y, z), 1000);
        hostile_allowed(layers, self.is_night(), roll)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_runtime::MemoryStore;
    use mw_world::{BlockId, Chunk, ChunkPos};
    use std::collections::BTreeSet;

    #[test]
    fn foliage_above_a_chunk_seam_counts_but_a_cave_roof_blocks_it() {
        let lower = ChunkPos::new(0, 0, 0);
        let upper = ChunkPos::new(0, 1, 0);
        let loaded = BTreeSet::from([lower, upper]);
        let mut store = MemoryStore::default();
        let mut wildlife = Wildlife::open(&mut store, 42, 0, &loaded, Default::default()).unwrap();
        let mut terrain = TerrainSnapshot {
            placements: 0,
            chunks: Default::default(),
            log: Default::default(),
        };
        let mut crown = Chunk::filled(AIR);
        for y in 17..22 {
            crown.set(BlockPos::new(0, y, 0).local(), BlockId(1));
        }
        terrain.chunks.insert(lower, Chunk::filled(AIR));
        terrain.chunks.insert(upper, crown);
        let unrestricted =
            |w: &Wildlife, t: &TerrainSnapshot| (0..100).all(|i| w.canopy_allows(t, [0, 14, 0], i));
        assert!(unrestricted(&wildlife, &terrain));
        let saved = wildlife.ecology().encode();
        wildlife.ecology_mut().bind_canopy(
            42,
            &[
                "base:air".into(),
                "base:leaves_pine".into(),
                "base:stone".into(),
            ],
        );
        assert_eq!(saved, wildlife.ecology().encode());
        assert!(!unrestricted(&wildlife, &terrain));
        terrain
            .chunks
            .get_mut(&lower)
            .unwrap()
            .set(BlockPos::new(0, 15, 0).local(), BlockId(2));
        assert!(unrestricted(&wildlife, &terrain));
        terrain.chunks.insert(lower, Chunk::filled(AIR));
        terrain.chunks.insert(upper, Chunk::filled(AIR));
        assert!(unrestricted(&wildlife, &terrain));
    }
}
