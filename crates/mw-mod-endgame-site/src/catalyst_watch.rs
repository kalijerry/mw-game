//! 催化熔炉站点跟着方块变动更新：认出控制器，只在读数可能变的时候重读结构。
//!
//! 三轴天仪有五万多格，不能每次有方块变动都重读一遍。

use crate::catalyst::CatalystSite;
use mw_machine::Factory;
use mw_structure::Formed;
use mw_world::{BlockAccess, BlockPos, WorldEvent, CHUNK_SIZE};
use std::collections::BTreeSet;

impl CatalystSite {
    /// 在结构复检完成后更新熔炉。`changes` 是结构变化过多少次，没变说明成形情况都没变；
    /// `formed` 回答某个控制器位置当前成形的结构。
    pub fn apply(
        &mut self,
        factory: &mut Factory,
        world: &dyn BlockAccess,
        events: &[WorldEvent],
        changes: u64,
        formed: impl Fn(BlockPos) -> Option<Formed>,
    ) {
        if events.is_empty() || self.controllers.is_empty() {
            return;
        }
        let mut removed = BTreeSet::new();
        let mut stale = self.seen.replace(changes) != Some(changes);
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } => {
                    stale |= self.minds(old) || self.minds(new);
                    let [was, is] = [old, new].map(|b| self.controllers.contains(&b));
                    if was && old != new {
                        self.tracked.remove(&pos);
                        removed.insert(pos);
                    }
                    if is {
                        self.tracked.insert(pos);
                    }
                }
                WorldEvent::ChunkLoaded(c)
                    if mw_world::chunk_may_have(world, c, |b| self.minds(b)) =>
                {
                    stale = true;
                    for x in 0..CHUNK_SIZE {
                        for y in 0..CHUNK_SIZE {
                            for z in 0..CHUNK_SIZE {
                                let p = c.origin().offset([x, y, z]);
                                if world
                                    .block(p)
                                    .is_some_and(|b| self.controllers.contains(&b))
                                {
                                    self.tracked.insert(p);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if stale {
            self.refresh(factory, world, &removed, formed);
        }
    }
}
