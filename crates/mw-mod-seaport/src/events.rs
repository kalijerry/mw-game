//! 世界变化：调度台和岸桥的放下、拆掉与区块载入。

use std::collections::btree_map::Entry;

use mw_sea_lane::Stock;
use mw_world::{BlockAccess, BlockId, BlockPos, World, WorldEvent, CHUNK_SIZE};

use crate::site::{at, key, Desk, SeaportSite, WATER_REACH};

/// 从岸桥脚下往下找水找多深。
const WATER_DEPTH: i32 = 8;

impl SeaportSite {
    /// 喂世界变化，返回拆掉的调度台连同它名下的全部货。区块流出时沿用最后的样子。
    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) -> Vec<(BlockPos, Stock)> {
        let mut dropped = Vec::new();
        let mut touched = false;
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => {
                    touched |= self.put(world, pos, new, &mut dropped);
                }
                WorldEvent::ChunkLoaded(c) => {
                    let Some(chunk) = world.chunk(c) else {
                        continue;
                    };
                    let known = self.desks.keys().chain(self.cranes.keys());
                    let here: Vec<BlockPos> =
                        known.map(|p| at(*p)).filter(|p| p.chunk() == c).collect();
                    for pos in here {
                        if let Some(id) = world.block(pos) {
                            touched |= self.put(world, pos, id, &mut dropped);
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
                        touched |= self.put(world, pos, id, &mut dropped);
                    }
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
        if touched {
            self.staff();
            self.relink();
        }
        dropped
    }

    fn knows(&self, id: BlockId) -> bool {
        self.desk_block == Some(id) || self.crane_blocks.contains(&id)
    }

    /// `pos` 现在是 `block`；和港口无关或没变时返回 `false`。
    fn put(
        &mut self,
        world: &World,
        pos: BlockPos,
        block: BlockId,
        dropped: &mut Vec<(BlockPos, Stock)>,
    ) -> bool {
        let p = key(pos);
        let mut changed = false;
        if self.desk_block == Some(block) {
            if let Entry::Vacant(slot) = self.desks.entry(p) {
                slot.insert(Desk::default());
                self.lanes.set_port(p, 0);
                changed = true;
            }
        } else if self.desks.remove(&p).is_some() {
            dropped.push((pos, self.lanes.remove_port(p)));
            changed = true;
        }
        if self.crane_blocks.contains(&block) {
            // 旁边的区块还没载入时看不全，沿用上次的结论。
            let before = self.cranes.get(&p).copied();
            let wet = self.wet(world, pos).or(before).unwrap_or(false);
            changed |= self.cranes.insert(p, wet) != Some(wet);
        } else {
            changed |= self.cranes.remove(&p).is_some();
        }
        changed
    }

    /// 岸桥附近有没有水；没找到又有区块没载入时为 `None`。
    fn wet(&self, world: &World, crane: BlockPos) -> Option<bool> {
        let water = self.water?;
        let mut whole = true;
        for y in (-WATER_DEPTH..=0).rev() {
            for x in -WATER_REACH..=WATER_REACH {
                for z in -WATER_REACH..=WATER_REACH {
                    match world.block(crane.offset([x, y, z])) {
                        Some(id) if id == water => return Some(true),
                        Some(_) => {}
                        None => whole = false,
                    }
                }
            }
        }
        whole.then_some(false)
    }
}
