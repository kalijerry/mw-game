//! 合成手具：参与合成时留在格子里、扣一点耐久，而不是被消耗掉的物品。
//!
//! 物品数据写 `"grid_tool": true` 并给出 `durability`。合成格、自动合成器和配方填料都经这里判断，
//! 所以同一件手具在哪里合成结果都一样。链式合成的规划器本来就把带耐久的配料按磨损计算。

use crate::item::{ItemId, ItemRegistry, ItemStack};

impl ItemRegistry {
    /// 是否为合成手具。
    pub fn is_grid_tool(&self, item: ItemId) -> bool {
        self.get(item).grid_tool
    }

    /// 合成一次后，这一格里还剩什么：手具扣一点耐久（用尽则空），其他物品少一件。
    pub fn after_craft(&self, stack: ItemStack) -> Option<ItemStack> {
        if self.is_grid_tool(stack.item) {
            return self.damage_tool(stack, 1);
        }
        (stack.count > 1).then(|| stack.with_count(stack.count - 1))
    }
}
