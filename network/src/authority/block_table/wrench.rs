//! 扳手要看的方块定义：参考表没有整机外形和朝向，照完整登记认。

use super::{packs, BlockTable};
use mw_world::{BlockDef, BlockId, BlockRegistry};

impl BlockTable {
    fn full(&self, block: BlockId) -> Option<(&'static dyn BlockRegistry, BlockId)> {
        let full = packs().ok()?;
        Some((full, full.lookup(self.name(block)?)?))
    }

    /// `block` 在完整登记里的定义。
    pub(in crate::authority) fn full_def(&self, block: BlockId) -> Option<&'static BlockDef> {
        let (full, id) = self.full(block)?;
        full.def(id)
    }

    /// 扳手能换到的其余朝向，按存档方块表的编号。
    pub(in crate::authority) fn wrench_turns(&self, block: BlockId) -> Vec<BlockId> {
        let Some((full, id)) = self.full(block) else {
            return Vec::new();
        };
        let turns = mw_factory_host::wrench_turns(full, id).into_iter();
        turns.filter_map(|t| self.id(&full.def(t)?.name)).collect()
    }

    /// 存档方块表里名为 `name` 的方块有没有能挖下来的规格。
    pub(in crate::authority) fn breakable(&self, name: &str) -> bool {
        let spec = self
            .id(name)
            .and_then(|id| self.specs.get(id.0 as usize)?.as_ref());
        spec.is_some_and(|s| s.breakable())
    }
}
