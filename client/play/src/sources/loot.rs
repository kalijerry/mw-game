//! 结构里的箱子：默认世界的地下遗迹。几率直接取遗迹的出货表。
//!
//! 边境世界据点的箱子不登记：建世界时选不到那种地形，宿主也没有给那些箱子装货。

use std::collections::BTreeMap;

use super::{note, Book};
use mw_items::source::ChestOdds;

pub(super) fn add(b: &mut Book<'_>) {
    let mut found: BTreeMap<&str, Vec<ChestOdds>> = BTreeMap::new();
    for (layer, item, min, max, permyriad) in mw_ruins::home_loot_odds() {
        found.entry(item).or_default().push(ChestOdds {
            place: format!("ui.chest.ruin{layer}"),
            permyriad,
            min,
            max,
        });
    }
    for (item, chests) in found {
        if b.items.id(item).is_some() {
            b.out.add_chest(item, &note("ruin_chest"), chests);
        }
    }
}
