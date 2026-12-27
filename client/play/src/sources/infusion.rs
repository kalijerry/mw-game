//! 魔法站点做出来、配方表里没有的东西：注谐台（主材、副材加一级台）和熬釜（基料加釜）。

use super::Book;
use mw_items::source::Way;
use mw_mod_magic::INFUSION_RECIPES;

const TABLE: &str = "infusion_table_t1";
const CAULDRON: &str = "brew_cauldron";
/// 熬釜收的基料，与 `mw-mod-magic` 的站点一致。
const POTIONS: [&str; 5] = ["swift", "light", "hardy", "keen", "deft"];

pub(super) fn add(b: &mut Book<'_>) {
    for r in INFUSION_RECIPES {
        let mut needs = vec![r.main];
        for &(item, n) in r.sides {
            needs.extend(std::iter::repeat_n(item, n));
        }
        needs.push(TABLE);
        b.add(r.id, Way::Interact, &needs, "infusion");
    }
    for name in POTIONS {
        let potion = format!("potion_{name}");
        let base = format!("brew_base_{name}");
        b.add(&potion, Way::Interact, &[&base, CAULDRON], "cauldron");
    }
}
