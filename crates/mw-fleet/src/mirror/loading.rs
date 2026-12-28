//! 收下服务端给的方块：整船分段的攒齐了再换上，变化的直接改那几格。
use super::blocks::{fill, moor, patch};
use super::Playback;
use crate::catalog::Catalog;
use crate::fleet::Fleet;
use crate::ground::seen_pos;
use crate::seen::{BlockUpdate, VehicleBlocks, VehicleView};
use mw_space_store::{SpaceKey, Spaces};
use mw_world::{BlockId, BlockPos, Coord, AIR};
use std::collections::BTreeMap;

/// 收到一半的整船。
pub(super) struct Loading {
    base: u64,
    after: [Coord; 3],
    cells: BTreeMap<BlockPos, BlockId>,
}

impl Loading {
    pub fn ask(&self, key: SpaceKey) -> crate::seen::Loading {
        crate::seen::Loading {
            key: key.0,
            base: self.base,
            after: self.after,
        }
    }
}

/// 名单和序号换成方块；不认识的当空气。
fn placed(
    blocks: &VehicleBlocks,
    lookup: &dyn Fn(&str) -> Option<BlockId>,
) -> impl Iterator<Item = (BlockPos, BlockId)> {
    let ids: Vec<BlockId> = blocks
        .names
        .iter()
        .map(|n| lookup(n).unwrap_or(AIR))
        .collect();
    let cells = blocks.cells.clone().into_iter();
    cells.filter_map(move |(p, i)| Some((seen_pos(p), *ids.get(usize::from(i))?)))
}

impl Playback {
    /// 写进这一份带的方块并重新登记。手里的方块换了版本时返回新版本。
    ///
    /// 对不上号的（迟到、重复、手里不是那一版）丢掉，下次照手里的情况重问。
    pub(super) fn receive(
        &mut self,
        fleet: &mut Fleet,
        spaces: &mut Spaces,
        catalog: &Catalog,
        v: &VehicleView,
        lookup: &dyn Fn(&str) -> Option<BlockId>,
    ) -> Option<u64> {
        let key = SpaceKey(v.key);
        match v.blocks.as_ref()? {
            BlockUpdate::Page {
                base,
                after,
                last,
                blocks,
            } => {
                let mut got = match (self.loading.remove(&key), after) {
                    (_, None) => Loading {
                        base: *base,
                        after: [0; 3],
                        cells: BTreeMap::new(),
                    },
                    (Some(l), Some(a)) if l.base == *base && l.after == *a => l,
                    (old, Some(_)) => {
                        self.loading.extend(old.map(|l| (key, l)));
                        return None;
                    }
                };
                got.cells.extend(placed(blocks, lookup));
                if !last {
                    got.after = blocks.cells.last()?.0;
                    self.loading.insert(key, got);
                    return None;
                }
                fill(spaces, key, got.cells);
                self.recheck(spaces, key);
                moor(fleet, spaces, catalog, v);
                Some(got.base)
            }
            BlockUpdate::Changes { since, blocks } => {
                let held = self.tracks.get(&key).map(|t| t.revision);
                if held != Some(*since) || self.loading.contains_key(&key) {
                    return None;
                }
                let cells: Vec<_> = placed(blocks, lookup).collect();
                self.withdraw(spaces, key);
                patch(fleet, spaces, catalog, v, &cells);
                self.recheck(spaces, key);
                Some(v.revision)
            }
        }
    }
}
