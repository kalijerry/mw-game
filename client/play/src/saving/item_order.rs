//! 随档保存的物品键表。读档时按它分配编号，见 [`mw_items::Catalog::build_ordered`]。

use super::Saving;
use mw_items::{ItemRegistry, ORDER_DOMAIN};
use mw_save::StateStore;

impl Saving {
    /// 存档里记的物品顺序；没记过时为空。读不出时报错，不拿默认顺序顶上。
    pub(crate) fn item_order(&self) -> Result<Vec<String>, String> {
        let bytes = self
            .source
            .with_store(|s| s.read_state(ORDER_DOMAIN))
            .map_err(|e| format!("物品顺序：{e}"))?;
        bytes.map_or(Ok(Vec::new()), |b| {
            mw_items::decode_order(&b).map_err(|e| format!("物品顺序：{e:?}"))
        })
    }
}

/// 写下 `items` 当前的顺序。`store` 须是主维度的。
pub(crate) fn write(store: &mut dyn StateStore, items: &ItemRegistry) -> Result<(), String> {
    store
        .write_state(ORDER_DOMAIN, &mw_items::encode_order(items))
        .map_err(|e| format!("{ORDER_DOMAIN}：{e}"))
}
