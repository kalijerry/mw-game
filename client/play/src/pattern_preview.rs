//! 合成摆放与编码预览：只看配方表，不碰库网状态。联机终端的编码页和合成区都用它。

use crate::game::VoxelGame;
use mw_items::{Grid, ItemId, ItemStack};
pub use mw_vault_host::PatternDraft;

/// 合成区的摆放，每格一个物品编号。
type Pattern = [Option<u32>; 9];

fn grid_of(pattern: &Pattern) -> Grid {
    let mut g = Grid::new(3, 3);
    for (i, k) in pattern.iter().enumerate() {
        if let Some(k) = k {
            g.cells.set(i, Some(ItemStack::new(ItemId(*k), 1)));
        }
    }
    g
}

impl VoxelGame {
    /// 编码终端的预览：合成模式下当前摆放能做出什么。
    pub fn pattern_preview(&self, draft: &PatternDraft) -> Option<(u32, u32)> {
        if draft.processing {
            return None;
        }
        let out = mw_vault_host::assembled(self.recipes(), draft)?;
        Some((out.item.0, out.count))
    }

    /// 摆放对应的稳定配方标识；无匹配配方时为 `None`。
    pub fn vault_recipe_for_pattern(&self, pattern: &Pattern) -> Option<String> {
        Some(grid_of(pattern).find(self.recipes())?.id.clone())
    }
}
