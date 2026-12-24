//! 随档保存的物品键表。读档时按它分配编号，见 [`mw_items::Catalog::build_ordered`]。

use mw_items::{ItemRegistry, ORDER_DOMAIN};
use mw_save::StateStore;

/// 写下 `items` 当前的顺序。`store` 须是主维度的。
pub(crate) fn write(store: &mut dyn StateStore, items: &ItemRegistry) -> Result<(), String> {
    store
        .write_state(ORDER_DOMAIN, &mw_items::encode_order(items))
        .map_err(|e| format!("{ORDER_DOMAIN}：{e}"))
}
