//! 模块工具：拿刃部、扣件点背包里的鹤嘴锄胚或重劈刀胚装进去；没装刃部用不了。
//! 能装什么、数值多少按 `mw_gear::tools_modular_tools_later`，这里只管物品数据与背包。

use crate::{Cursor, ItemRegistry, ItemStack, ToolKind, ToolSpec};
use mw_gear::tools_modular_tools_later::{frame_shape, Held, LaterShape};

/// 物品数据里已装部件的键，内容是逗号分隔的物品名。
pub const TOOL_PARTS_KEY: &str = "tool.parts";

impl ItemRegistry {
    /// 这一堆是工具胚时，它装了哪些部件。
    pub fn modular_tool(&self, stack: ItemStack) -> Option<Held> {
        let shape = frame_shape(&self.get(stack.item).key)?;
        let data = self
            .entry(stack, TOOL_PARTS_KEY)
            .and_then(|b| String::from_utf8(b).ok())
            .unwrap_or_default();
        Some(Held::from_parts(shape, data.split(',')))
    }

    /// 这一堆实际的挖掘属性：鹤嘴锄按装的刃部算，重劈刀和空胚不能挖；其他物品取定义。
    pub fn tool_spec(&self, stack: ItemStack) -> Option<ToolSpec> {
        let Some(held) = self.modular_tool(stack) else {
            return self.get(stack.item).tool;
        };
        let blade = held.blade?;
        (held.shape == LaterShape::Mattock).then_some(ToolSpec {
            kind: ToolKind::Mattock,
            tier: blade.tier,
            speed_pct: blade.speed_pct,
            max_durability: held.durability()?,
        })
    }

    /// 决定近战伤害的物品名：装了刃的重劈刀按刃部，其他按自身。
    pub fn weapon_key(&self, stack: ItemStack) -> String {
        self.modular_tool(stack)
            .filter(|h| h.shape == LaterShape::Cleaver)
            .and_then(|h| h.blade_key())
            .unwrap_or_else(|| self.get(stack.item).key.clone())
    }

    /// 光标上是能装进这一格工具胚的部件时装上一件并返回 `true`。
    pub(crate) fn install_tool_part(
        &self,
        slot: &mut Option<ItemStack>,
        cursor: &mut Cursor,
    ) -> bool {
        let (Some(part), Some(stack)) = (cursor.0, *slot) else {
            return false;
        };
        let Some(mut held) = self.modular_tool(stack) else {
            return false;
        };
        if !held.install(&self.get(part.item).key) {
            return false;
        }
        let data = held.parts().join(",").into_bytes();
        *slot = Some(self.with_entry(stack, TOOL_PARTS_KEY, Some(data)));
        cursor.0 = (part.count > 1).then(|| part.with_count(part.count - 1));
        true
    }
}
