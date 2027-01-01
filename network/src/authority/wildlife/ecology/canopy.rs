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
