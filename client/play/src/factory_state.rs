//! 工厂运行态的箱子接线：底座箱子到物流 `ItemStore` 的适配。
//! 工厂状态本身由 `mw-factory-host` 持有，单机与服务端共用。

use crate::chests::{ChestStack, SharedChest};
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;

pub(crate) use mw_factory_host::FactoryState;

/// 底座箱子句柄到物流 `ItemStore` 的零拷贝适配桥。
struct ChestBridge(SharedChest);

/// 箱子的现量与容量，和库存信号件读的是同一个数。
pub(crate) fn chest_fill(chest: SharedChest) -> Option<(u32, u32)> {
    ChestBridge(chest).fill_level()
}

impl ItemStore for ChestBridge {
    fn give(&mut self, stack: Stack) -> u32 {
        self.0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .give(ChestStack::new(mw_items::ItemId(stack.item), stack.count))
    }

    fn take(&mut self, max: u32, filter: &dyn Fn(u32) -> bool) -> Option<Stack> {
        self.0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .take(max, filter)
            .map(|s| Stack {
                item: s.item.0,
                count: s.count,
            })
    }

    fn fill_level(&self) -> Option<(u32, u32)> {
        Some(
            self.0
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .fill_level(),
        )
    }

    fn held(&self, item: u32) -> Option<u32> {
        Some(
            self.0
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .count_of(item),
        )
    }

    fn peek(&self, filter: &dyn Fn(u32) -> bool) -> Option<Stack> {
        self.0
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .peek(filter)
            .map(|s| Stack {
                item: s.item.0,
                count: s.count,
            })
    }
}
