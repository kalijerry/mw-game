//! 自动合成器：按记住的配方做。单机与服务端只经这里的 [`craft`]。
//!
//! 容器共 10 格：前 9 格是 3×3 合成格，最后一格放成品。做什么由 [`Memory`] 记着，
//! 合成格里只放料，不用留样子。合成手具每做一份扣一点耐久，用坏后要再放一把。

use crate::hopper::HopperWorld;
use crate::Memory;
use mw_items::{ItemRegistry, ItemStack, RecipeRegistry};
use mw_runtime::Coord;

/// 合成器方块名。
pub const CRAFTER_BLOCK: &str = "base:crafter";
/// 容器格数。
pub const CRAFTER_SLOTS: usize = 10;
/// 成品格。
pub const CRAFTER_OUTPUT: usize = 9;

/// 做一份。没记配方、有格缺料或摆错、成品格放不下时不动，返回假。
pub fn craft(
    slots: &mut [Option<ItemStack>],
    memory: Option<&Memory>,
    items: &ItemRegistry,
    recipes: &RecipeRegistry,
) -> bool {
    let Some(memory) = memory else { return false };
    if slots.len() != CRAFTER_SLOTS {
        return false;
    }
    let made = if memory.is_free_mode() {
        let blocked = (0..CRAFTER_OUTPUT).any(|i| memory.is_disabled(i) && slots[i].is_some());
        if blocked {
            return false;
        }
        let mut grid = mw_items::Grid::new(3, 3);
        for (i, s) in slots.iter().take(CRAFTER_OUTPUT).enumerate() {
            grid.cells.set(i, *s);
        }
        let Some(recipe) = grid.find(recipes) else {
            return false;
        };
        recipe.output
    } else {
        let ready = slots.iter().take(CRAFTER_OUTPUT).enumerate();
        let ready = ready.into_iter().all(|(i, s)| match s {
            Some(s) => memory.wants(i, s, items),
            None => memory.cells[i].is_none(),
        });
        let Some(made) = recipes.get(&memory.recipe).map(|r| r.output) else {
            return false;
        };
        if !ready {
            return false;
        }
        made
    };
    let held = match slots[CRAFTER_OUTPUT] {
        None => 0,
        Some(s) if s.same_kind(&made) => s.count,
        Some(_) => return false,
    };
    if held + made.count > items.max_stack(made.item) {
        return false;
    }
    slots[CRAFTER_OUTPUT] = Some(made.with_count(held + made.count));
    for slot in slots.iter_mut().take(CRAFTER_OUTPUT) {
        *slot = slot.and_then(|s| items.after_craft(s));
    }
    true
}

/// 让 `pos` 处的合成器做一份；那里不是合成器或做不成时返回假。
pub fn craft_at(
    world: &mut dyn HopperWorld,
    pos: [Coord; 3],
    items: &ItemRegistry,
    recipes: &RecipeRegistry,
) -> bool {
    if world.block_name(pos) != Some(CRAFTER_BLOCK) {
        return false;
    }
    let Some(mut slots) = world.slots(pos) else {
        return false;
    };
    let memory = world.memory(pos);
    let made = craft(&mut slots, memory.as_ref(), items, recipes);
    if made {
        world.set_slots(pos, slots);
    }
    made
}

#[cfg(test)]
mod tests;
