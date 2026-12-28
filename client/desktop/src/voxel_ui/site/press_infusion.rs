//! 按下站点按钮前先查手头的料对不对，缺了当场说清：服务端最多回“不符”，物品名在本机翻。

use crate::voxel_ui::enchant_view::item_name_by_key;
use mw_items::ItemRegistry;
use mw_play::{SitePage, SiteValue};
use mw_ui::i18n::{tr, tr_args};

use crate::voxel_ui::VoxelUi;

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

impl VoxelUi {
    /// 放入按钮要的东西背包和手上都没有时，返回提示；创造模式不查。
    pub(super) fn nothing_to_put(&mut self, key: &str) -> Option<String> {
        let (item, _) = mw_play::parse_put(key)?;
        if self.ui.mode() == crate::survival::Mode::Creative {
            return None;
        }
        let none = self.ui.with_survival(|s| {
            let id = s.items.id(item);
            let id = id.or_else(|| s.items.id(&format!("base:{item}")))?;
            let held = s.inv.cursor.0.is_some_and(|c| c.item == id);
            (!held && s.inv.inv.count(id) == 0).then_some(())
        });
        none?;
        let name = item_name_by_key(self.ui.items(), item);
        Some(tr_args("play.pick.missing", &[("name", &name)]))
    }
}
