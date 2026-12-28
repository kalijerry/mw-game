//! 野蜂巢边上要画飞着的蜜蜂，这里只回答巢在哪：在本机已收到的区块里找。
//! 半秒扫一次，走进新区块时马上重扫。只给画面用，不影响收蜂。

use crate::game::VoxelGame;
use mw_player::cell_at;
#[cfg(feature = "husbandry")]
use mw_world::BlockRegistry;
use mw_world::{BlockPos, ChunkPos, Coord, CHUNK_SIZE};

/// 水平与竖直各看几圈区块。
const SPAN: Coord = 2;
const RISE: Coord = 1;
/// 最多给几处，近的优先。
const MOST: usize = 8;
/// 两次扫描最少隔多久（毫秒）。
const EVERY_MS: u64 = 500;

#[derive(Default)]
pub(crate) struct HiveBees {
    /// 上次扫描的画面时刻和脚下区块。
    seen: Option<(u64, ChunkPos)>,
    hives: Vec<[Coord; 3]>,
}

impl VoxelGame {
    /// 附近的野生蜂巢，从近到远。
    pub fn wild_hives(&mut self) -> &[[Coord; 3]] {
        let ms = self.picture_ms();
        let feet = cell_at(self.player().body.pos);
        let here = BlockPos::new(feet.x, feet.y, feet.z).chunk();
        let fresh = self
            .hive_bees
            .seen
            .is_some_and(|(at, chunk)| chunk == here && ms.saturating_sub(at) < EVERY_MS);
        if !fresh {
            self.hive_bees.hives = self.scan_hives(here, [feet.x, feet.y, feet.z]);
            self.hive_bees.seen = Some((ms, here));
        }
        &self.hive_bees.hives
    }

    #[cfg(feature = "husbandry")]
    fn scan_hives(&self, here: ChunkPos, feet: [Coord; 3]) -> Vec<[Coord; 3]> {
        let world = self.dim.streamer.world();
        let side = Coord::from(CHUNK_SIZE);
        let mut found: Vec<(Coord, [Coord; 3])> = Vec::new();
        for dx in -SPAN..=SPAN {
            for dy in -RISE..=RISE {
                for dz in -SPAN..=SPAN {
                    let pos = ChunkPos::new(here.x + dx, here.y + dy, here.z + dz);
                    let Some(chunk) = world.chunk(pos) else {
                        continue;
                    };
                    // 调色板里没有蜂巢的区块不逐格看。
                    for &id in chunk.palette() {
                        let def = self.registry.def(id);
                        if !def.is_some_and(|d| mw_pack_view::is_wild_hive(&d.name)) {
                            continue;
                        }
                        for p in chunk.locations_of(id) {
                            let at = [
                                pos.x * side + Coord::from(p.x),
                                pos.y * side + Coord::from(p.y),
                                pos.z * side + Coord::from(p.z),
                            ];
                            let away = (0..3).map(|i| (at[i] - feet[i]).pow(2)).sum();
                            found.push((away, at));
                        }
                    }
                }
            }
        }
        found.sort_unstable();
        found.into_iter().take(MOST).map(|f| f.1).collect()
    }

    #[cfg(not(feature = "husbandry"))]
    fn scan_hives(&self, _: ChunkPos, _: [Coord; 3]) -> Vec<[Coord; 3]> {
        let _ = (SPAN, RISE, MOST, CHUNK_SIZE);
        Vec::new()
    }
}
