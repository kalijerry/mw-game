//! 近战磨损：打中一下，手里的剑扣一点耐久。哪些东西算剑由战斗包决定。

use mw_items::{ItemRegistry, ItemStack};
use mw_mod_combat::host::weapon_wear;
use mw_mod_player::Op;

/// 这次打中要记的磨损操作；手里不是剑时没有。
pub(super) fn sword(held: Option<&str>) -> Option<Op> {
    let amount = weapon_wear(held);
    (amount > 0).then_some(Op::WearHeld { amount })
}

/// 这一下会把它用坏时，返回它的名字，用来告诉玩家。
pub(super) fn breaking(items: &ItemRegistry, held: Option<ItemStack>) -> Option<String> {
    let stack = held?;
    let left = items.tool_durability(stack)?.0;
    (left == 1).then(|| items.get(stack.item).name.clone())
}
