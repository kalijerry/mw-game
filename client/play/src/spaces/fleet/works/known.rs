//! 载具和大环上的方块变化记录，以及拆掉的机器里掉出来、还没处放的东西。
use mw_items::ItemStack;
use mw_space_store::SpaceKey;
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

/// 哪些格子可能变过。
pub(super) enum Stale {
    All,
    Cells(BTreeSet<BlockPos>),
}

/// 载具和大环上的变化记录。
#[derive(Default)]
pub(in crate::spaces) struct Works {
    /// 方块可能变过、还没报给工厂的空间。读档后全部要报一遍。
    pub(super) dirty: BTreeMap<SpaceKey, Stale>,
    /// 拆掉的机器里掉出来、还没处放的东西，按口袋坐标记。
    pub(super) spilled: BTreeMap<BlockPos, Vec<ItemStack>>,
}

impl Works {
    /// 这个空间的方块可能变了，要整个比对。
    pub fn touch(&mut self, key: SpaceKey) {
        self.dirty.insert(key, Stale::All);
    }

    /// 只有这一格变了。大环有几万格，挖放一次不必整座比对。`cell` 要先归到一圈以内。
    pub fn touch_cell(&mut self, key: SpaceKey, cell: BlockPos) {
        let stale = self.dirty.entry(key);
        if let Stale::Cells(cells) = stale.or_insert_with(|| Stale::Cells(BTreeSet::new())) {
            cells.insert(cell);
        }
    }
}
