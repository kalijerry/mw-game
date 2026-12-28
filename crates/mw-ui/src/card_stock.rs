//! 配方卡片判断缺料时认哪些库存。要和 `+` 实际取料的范围一致：
//! 合成格、背包、快捷栏、行囊、副手；库网终端则是库网现货加随身物品。
//! 附近箱子的内容界面拿不到，不在其内。

use std::collections::BTreeMap;

use mw_items::fill_plan::{available_counts, FillSnapshot};
use mw_items::{ItemId, PlayerInv};

use crate::ui::Screen;
use crate::Data;

pub(crate) fn of(screen: &Screen, data: &Data, player: &PlayerInv) -> BTreeMap<ItemId, u32> {
    match screen {
        Screen::Vault(v) => v
            .joint_counts(player)
            .into_iter()
            .map(|(id, n)| (id, u32::try_from(n).unwrap_or(u32::MAX)))
            .collect(),
        _ => available_counts(data.items, &FillSnapshot::from_player(player, &[])),
    }
}
