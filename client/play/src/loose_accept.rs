//! 掉落物拾取容量判定：判断背包与收纳包能否容纳掉落物，避免满包时仍吸附悬停。

use crate::survival::Survival;
use mw_items::{DataId, Inventory, ItemId, ItemRegistry};

fn inv_room(inv: &Inventory, max: u32, item: ItemId, data: Option<DataId>) -> u32 {
    inv.slots()
        .iter()
        .map(|slot| match slot {
            None => max,
            Some(st) if st.item == item && st.data == data => max.saturating_sub(st.count),
            Some(_) => 0,
        })
        .fold(0u32, u32::saturating_add)
}

/// 只读判断玩家背包能否收下指定掉落物（含主包部分叠加及收纳包整堆可容纳），避免满背包仍吸附悬停。
pub(crate) fn can_accept_drop(
    s: &Survival<'_>,
    drop_items: Option<&ItemRegistry>,
    item: u32,
    data: u32,
    count: u32,
) -> bool {
    if count == 0 {
        return false;
    }
    let (item_id, data_id) = match drop_items {
        Some(reg) if !std::ptr::eq(reg, s.items) => {
            if (item as usize) >= reg.len() {
                return false;
            }
            let Some(id) = s.items.id(&reg.get(ItemId(item)).key) else {
                return false;
            };
            let d = match data {
                0 => None,
                n => {
                    let Some(raw) = reg.try_item_data(DataId(n - 1)) else {
                        return false;
                    };
                    s.items.intern_data((*raw).clone())
                }
            };
            (id, d)
        }
        _ => {
            if (item as usize) >= s.items.len() {
                return false;
            }
            (ItemId(item), (data != 0).then_some(DataId(data - 1)))
        }
    };
    let max = s.items.max_stack(item_id);
    if max == 0 {
        return false;
    }
    if inv_room(&s.inv.inv, max, item_id, data_id) > 0 {
        return true;
    }
    s.items.get(item_id).expand.is_none() && inv_room(&s.inv.pack, max, item_id, data_id) >= count
}
