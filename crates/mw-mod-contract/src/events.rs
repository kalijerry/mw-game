//! 世界变化：三种方块的放下、拆掉与区块载入。

use mw_contract::Stock;
use mw_megaproject::{exit_clear, LENGTH};
use mw_world::{BlockAccess, BlockId, BlockPos, World, WorldEvent};

use crate::site::{at, key, ContractSite, WATER_REACH};

impl ContractSite {
    /// 喂世界变化，返回拆掉的台子上要掉在地上的货。区块流出时沿用最后的样子。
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
                    if !chunk.present().any(|id| self.knows(id)) {
                        continue;
                    }
                    let found: Vec<(BlockPos, BlockId)> = chunk
                        .iter()
                        .filter(|(_, id)| self.knows(*id))
                        .map(|(p, id)| (c.origin().offset([p.x, p.y, p.z].map(i32::from)), id))
                        .collect();
                    for (pos, id) in found {
                        touched |= self.put(world, pos, id, &mut dropped);
                    }
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
        if touched {
            self.assign_benches();
        }
        self.look_for_exits(world, events);
        dropped
    }

    /// 台子附近有变化时重看它的运出通道；通道没整条载入时沿用上次的结论。
    fn look_for_exits(&mut self, world: &World, events: &[WorldEvent]) {
        let reach = LENGTH + 16;
        let near = |desk: [i64; 3], p: BlockPos| {
            desk[0].abs_diff(p.x) <= reach.unsigned_abs()
                && desk[2].abs_diff(p.z) <= reach.unsigned_abs()
        };
        for &desk in &self.seen.desks {
            let stale = events.iter().any(|event| match *event {
                WorldEvent::BlockChanged { pos, .. } => near(desk, pos),
                WorldEvent::ChunkLoaded(c) => near(desk, c.origin()),
                WorldEvent::ChunkUnloaded(_) => false,
            });
            if !stale {
                continue;
            }
            let unseen = std::cell::Cell::new(false);
            let clear = exit_clear(desk, |p| match world.block(at(p)) {
                Some(id) => !self.passable.contains(&id),
                None => {
                    unseen.set(true);
                    true
                }
            });
            if clear || !unseen.get() {
                self.board.set_exit(desk, clear);
            }
        }
    }

    fn knows(&self, id: BlockId) -> bool {
        self.desk_blocks.contains(&id)
            || self.bench_blocks.contains(&id)
            || self.site_blocks.contains_key(&id)
    }

    fn wet(&self, world: &World, at: BlockPos) -> bool {
        let r = WATER_REACH;
        (-r..=r).any(|x| {
            (-r..=r).any(|z| {
                [-1, 0].into_iter().any(|y| {
                    let id = world.block(at.offset([x, y, z]));
                    id.is_some_and(|id| self.water.contains(&id))
                })
            })
        })
    }

    /// `pos` 现在是 `block`；和合同无关或没变时返回 `false`。
    fn put(
        &mut self,
        world: &World,
        pos: BlockPos,
        block: BlockId,
        dropped: &mut Vec<(BlockPos, Stock)>,
    ) -> bool {
        let p = key(pos);
        let mut changed = false;
        if self.desk_blocks.contains(&block) {
            if self.seen.desks.insert(p) {
                self.board.open_office(p);
                changed = true;
            }
        } else if self.seen.desks.remove(&p) {
            dropped.push((pos, self.board.close_office(p)));
            changed = true;
        }
        if self.bench_blocks.contains(&block) {
            changed |= self.seen.benches.insert(p);
        } else {
            changed |= self.seen.benches.remove(&p);
        }
        match self.site_blocks.get(&block) {
            Some(&turn) => {
                let wet = self.wet(world, pos);
                changed |= self.seen.sites.insert(p);
                self.board.open_site(p, turn, wet);
            }
            None if self.seen.sites.remove(&p) => {
                dropped.push((pos, self.board.close_site(&self.book, p)));
                changed = true;
            }
            None => {}
        }
        changed
    }
}
