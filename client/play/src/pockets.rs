//! 载具上的箱子和熔炉存在哪。
//!
//! 坐标怎么换见 `mw_fleet::pocket`。
use crate::chests::Chests;
use crate::furnaces::{Furnaces, FURNACE_SLOTS};
pub(crate) use mw_fleet::{pocket, pocketed};
use mw_items::ItemStack;
use mw_world::BlockPos;

/// 一处箱子或熔炉里的东西，不取走。
pub(crate) fn peek(chests: &Chests, furnaces: &Furnaces, at: BlockPos) -> Vec<ItemStack> {
    let mut out = Vec::new();
    if let Some(c) = chests.chests.get(&at) {
        let c = c.read().unwrap_or_else(|e| e.into_inner());
        out.extend(c.slots().iter().flatten().copied());
    }
    if let Some(f) = furnaces.peek(at) {
        let f = f.read().unwrap_or_else(|e| e.into_inner());
        out.extend((0..FURNACE_SLOTS).filter_map(|i| f.slot(i)));
    }
    out.retain(|s| s.count > 0);
    out
}

/// 全部有内容的口袋。
pub(crate) fn all(chests: &Chests, furnaces: &Furnaces) -> Vec<BlockPos> {
    let keys = chests.chests.keys().chain(furnaces.entries.keys());
    keys.copied().filter(|p| pocketed(*p).is_some()).collect()
}
