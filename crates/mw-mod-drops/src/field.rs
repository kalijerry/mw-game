//! 宿主提供的地形与堆叠上限。未接入宿主时退回平地与固定上限。

use mw_drops::Field;
use mw_items::{ItemId, ItemRegistry};
use std::sync::Arc;

/// 平地：`y` 不高于给定格的都是实心，没有水。未接入宿主地形时的默认地面。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlatGround(pub i32);

impl Field for FlatGround {
    fn solid(&self, cell: [i32; 3]) -> bool {
        cell[1] <= self.0
    }

    fn wet(&self, _cell: [i32; 3]) -> bool {
        false
    }

    fn flow(&self, _cell: [i32; 3]) -> [f32; 2] {
        [0.0; 2]
    }
}

/// 物品的堆叠上限：有物品表且编号在表内取表值，否则取 `fallback`。
pub(crate) fn stack_limit(reg: &Option<Arc<ItemRegistry>>, item: u32, fallback: u32) -> u32 {
    match reg {
        Some(r) if (item as usize) < r.len() => r.max_stack(ItemId(item)),
        _ => fallback,
    }
}
