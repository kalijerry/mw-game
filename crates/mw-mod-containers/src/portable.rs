//! 便携折叠储物箱与跨维个人绑定储物箱的容器层纯规则：比较器读数、打包/解包、发射器放置与守恒交接。

use mw_items::storage::{
    is_bound_chest_key, is_portable_box_key, item_for_portable_box_block, portable_box_block,
};
use mw_items::{
    BoundChest, Inventory, ItemRegistry, ItemStack, PortableBoxPayload, StorageError,
    PORTABLE_BOX_SLOTS,
};
use mw_runtime::action::Reject;

/// 判断方块稳定名是否为便携折叠储物箱（无色或 16 色）。
pub fn is_portable_box_block(name: &str) -> bool {
    name.starts_with("base:") && is_portable_box_key(name)
}

/// 判断方块稳定名是否为跨维个人绑定储物箱。
pub fn is_bound_chest_block(name: &str) -> bool {
    name.starts_with("base:") && is_bound_chest_key(name)
}

/// 计算容器的比较器信号强度（0..=15，纯整数运算，无浮点误差）。
///
/// 空容器返回 0；非空时按每格填充率 `count / base_max_stack` 之和除以总格数，
/// 映射到 `1 + floor(ratio * 14)` 并夹紧在 `1..=15`。
pub fn comparator_level(slots: &[Option<ItemStack>], items: &ItemRegistry) -> u8 {
    if slots.is_empty() {
        return 0;
    }
    let mut non_empty = false;
    // 用 64 位定点放大 1_000_000 倍累积各格填充比，避免浮点平台差异。
    const SCALE: u128 = 1_000_000;
    let mut sum: u128 = 0;
    for cell in slots {
        let Some(stack) = cell else { continue };
        if stack.count == 0 {
            continue;
        }
        non_empty = true;
        let cap = items.get(stack.item).max_stack.max(1);
        let fill = u128::from(stack.count).min(u128::from(cap));
        sum = sum.saturating_add(fill * SCALE / u128::from(cap));
    }
    if !non_empty {
        return 0;
    }
    let level = 1 + (sum * 14) / (slots.len() as u128 * SCALE);
    level.min(15) as u8
}

/// 将 27 格便携箱内容打包为对应的 `portable_box[_<color>]` 物品堆（空箱不带载荷）。
pub fn pack_box_item(
    reg: &ItemRegistry,
    block_name: &str,
    slots: &[Option<ItemStack>],
) -> Result<ItemStack, StorageError> {
    let key = item_for_portable_box_block(block_name).ok_or(StorageError::InvalidKey)?;
    let id = reg.id(&key).ok_or(StorageError::InvalidKey)?;
    let payload = PortableBoxPayload::from_slots(reg, slots)?;
    reg.with_portable_box_contents(ItemStack::new(id, 1), payload.as_ref())
}

/// 将便携箱物品堆解包为固定 27 格槽位向量（无载荷则返回空 27 格）。
pub fn unpack_box_item(
    reg: &ItemRegistry,
    stack: ItemStack,
) -> Result<Vec<Option<ItemStack>>, StorageError> {
    let key = &reg.get(stack.item).key;
    if !is_portable_box_key(key) {
        return Err(StorageError::InvalidKey);
    }
    match reg.portable_box_contents(stack)? {
        Some(payload) => payload.into_slots(reg),
        None => Ok(vec![None; PORTABLE_BOX_SLOTS]),
    }
}

/// 发射器待放置的便携折叠储物箱：`(方块稳定名, 解包后的 27 格槽位)`。
pub type PlacedPortableBox = (String, Vec<Option<ItemStack>>);

/// 发射器尝试向目标格直接放置便携折叠储物箱。
///
/// 目标格非空返回 `Ok(None)`（不消耗物品）；目标格为空且物品为便携箱时，
/// 返回待放置方块稳定名与解包后的 27 格内容。
pub fn dispenser_place_box(
    reg: &ItemRegistry,
    stack: ItemStack,
    target_is_air: bool,
) -> Result<Option<PlacedPortableBox>, StorageError> {
    if !target_is_air {
        return Ok(None);
    }
    let key = &reg.get(stack.item).key;
    let Some(block) = portable_box_block(key) else {
        return Ok(None);
    };
    let slots = unpack_box_item(reg, stack)?;
    Ok(Some((block, slots)))
}

/// 破坏跨维个人绑定储物箱时的掉落表：精准采集工具掉箱体自身，否则返还 8 块冷却玄武岩。
pub fn bound_chest_break_drops(silk_shape: bool) -> Vec<(&'static str, u32)> {
    if silk_shape {
        vec![("bound_chest", 1)]
    } else {
        vec![("cooled_basalt", 8)]
    }
}

/// 在玩家背包与个人绑定储物箱之间原子转移整份物品，严格守恒（任一侧失败则零改动）。
///
/// `to_player` 为真时从 `bound[bound_slot]` 取出 `count` 件放入 `inv`；
/// 为假时从 `inv[inv_slot]` 取出 `count` 件放入 `bound`。
/// 校验基础堆叠上限以免增容核卸下后丢失物资。
pub fn transfer_bound_chest(
    reg: &ItemRegistry,
    bound: &mut BoundChest,
    inv: &mut Inventory,
    (inv_slot, bound_slot): (usize, usize),
    count: u32,
    to_player: bool,
) -> Result<u32, Reject> {
    if count == 0 {
        return Err(Reject::Invalid("数量须为正"));
    }
    if to_player {
        let mut next_bound = bound.clone();
        let mut next_inv = inv.clone();
        let Some(src) = next_bound.inventory().get(bound_slot) else {
            return Err(Reject::Missing);
        };
        if count > src.count {
            return Err(Reject::Invalid("数量超过槽内数量"));
        }
        let taken = src.with_count(count);
        let left = src.count - count;
        next_bound
            .inventory_mut()
            .set(bound_slot, (left > 0).then(|| src.with_count(left)));
        if let Some(rest) = next_inv.insert(reg, taken) {
            return Err(Reject::NoSpace {
                key: mw_runtime::action::ResKey::plain(&reg.get(rest.item).key),
                short: rest.count,
            });
        }
        *bound = next_bound;
        *inv = next_inv;
        Ok(count)
    } else {
        let mut next_bound = bound.clone();
        let mut next_inv = inv.clone();
        let Some(src) = next_inv.get(inv_slot) else {
            return Err(Reject::Missing);
        };
        if count > src.count {
            return Err(Reject::Invalid("数量超过槽内数量"));
        }
        let cap = reg.get(src.item).max_stack;
        let taken = src.with_count(count);
        let left = src.count - count;
        next_inv.set(inv_slot, (left > 0).then(|| src.with_count(left)));
        // 按基础堆叠上限写入个人绑定箱（不依赖增容核）。
        let mut rem = taken.count;
        for i in 0..next_bound.0.len() {
            let cell = next_bound.0.slot_mut(i);
            if let Some(existing) = cell.as_mut() {
                if rem > 0 && existing.same_kind(&taken) {
                    let add = rem.min(cap.saturating_sub(existing.count));
                    existing.count += add;
                    rem -= add;
                }
            }
        }
        for i in 0..next_bound.0.len() {
            if rem == 0 {
                break;
            }
            let cell = next_bound.0.slot_mut(i);
            if cell.is_none() {
                let add = rem.min(cap);
                *cell = Some(taken.with_count(add));
                rem -= add;
            }
        }
        if rem > 0 {
            return Err(Reject::NoSpace {
                key: mw_runtime::action::ResKey::plain(&reg.get(src.item).key),
                short: rem,
            });
        }
        *bound = next_bound;
        *inv = next_inv;
        Ok(count)
    }
}
