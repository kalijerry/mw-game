//! 只按格认路的生物怎么看每种方块，按编号备好。

use super::BlockTable;
use mw_behavior::Cell;
use mw_world::{BlockId, BlockRegistry, AIR};

/// 完整注册表里没有的名称按实心处理，与敌怪的地面读数一致。
pub(super) fn tread(reference: &dyn BlockRegistry, i: usize, name: &str) -> Cell {
    let found = reference.lookup(name);
    Cell::whole(
        i != AIR.0 as usize && found.is_none_or(|b| reference.is_solid(b)),
        found.is_some_and(|b| reference.is_liquid(b)),
    )
}

impl BlockTable {
    /// 整格看 `block` 是什么，以及它是不是整机的一部分。整机的要再用 [`Self::hull_top`] 看外形。
    pub(in crate::authority) fn tread(&self, block: BlockId) -> (Cell, bool) {
        let whole = self.treads.get(block.0 as usize).copied();
        let whole = whole.unwrap_or(Cell::whole(block != AIR, false));
        (whole, self.walk.has_body(block))
    }
}
