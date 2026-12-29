//! 容器矿车满度计算（供探测铁轨比较器输出）与动力炉矿车燃煤加注。

use super::{CartRecord, FURNACE_CART_MAX_FUEL_MS, MAX_SIGNAL_LEVEL};
use mw_mod_containers::{fuel_burn_ms, Chest};

/// 按经典容器满度公式计算 0..=15 信号等级：
/// - 空容器输出 `0`；
/// - 至少有 1 件物品时输出 `1..=15`；
/// - 全部格满堆叠时输出 `15`。
pub(in crate::authority) fn cart_comparator_level(chest: &Chest) -> u8 {
    let slots = chest.slots();
    if slots.is_empty() {
        return 0;
    }
    let items = chest.items();
    let mut sum = 0.0f64;
    let mut occupied = false;
    for s in slots.iter().flatten() {
        let cap = items.max_stack(s.item).max(1) as f64;
        sum += (s.count as f64 / cap).min(1.0);
        if s.count > 0 {
            occupied = true;
        }
    }
    if !occupied {
        return 0;
    }
    let ratio = sum / slots.len() as f64;
    let raw = (1.0 + ratio * f64::from(MAX_SIGNAL_LEVEL - 1)).floor() as u8;
    raw.clamp(1, MAX_SIGNAL_LEVEL)
}

/// 用一件燃料给动力炉矿车加注燃烧时间；不是燃料或已满时返回 `None`。
pub(in crate::authority) fn refuel_furnace_cart(
    rec: &mut CartRecord,
    item_key: &str,
) -> Option<u64> {
    let burn = fuel_burn_ms(item_key)?;
    if rec.fuel_ms >= FURNACE_CART_MAX_FUEL_MS {
        return None;
    }
    let added = burn.min(FURNACE_CART_MAX_FUEL_MS - rec.fuel_ms);
    rec.fuel_ms = rec.fuel_ms.saturating_add(added);
    Some(added)
}
