//! 跨维个人绑定储物箱的 27 格库存包装与校验。
//!
//! 独立于背包扩容与世界坐标容器：单机并入 `player.json`，联机并入玩家分片，
//! 在主世界、炽隙、终境等任意维度打开均指向同一份玩家私人库存。

use crate::inventory::Inventory;
use crate::item::{DataError, ItemRegistry, ItemStack};
use crate::storage::BOUND_CHEST_SLOTS;

/// 每名玩家全局共享的 27 格个人绑定储物箱库存。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundChest(pub Inventory);

impl Default for BoundChest {
    fn default() -> Self {
        Self::new()
    }
}

impl BoundChest {
    /// 创建空的 27 格个人绑定储物箱。
    pub fn new() -> Self {
        Self(Inventory::new(BOUND_CHEST_SLOTS))
    }

    /// 只读查看全部槽位。
    pub fn slots(&self) -> &[Option<ItemStack>] {
        self.0.slots()
    }

    /// 是否全部为空。
    pub fn is_empty(&self) -> bool {
        self.0.slots().iter().all(Option::is_none)
    }

    /// 获取只读内部容器。
    pub fn inventory(&self) -> &Inventory {
        &self.0
    }

    /// 获取可变内部容器。
    pub fn inventory_mut(&mut self) -> &mut Inventory {
        &mut self.0
    }

    /// 按基础堆叠上限校验格数、物品登记与数量（不受背包增容核影响）。
    pub fn validate(&self, reg: &ItemRegistry) -> Result<(), DataError> {
        if self.0.len() != BOUND_CHEST_SLOTS {
            return Err(DataError(format!(
                "个人绑定箱格数须为 {BOUND_CHEST_SLOTS}，实际为 {}",
                self.0.len()
            )));
        }
        for (i, slot) in self.0.slots().iter().enumerate() {
            let Some(stack) = slot else { continue };
            if stack.item.0 as usize >= reg.len() {
                return Err(DataError(format!("个人绑定箱格 {i} 含未登记物品")));
            }
            if let Some(handle) = stack.data {
                if reg.try_item_data(handle).is_none() {
                    return Err(DataError(format!("个人绑定箱格 {i} 附加数据句柄无效")));
                }
            }
            let cap = reg.get(stack.item).max_stack;
            if stack.count == 0 || stack.count > cap {
                return Err(DataError(format!(
                    "个人绑定箱格 {i} 数量 {} 超出上限 {cap}",
                    stack.count
                )));
            }
        }
        Ok(())
    }
}
