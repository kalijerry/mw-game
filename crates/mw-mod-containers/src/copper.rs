//! 铜箱名称表、陷阱箱与比较器满度/合成器读数计算（规则纯函数，无浮点、无墙钟）。

use crate::crafter::CRAFTER_OUTPUT;
use crate::Memory;
use mw_items::{ItemRegistry, ItemStack};

/// 陷阱箱方块名。
pub const TRAPPED_CHEST_BLOCK: &str = "base:trapped_chest";

/// 八种可氧化/涂蜡铜箱的方块名（4 档氧化 × 未涂蜡/涂蜡），独立于工业铜箍箱 `base:chest_copper`。
pub const COPPER_CHEST_BLOCKS: [&str; 8] = [
    "base:copper_chest",
    "base:copper_chest_exposed",
    "base:copper_chest_weathered",
    "base:copper_chest_oxidized",
    "base:waxed_copper_chest",
    "base:waxed_copper_chest_exposed",
    "base:waxed_copper_chest_weathered",
    "base:waxed_copper_chest_oxidized",
];

/// 判断方块名是否属于 8 种可氧化/涂蜡铜箱之一。
pub fn is_copper_chest(name: &str) -> bool {
    COPPER_CHEST_BLOCKS.contains(&name)
}

/// 按整数比例计算普通容器的比较器满度读数（`0..=15`）。
///
/// 全空返回 0；只要有物品至少返回 1；全满返回 15。
/// 对 `1/2/4/8/16/32/64` 等 64 的约数堆叠上限完全精确，无浮点误差。
pub fn fullness_signal(slots: &[Option<ItemStack>], items: &ItemRegistry) -> u8 {
    if slots.is_empty() {
        return 0;
    }
    const SCALE: u128 = 64 * 1000;
    let mut any = false;
    let mut sum = 0u128;
    for stack in slots.iter().flatten() {
        if stack.count == 0 {
            continue;
        }
        any = true;
        let cap = u128::from(items.max_stack(stack.item).max(1));
        sum = sum.saturating_add(u128::from(stack.count).saturating_mul(SCALE) / cap);
    }
    if !any {
        return 0;
    }
    let denom = (slots.len() as u128).saturating_mul(SCALE);
    (1 + sum.saturating_mul(14) / denom).min(15) as u8
}

/// 计算自动合成器的比较器读数（`0..=9`）：合成格 `0..9` 中已占用或已禁用的格数，每格至多计一次。
pub fn crafter_signal(slots: &[Option<ItemStack>], memory: Option<&Memory>) -> u8 {
    let disabled = memory.map_or(0, |m| m.disabled);
    (0..CRAFTER_OUTPUT)
        .filter(|&i| slots.get(i).is_some_and(Option::is_some) || (disabled & (1u16 << i)) != 0)
        .count() as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_items::ItemId;

    fn items() -> ItemRegistry {
        ItemRegistry::from_json(
            r#"{"items":[
                {"key":"stone","name":"石","category":"block","max_stack":64},
                {"key":"pearl","name":"珠","category":"material","max_stack":16}
            ]}"#,
        )
        .unwrap()
    }

    #[test]
    fn hopper_fullness_matches_standard_sorter_thresholds() {
        let items = items();
        let stone = ItemId(0);
        let mut slots = vec![None; 5];
        assert_eq!(fullness_signal(&slots, &items), 0);
        slots[0] = Some(ItemStack::new(stone, 1));
        assert_eq!(fullness_signal(&slots, &items), 1);
        slots[0] = Some(ItemStack::new(stone, 18));
        for s in &mut slots[1..5] {
            *s = Some(ItemStack::new(stone, 1));
        }
        assert_eq!(fullness_signal(&slots, &items), 1, "22/320 -> 1");
        slots[0] = Some(ItemStack::new(stone, 19));
        assert_eq!(fullness_signal(&slots, &items), 2, "23/320 -> 2");
        slots[0] = Some(ItemStack::new(stone, 41));
        assert_eq!(fullness_signal(&slots, &items), 2, "45/320 -> 2");
        slots[0] = Some(ItemStack::new(stone, 42));
        assert_eq!(fullness_signal(&slots, &items), 3, "46/320 -> 3");
        for s in &mut slots {
            *s = Some(ItemStack::new(stone, 64));
        }
        assert_eq!(fullness_signal(&slots, &items), 15);
    }

    #[test]
    fn crafter_signal_counts_occupied_or_disabled_once_each() {
        let items = items();
        let mut slots = vec![None; 10];
        assert_eq!(crafter_signal(&slots, None), 0);
        slots[0] = Some(ItemStack::new(ItemId(0), 1));
        slots[9] = Some(ItemStack::new(ItemId(0), 10)); // 成品格不计入 0..9
        let mut m = Memory::empty();
        m.disabled = (1 << 0) | (1 << 2) | (1 << 8);
        assert_eq!(crafter_signal(&slots, Some(&m)), 3);
        m.disabled = 0b1_1111_1111;
        assert_eq!(crafter_signal(&slots, Some(&m)), 9);
        assert_eq!(fullness_signal(&slots[..1], &items), 1);
    }
}
