//! Space promised to packets on their way, kept as counts.
use super::Pipes;
use crate::store::Chest;
use crate::{Cell, ItemId, Stack};
use std::collections::BTreeMap;

impl Pipes {
    /// Points the packet at `at` to `to` and moves its reservation along.
    pub(super) fn book(&mut self, at: Cell, to: Option<Cell>) {
        let Some(t) = self.cargo.get_mut(&at) else {
            return;
        };
        let Stack { item, count } = t.packet.stack;
        let old = std::mem::replace(&mut t.packet.destination, to);
        if old == to {
            return;
        }
        if let Some(c) = old {
            let items = self.reserved.get_mut(&c).expect("booked before");
            let left = items.get_mut(&item).expect("booked before");
            *left -= count;
            if *left == 0 {
                items.remove(&item);
            }
            if items.is_empty() {
                self.reserved.remove(&c);
            }
        }
        if let Some(c) = to {
            *self.reserved.entry(c).or_default().entry(item).or_default() += count;
        }
    }

    /// How much of `stack` the chest at `at` takes once everything already on
    /// its way has arrived. Empty slots cannot be promised to two item kinds.
    pub(super) fn room(&self, at: Cell, stack: Stack) -> u32 {
        let none = BTreeMap::new();
        let coming = self.reserved.get(&at).unwrap_or(&none);
        self.chest(at)
            .map_or(0, |c| room_after(c, coming, stack.item).min(stack.count))
    }
}

// Started slots of an item, and what still fits into them.
fn started(chest: &Chest, item: ItemId) -> (bool, u32) {
    let slots = chest.slots().iter().flatten().filter(|s| s.item == item);
    slots.fold((false, 0), |(_, n), s| {
        (true, n + chest.stack_limit().saturating_sub(s.count))
    })
}

fn room_after(chest: &Chest, coming: &BTreeMap<ItemId, u32>, item: ItemId) -> u32 {
    let limit = chest.stack_limit();
    if limit == 0 {
        return 0;
    }
    let mut empty = chest.slots().iter().filter(|s| s.is_none()).count() as u32;
    for (&other, &count) in coming.iter().filter(|(&i, _)| i != item) {
        let (any, space) = started(chest, other);
        let slots = match chest.is_unique_kind() {
            true => u32::from(!any),
            false => count.saturating_sub(space).div_ceil(limit),
        };
        empty = empty.saturating_sub(slots);
    }
    let (any, space) = started(chest, item);
    let fresh = match (chest.is_unique_kind(), any) {
        (true, true) => 0,
        (true, false) => empty.min(1),
        (false, _) => empty,
    };
    let own = coming.get(&item).copied().unwrap_or(0);
    space
        .saturating_add(fresh.saturating_mul(limit))
        .saturating_sub(own)
}
