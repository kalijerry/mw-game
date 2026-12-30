//! 铜傀儡巡检、选箱、氧化与比较器读数纯规则。

use super::{SEARCH_RADIUS_XZ, SEARCH_RADIUS_Y};
use mw_coord::Coord;
use mw_items::{ItemRegistry, ItemStack};
use mw_mod_containers::Chest;
use mw_runtime::action::ResKey;

/// 判断 `pos` 是否落在中心格 `center` 的巡检范围（水平 ±32、竖直 ±8）内，防极端 `Coord` 溢出。
pub(in crate::authority) fn in_search_box(center: [Coord; 3], pos: [Coord; 3]) -> bool {
    let dx = pos[0].abs_diff(center[0]);
    let dy = pos[1].abs_diff(center[1]);
    let dz = pos[2].abs_diff(center[2]);
    dx <= SEARCH_RADIUS_XZ.unsigned_abs()
        && dz <= SEARCH_RADIUS_XZ.unsigned_abs()
        && dy <= SEARCH_RADIUS_Y.unsigned_abs()
}

/// 确定性距离键：在 `i128` 域做差并以 `u128` 饱和平方求和，再按坐标升序打破平局。
pub(in crate::authority) fn dist_key(center: [Coord; 3], pos: [Coord; 3]) -> (u128, [Coord; 3]) {
    let sq = |a: Coord, b: Coord| {
        let d = (i128::from(a) - i128::from(b)).unsigned_abs();
        d.saturating_mul(d)
    };
    let d2 = sq(pos[0], center[0])
        .saturating_add(sq(pos[1], center[1]))
        .saturating_add(sq(pos[2], center[2]));
    (d2, pos)
}

/// 方块格底面中心对应的毫米坐标（饱和防溢出）。
pub(in crate::authority) fn cell_base_mm(cell: [Coord; 3]) -> [Coord; 3] {
    [
        cell[0].saturating_mul(1000).saturating_add(500),
        cell[1].saturating_mul(1000),
        cell[2].saturating_mul(1000).saturating_add(500),
    ]
}

/// 将毫米坐标换算为所在方块格坐标。
pub(in crate::authority) fn cell_of_mm(pos_mm: [Coord; 3]) -> [Coord; 3] {
    [
        pos_mm[0].div_euclid(1000),
        pos_mm[1].div_euclid(1000),
        pos_mm[2].div_euclid(1000),
    ]
}

/// 稳定键转为物品栈，物品未登记或超表返回 `None`。
pub(in crate::authority) fn stack_from_key(
    items: &ItemRegistry,
    key: &ResKey,
    count: u32,
) -> Option<ItemStack> {
    if count == 0 {
        return None;
    }
    let id = items.id(&key.item)?;
    let mut stack = ItemStack::new(id, count);
    let data: mw_items::ItemData = key.data.iter().cloned().collect();
    stack.data = items.intern_data(data);
    Some(stack)
}

/// 判断箱子是否已有与 `key` 同类的物品且仍有空余空间。
pub(in crate::authority) fn matches_with_space(
    chest: &Chest,
    key: &ResKey,
    items: &ItemRegistry,
) -> bool {
    let Some(sample) = stack_from_key(items, key, 1) else {
        return false;
    };
    let cap = items.max_stack(sample.item);
    let has_same = chest.slots().iter().flatten().any(|s| s.same_kind(&sample));
    if !has_same {
        return false;
    }
    chest.slots().iter().any(|s| match s {
        Some(cur) => cur.same_kind(&sample) && cur.count < cap,
        None => true,
    })
}

/// 判断箱子是否完全为空。
pub(in crate::authority) fn is_empty_chest(chest: &Chest) -> bool {
    chest.slots().iter().all(Option::is_none)
}

/// 从铜箱第一个非空槽取出至多 `max_count` 件，返回更新后的槽位快照、物品键与实取数量。
pub(in crate::authority) fn take_from_chest(
    chest: &Chest,
    max_count: u32,
) -> Option<(Vec<mw_mod_containers::Slot>, ResKey, u32)> {
    let (idx, stack) = chest
        .slots()
        .iter()
        .enumerate()
        .find_map(|(i, s)| Some((i, (*s)?)))?;
    let taken = stack.count.min(max_count);
    if taken == 0 {
        return None;
    }
    let key = chest.key_of(&stack);
    let mut next = chest.clone();
    let remain = (stack.count > taken).then(|| stack.with_count(stack.count - taken));
    next.set_slot(idx, remain);
    Some((next.keyed(), key, taken))
}

/// 尝试将携带物品存入目标箱（优先补齐同类再填空槽），返回更新后的槽位快照与实存数量。
pub(in crate::authority) fn deposit_into_chest(
    chest: &Chest,
    key: &ResKey,
    count: u32,
    items: &ItemRegistry,
) -> Option<(Vec<mw_mod_containers::Slot>, u32)> {
    let stack = stack_from_key(items, key, count)?;
    let mut next = chest.clone();
    let placed = next.give(stack);
    (placed > 0).then(|| (next.keyed(), placed))
}

/// 按优先序（已有同类有空位 → 全空箱 → 其它未访问箱）挑选下一只目标箱及其优先级档位。
pub(in crate::authority) fn pick_target_chest(
    center: [Coord; 3],
    candidates: &[([Coord; 3], u8)],
) -> Option<([Coord; 3], u8)> {
    candidates
        .iter()
        .min_by_key(|&(pos, tier)| (*tier, dist_key(center, *pos)))
        .copied()
}
