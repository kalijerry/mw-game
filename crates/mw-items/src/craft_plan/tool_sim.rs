//! 耐久工具（含 `mw-gear` 组装工具）的剩余耐久查询与扣减辅助。

use crate::item::{ItemRegistry, ItemStack};

const GEAR_TOOL_KEY: &str = "gear.tool";

pub(crate) fn stack_durability(reg: &ItemRegistry, stack: ItemStack) -> u32 {
    if let Some((rem, _)) = reg.tool_durability(stack) {
        return rem;
    }
    let Some(bytes) = reg.entry(stack, GEAR_TOOL_KEY) else {
        return 0;
    };
    let (Some(state), Ok(table)) = (mw_gear::ToolState::from_bytes(&bytes), mw_gear::builtin())
    else {
        return 0;
    };
    state
        .parts
        .stats(&table)
        .map_or(0, |s| state.remaining(s.durability))
}

pub(crate) fn damage_any_tool(
    reg: &ItemRegistry,
    stack: ItemStack,
    amount: u32,
) -> Option<ItemStack> {
    if reg.tool_durability(stack).is_some() {
        return reg.damage_tool(stack, amount);
    }
    let Some(bytes) = reg.entry(stack, GEAR_TOOL_KEY) else {
        return Some(stack);
    };
    let (Some(mut state), Ok(table)) = (mw_gear::ToolState::from_bytes(&bytes), mw_gear::builtin())
    else {
        return Some(stack);
    };
    let Some(stats) = state.parts.stats(&table) else {
        return Some(stack);
    };
    state.wear = state.wear.saturating_add(amount);
    (state.remaining(stats.durability) > 0)
        .then(|| reg.with_entry(stack, GEAR_TOOL_KEY, Some(state.to_bytes())))
}
