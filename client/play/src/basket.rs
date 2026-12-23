//! 手提篮在单机与客户端一侧的适配：手持使用、物品堆读写与准入判定。
//! 规则与二进制编码均来自 `mw_mod_farm::host`，与服务端共用同一份。

use crate::Survival;
use mw_items::{ItemData, ItemId, ItemRegistry, ItemStack};
pub use mw_mod_farm::host::{
    basket_op_text, is_basket_key, BasketOp, BasketSlot, BASKET, BASKET_KEY, BASKET_SLOTS,
    BASKET_SYSTEM,
};
use mw_player::FrameInput;

/// 物品堆是不是手提篮。
pub fn is_basket_stack(items: &ItemRegistry, stack: ItemStack) -> bool {
    is_basket_key(&items.get(stack.item).key)
}

/// 物品定义是否允许放入手提篮。
pub fn basket_allows(items: &ItemRegistry, item: ItemId) -> bool {
    let def = items.get(item);
    let is_food = def.food.as_ref().is_some_and(|f| f.satiety > 0);
    mw_mod_farm::host::basket_allows(&def.key, is_food)
}

/// 把手提篮的附加数据解成 12 格物品堆。
pub fn read_basket(
    items: &ItemRegistry,
    stack: ItemStack,
) -> Result<Vec<Option<ItemStack>>, String> {
    let raw = items.entry(stack, BASKET_KEY);
    let decoded = mw_mod_farm::host::decode_basket(raw.as_deref())?;
    let mut out = Vec::with_capacity(BASKET_SLOTS);
    for slot in decoded {
        let Some(s) = slot else {
            out.push(None);
            continue;
        };
        let id = items
            .id(&s.item)
            .ok_or_else(|| format!("手提篮含未知物品 {}", s.item))?;
        let data: ItemData = s.data.into_iter().collect();
        out.push(Some(ItemStack {
            item: id,
            count: s.count,
            data: items.intern_data(data),
        }));
    }
    Ok(out)
}

/// 把 12 格物品堆写回手提篮的附加数据（全空时删键）。
pub fn write_basket(
    items: &ItemRegistry,
    basket: ItemStack,
    slots: &[Option<ItemStack>],
) -> Result<ItemStack, String> {
    let mut encoded = Vec::with_capacity(slots.len());
    for slot in slots {
        let Some(s) = slot else {
            encoded.push(None);
            continue;
        };
        let key = items.get(s.item).key.clone();
        let data = s
            .data
            .and_then(|d| items.try_item_data(d))
            .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default();
        encoded.push(Some(BasketSlot {
            item: key,
            count: s.count,
            data,
        }));
    }
    let bytes = mw_mod_farm::host::encode_basket(&encoded)?;
    Ok(items.with_entry(basket, BASKET_KEY, bytes))
}

/// 手持手提篮按使用键：消费此次按压并返回所在快捷栏格号。
pub(crate) fn use_basket(input: &mut FrameInput, s: Option<&Survival<'_>>) -> Option<usize> {
    if !(input.use_pressed || input.use_held) {
        return None;
    }
    let s = s?;
    let held = s.inv.held()?;
    if held.count != 1 || !is_basket_stack(s.items, held) {
        return None;
    }
    input.use_held = false;
    std::mem::take(&mut input.use_pressed).then_some(s.inv.selected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_and_write_basket_preserve_item_data_and_refuse_nesting() {
        let (items, _) = crate::default_items().unwrap();
        let basket_id = items.id(BASKET).unwrap();
        assert_eq!(items.max_stack(basket_id), 1);
        let basket = ItemStack::new(basket_id, 1);

        let seed = ItemStack::new(items.id("seed_wheat").unwrap(), 5);
        let traited = items.with_entry(seed, "farm.traits", Some(vec![1, 2, 3]));
        let mut slots = vec![None; BASKET_SLOTS];
        slots[0] = Some(traited);
        let saved = write_basket(&items, basket, &slots).unwrap();
        assert_eq!(read_basket(&items, saved).unwrap(), slots);

        let empty = write_basket(&items, saved, &[None; BASKET_SLOTS]).unwrap();
        assert_eq!(empty.data, None);

        let mut nested = vec![None; BASKET_SLOTS];
        nested[0] = Some(basket);
        assert!(write_basket(&items, basket, &nested).is_err());
        assert!(!basket_allows(&items, basket_id));
        assert!(basket_allows(&items, items.id("seed_wheat").unwrap()));
        assert!(basket_allows(&items, items.id("produce_wheat").unwrap()));
        assert!(basket_allows(&items, items.id("bread").unwrap()));
        assert!(!basket_allows(&items, items.id("stone").unwrap()));
    }
}
