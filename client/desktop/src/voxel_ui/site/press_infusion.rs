//! 注谐配方按钮的料对不对，按下时就说清要什么：服务端只能回“不符”，物品名在本机翻。

use crate::voxel_ui::enchant_view::item_name_by_key;
use mw_items::ItemRegistry;
use mw_play::{SitePage, SiteValue};
use mw_ui::i18n::{tr, tr_args};

/// 页面行里台上的物品，主材在前。
pub(super) fn on_table(page: &SitePage) -> Vec<String> {
    let rows = page.rows.iter();
    rows.filter_map(|(key, value)| match value {
        SiteValue::Item(item) if key == "center" || key == "pedestal" => Some(item.to_string()),
        _ => None,
    })
    .collect()
}

/// 按钮是注谐配方而台上的料不对时，返回该放什么。
pub(super) fn missing(key: &str, on_table: &[String], reg: &ItemRegistry) -> Option<String> {
    let item = |key: &str| item_name_by_key(reg, key);
    let (main, sides) = mw_play::infusion_needs(key.strip_prefix("infuse_")?, on_table)?;
    let sides = sides.iter().map(|&(i, n)| format!("{}×{n}", item(i)));
    let sides = sides.collect::<Vec<_>>().join("、");
    let name = tr(&format!("ui.site.act.{key}"));
    Some(tr_args(
        "desk.vui.infusion_needs",
        &[("name", &name), ("main", &item(main)), ("sides", &sides)],
    ))
}
