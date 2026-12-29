//! What pipes and machine faces may put into and take out of a chest.

use super::{Chest, ItemStore, SEALED};
use crate::supply::SupplyWatch;
use crate::{ItemId, Stack};

impl ItemStore for Chest {
    fn rank(&self) -> i8 {
        self.rank
    }

    fn supply_watch(&self) -> Option<SupplyWatch> {
        Some(self.restock.watch())
    }

    fn fill_level(&self) -> Option<(u32, u32)> {
        let slots = u32::try_from(self.slots.len()).unwrap_or(u32::MAX);
        Some((self.total(), slots.saturating_mul(self.stack_limit)))
    }

    fn held(&self, item: ItemId) -> Option<u32> {
        Some(self.count_of(item))
    }

    fn takeable(&self, item: ItemId) -> Option<u32> {
        Some(self.takeable_count(item))
    }

    fn put_back(&mut self, stack: Stack) -> u32 {
        let back = self.put_back_lanes(stack);
        back.unwrap_or_else(|| self.give(stack))
    }

    /// Tops up matching stacks first, then fills empty slots in index order.
    fn give(&mut self, stack: Stack) -> u32 {
        if let Some(taken) = self.give_lanes(stack) {
            return taken;
        }
        if let Some(taken) = self.give_large(stack) {
            return taken;
        }
        let mut left = stack.count;
        for s in self.slots.iter_mut().flatten() {
            if s.item == stack.item && left > 0 {
                let n = left.min(self.stack_limit - s.count);
                s.count += n;
                left -= n;
            }
        }
        let held = self.unique && self.slots.iter().flatten().any(|s| s.item == stack.item);
        for slot in self.slots.iter_mut().filter(|s| s.is_none() && !held) {
            if left == 0 {
                break;
            }
            let n = left.min(self.stack_limit);
            *slot = Some(Stack {
                item: stack.item,
                count: n,
            });
            left -= n;
            if self.unique {
                break;
            }
        }
        if left < stack.count {
            self.mark.touch();
            self.restock.note();
        }
        stack.count - left
    }

    fn take(&mut self, max: u32, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        if let Some(large) = self.large_view(filter) {
            return self.take_large(large, max);
        }
        let at = (0..self.slots.len()).find(|&i| {
            self.may_give(i) && self.slots[i].is_some_and(|s| s.item != SEALED && filter(s.item))
        })?;
        let slot = &mut self.slots[at];
        let s = slot.as_mut()?;
        let n = max.min(s.count);
        let out = Stack {
            item: s.item,
            count: n,
        };
        s.count -= n;
        if s.count == 0 {
            *slot = None;
        }
        if n > 0 {
            self.mark.touch();
        }
        (n > 0).then_some(out)
    }

    fn peek(&self, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        if let Some(large) = self.large_view(filter) {
            return Some(large);
        }
        let slots = self.slots.iter().enumerate();
        slots
            .filter(|&(i, _)| self.may_give(i))
            .filter_map(|(_, s)| *s)
            .find(|s| s.item != SEALED && filter(s.item))
    }
}
