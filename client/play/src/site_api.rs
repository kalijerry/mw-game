//! 站点页里的货品显示名。页面内容与站点命令只走联机（服务端的窗口查询与 `Configure` 命令）。

use mw_packs::SiteValue;

/// 站点页里货品的显示名：物品查物品表，流体查语言表，都没有时用稳定键。
pub fn goods_name(items: &mw_items::ItemRegistry, value: &SiteValue) -> Option<String> {
    match value {
        SiteValue::Item(key) => Some(crate::look_factory::item_name(items, key)),
        SiteValue::Fluid(key) => {
            Some(crate::look_factory::fluid_name(key).unwrap_or_else(|| key.clone()))
        }
        _ => None,
    }
}
