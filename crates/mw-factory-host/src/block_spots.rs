//! 记住世界里某几种方块在哪：报警器、压差指示灯这类外观跟着状态换的小件共用。
//!
//! 只记位置，读档后随区块流入重新认出，所以没有存档。

use mw_world::{BlockAccess, BlockId, BlockPos, World, WorldEvent};
use std::collections::BTreeSet;

/// 一组方块的位置，和其中外观可能过时、下次要查的那些。
#[derive(Default)]
pub(crate) struct BlockSpots {
    kinds: Vec<BlockId>,
    at: BTreeSet<BlockPos>,
    /// 可重复，查之前排序去重；容量留着反复用。
    stale: Vec<BlockPos>,
}

impl BlockSpots {
    /// 只认这几种方块。
    pub(crate) fn new(kinds: Vec<BlockId>) -> Self {
        Self {
            kinds,
            ..Self::default()
        }
    }

    /// 跟着世界事件记下位置；`true` 表示有记着的被拆掉。
    pub(crate) fn apply(&mut self, world: &World, events: &[WorldEvent]) -> bool {
        let mut gone = false;
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => {
                    if self.kinds.contains(&new) {
                        self.add(pos);
                    } else {
                        gone |= self.at.remove(&pos);
                    }
                }
                WorldEvent::ChunkLoaded(c) => {
                    let Some(chunk) = world.chunk(c) else {
                        continue;
                    };
                    if !chunk.palette().iter().any(|b| self.kinds.contains(b)) {
                        continue;
                    }
                    let origin = c.origin();
                    for (local, block) in chunk.iter() {
                        if self.kinds.contains(&block) {
                            let [x, y, z] = [local.x, local.y, local.z].map(i32::from);
                            self.add(origin.offset([x, y, z]));
                        }
                    }
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
        gone
    }

    /// 这种方块归不归这里记。
    pub(crate) fn is_kind(&self, id: BlockId) -> bool {
        self.kinds.contains(&id)
    }

    /// 记着的位置。
    pub(crate) fn positions(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.at.iter().copied()
    }

    fn add(&mut self, pos: BlockPos) {
        self.at.insert(pos);
        self.stale.push(pos);
    }

    /// 一个都没有。
    pub(crate) fn is_empty(&self) -> bool {
        self.at.is_empty()
    }

    /// 这里记着一个。
    pub(crate) fn contains(&self, pos: BlockPos) -> bool {
        self.at.contains(&pos)
    }

    /// 记着的这一个下次要查。
    pub(crate) fn recheck(&mut self, pos: BlockPos) {
        if self.at.contains(&pos) {
            self.stale.push(pos);
        }
    }

    /// 全部重查一遍。
    pub(crate) fn recheck_all(&mut self) {
        self.stale.clear();
        self.stale.extend(&self.at);
    }

    /// 查一遍过时的。`want` 说那一格该是哪个方块，不用管的返回 `None`；和现在不同的列出来，
    /// 并且下次还查，直到外观对上。
    pub(crate) fn edits(
        &mut self,
        world: &World,
        mut want: impl FnMut(BlockPos, BlockId) -> Option<BlockId>,
    ) -> Vec<(BlockPos, BlockId)> {
        let mut out = Vec::new();
        self.stale.sort_unstable();
        self.stale.dedup();
        self.stale.retain(|&pos| {
            let Some(now) = world.block(pos) else {
                return false;
            };
            let Some(want) = want(pos, now).filter(|w| *w != now) else {
                return false;
            };
            out.push((pos, want));
            true
        });
        out
    }
}
