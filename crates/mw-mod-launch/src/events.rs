//! 世界变化：发射台和配套的放下、拆掉与区块载入。

use mw_launch::Stock;
use mw_runtime::{coord, Coord};
use mw_world::{BlockAccess, BlockId, BlockPos, World, WorldEvent, CHUNK_SIZE};

use crate::site::{at, key, LaunchSite, Part};

impl LaunchSite {
    /// 喂世界变化，返回拆掉的发射台连同它名下还在地上的东西。区块流出时沿用最后的样子。
    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) -> Vec<(BlockPos, Stock)> {
        let mut dropped = Vec::new();
        let mut touched = false;
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => {
                    touched |= self.put(pos, new, &mut dropped);
                }
                WorldEvent::ChunkLoaded(c) => {
                    let Some(chunk) = world.chunk(c) else {
                        continue;
                    };
                    let known = self.parts.keys().map(|p| at(*p));
                    let known: Vec<BlockPos> = known.filter(|p| p.chunk() == c).collect();
                    for pos in known {
                        if let Some(id) = world.block(pos) {
                            touched |= self.put(pos, id, &mut dropped);
                        }
                    }
                    if !chunk.present().any(|id| self.blocks.contains_key(&id)) {
                        continue;
                    }
                    let cell = |c: Coord, l: u8| c * coord(CHUNK_SIZE) + Coord::from(l);
                    for (p, id) in chunk.iter() {
                        if self.blocks.contains_key(&id) {
                            let pos = BlockPos::new(cell(c.x, p.x), cell(c.y, p.y), cell(c.z, p.z));
                            touched |= self.put(pos, id, &mut dropped);
                        }
                    }
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
        if touched {
            self.relink();
        }
        dropped
    }

    /// `pos` 现在是 `block`；和发射场无关或没变时返回 `false`。
    fn put(&mut self, pos: BlockPos, block: BlockId, dropped: &mut Vec<(BlockPos, Stock)>) -> bool {
        let p = key(pos);
        let was = self.parts.get(&p).copied();
        let now = self.blocks.get(&block).copied();
        let same = |a: Part, b: Part| std::mem::discriminant(&a) == std::mem::discriminant(&b);
        match (was, now) {
            (None, None) => return false,
            (Some((a, t)), Some((b, u))) if same(a, b) && t == u => return false,
            _ => {}
        }
        let is_pad = now.is_some_and(|n| n.0 == Part::Pad);
        if was.is_some_and(|w| w.0 == Part::Pad) && !is_pad {
            let got = self.launches.remove_pad(p);
            let mut goods = got.goods;
            if let Some(can) = self.can.filter(|_| got.cans > 0) {
                *goods.entry(can).or_default() += got.cans;
            }
            dropped.push((pos, goods));
        }
        match now {
            Some(part) => self.parts.insert(p, part),
            None => self.parts.remove(&p),
        };
        if is_pad {
            self.launches.add_pad(p);
        }
        true
    }
}
