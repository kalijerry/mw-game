//! 世界里掉落物的表：把 `mw-drops` 接到物品表上，给渲染和测试看。

use mw_items::ItemRegistry;
use mw_mod_drops::DropsSystem;
use std::sync::Arc;

/// 世界里全部的掉落物，及其存档。
pub(crate) struct Loose {
    drops: DropsSystem,
}

impl Loose {
    /// 新建一份空的掉落物表。接入物品表只为让域视图能给出稳定键。
    pub(crate) fn open(items: Arc<ItemRegistry>) -> Self {
        Self {
            drops: DropsSystem::default().with_items(items),
        }
    }

    /// 给渲染和测试看的全部掉落物。
    pub(crate) fn all(&self) -> &DropsSystem {
        &self.drops
    }
}
