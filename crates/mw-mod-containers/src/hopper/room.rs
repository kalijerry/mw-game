//! 自动搬运件往一个容器里放东西时选哪一格。

use super::Port;
use crate::{fuel_burn_ms, FURNACE_FUEL_SLOT};
use mw_items::{ItemRegistry, ItemStack};

/// `slots` 里能再收一件 `stack` 的格：先补同种，再用空格。`down` 只对熔炉有意义：
/// 为真进原料槽，为假进燃料槽（不是燃料就没有格）。其他自动搬运件也按这条规则放。
/// 合成器要看记住的配方，这里总是没有格，改用 [`crate::crafter_room`]。
pub fn room(
    slots: &[Option<ItemStack>],
    kind: Port,
    down: bool,
    stack: &ItemStack,
    items: &ItemRegistry,
) -> Option<usize> {
    let fuel = FURNACE_FUEL_SLOT as usize;
    let range = match kind {
        Port::Store => 0..slots.len(),
        Port::Crafter => return None,
        Port::Jukebox => return crate::jukebox::can_insert_disc(slots, stack, items).then_some(0),
        Port::Furnace if down => 0..fuel.min(slots.len()),
        Port::Furnace => {
            fuel_burn_ms(&items.get(stack.item).key)?;
            fuel..(fuel + 1).min(slots.len())
        }
    };
    let cap = items.max_stack(stack.item);
    range
        .clone()
        .find(|&j| slots[j].is_some_and(|s| s.same_kind(stack) && s.count < cap))
        .or_else(|| range.clone().find(|&j| slots[j].is_none()))
}
