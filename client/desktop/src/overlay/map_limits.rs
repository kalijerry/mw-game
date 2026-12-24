//! 服务器对地图功能的限制。默认什么都不限。
//!
//! 规则由服务端定、随进服回复下发；这里按规则和自己身上带的东西算出当下关掉哪些。

use mw_items::{player::HOTBAR, ItemRegistry, PlayerInv};
use mw_net::MapRules;

/// 哪些地图功能被关掉。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct MapLimits {
    pub no_minimap: bool,
    pub no_radar: bool,
    pub no_waypoints: bool,
    pub no_caves: bool,
}

/// 快捷栏、副手、饰品槽或背部槽里有没有这件物品。注册名认不出时按没有算。
fn carries(inv: &PlayerInv, items: &ItemRegistry, key: &str) -> bool {
    // 物品表的键不带默认命名空间。
    let Some(id) = items.id(key.strip_prefix("base:").unwrap_or(key)) else {
        return false;
    };
    let worn = [&inv.off, &inv.trinkets, &inv.back];
    inv.inv
        .slots()
        .iter()
        .take(HOTBAR)
        .chain(worn.iter().flat_map(|w| w.slots()))
        .flatten()
        .any(|s| s.item == id)
}

impl MapLimits {
    /// 按服务器规则和身上的东西算。
    pub(crate) fn of(rules: &MapRules, inv: &PlayerInv, items: &ItemRegistry) -> Self {
        let missing = rules
            .item
            .as_deref()
            .is_some_and(|key| !carries(inv, items, key));
        Self {
            no_minimap: rules.no_minimap || missing,
            no_radar: rules.no_radar,
            no_waypoints: rules.no_waypoints,
            no_caves: rules.no_caves,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_items::ItemStack;

    #[test]
    fn a_required_item_hides_the_minimap_until_carried() {
        let (items, _) = mw_play::default_items().unwrap();
        let mut inv = PlayerInv::new();
        let mut rules = MapRules::default();
        assert_eq!(MapLimits::of(&rules, &inv, &items), MapLimits::default());
        rules.require("base:stone").unwrap();
        assert!(MapLimits::of(&rules, &inv, &items).no_minimap);
        let stone = items.id("stone").unwrap();
        inv.inv.set(HOTBAR, Some(ItemStack::new(stone, 1)));
        assert!(MapLimits::of(&rules, &inv, &items).no_minimap, "背包里不算");
        inv.off.set(0, Some(ItemStack::new(stone, 1)));
        assert!(!MapLimits::of(&rules, &inv, &items).no_minimap);
        rules.require("base:nothing_like_this").unwrap();
        rules.turn_off("radar").unwrap();
        let got = MapLimits::of(&rules, &inv, &items);
        assert!(got.no_minimap && got.no_radar && !got.no_caves);
    }
}
