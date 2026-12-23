//! 世界变化：三种方块的放下、拆掉与区块载入。

use mw_high_bay::Stock;
use mw_world::{BlockAccess, BlockId, BlockPos, World, WorldEvent, CHUNK_SIZE};

use crate::site::{at, key, HighBaySite};

impl HighBaySite {
    /// 喂世界变化，返回要掉在地上的货：拆掉的操作台名下全部，和拆掉的货架里的。
    /// 区块流出时沿用最后的样子。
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
                    let known = self.desks.iter().chain(self.cranes.keys());
                    let here: Vec<BlockPos> = known
                        .chain(&self.racks)
                        .map(|p| at(*p))
                        .filter(|p| p.chunk() == c)
                        .collect();
                    for pos in here {
                        if let Some(id) = world.block(pos) {
                            touched |= self.put(pos, id, &mut dropped);
                        }
                    }
                    if !chunk.present().any(|id| self.knows(id)) {
                        continue;
                    }
                    let cell = |c: i32, l: u8| c * CHUNK_SIZE + i32::from(l);
                    let found: Vec<(BlockPos, BlockId)> = chunk
                        .iter()
                        .filter(|(_, id)| self.knows(*id))
                        .map(|(p, id)| {
                            let (x, y, z) = (cell(c.x, p.x), cell(c.y, p.y), cell(c.z, p.z));
                            (BlockPos::new(x, y, z), id)
                        })
                        .collect();
                    for (pos, id) in found {
                        touched |= self.put(pos, id, &mut dropped);
                    }
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
        if touched {
            for (pos, item, n) in self.rebuild() {
                dropped.push((pos, Stock::from([(item, n)])));
            }
        }
        dropped
    }

    fn knows(&self, id: BlockId) -> bool {
        self.desk_blocks.contains(&id)
            || self.crane_blocks.contains_key(&id)
            || self.rack_blocks.contains(&id)
    }

    /// `pos` 现在是 `block`；和仓库无关或没变时返回 `false`。
    fn put(&mut self, pos: BlockPos, block: BlockId, dropped: &mut Vec<(BlockPos, Stock)>) -> bool {
        let p = key(pos);
        let mut changed = false;
        if self.desk_blocks.contains(&block) {
            if self.desks.insert(p) {
                self.bays.open(p);
                changed = true;
            }
        } else if self.desks.remove(&p) {
            dropped.push((pos, self.bays.close(p)));
            changed = true;
        }
        match self.crane_blocks.get(&block) {
            Some(&turn) => changed |= self.cranes.insert(p, turn) != Some(turn),
            None => changed |= self.cranes.remove(&p).is_some(),
        }
        if self.rack_blocks.contains(&block) {
            changed |= self.racks.insert(p);
        } else {
            changed |= self.racks.remove(&p);
        }
        changed
    }
}
