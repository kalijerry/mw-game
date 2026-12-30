//! Chests whose slots each take one set kind, such as the grid of a crafter.

use super::Chest;
use crate::{ItemId, Stack};

/// What automation may do with one slot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lane {
    /// The kind this slot takes and how many of it; `None` takes nothing.
    pub wants: Option<(ItemId, u32)>,
    /// Whether the content may be taken out.
    pub gives: bool,
}

impl Chest {
    /// Restricts each slot. Slots beyond the list take and give nothing.
    pub fn with_lanes(mut self, lanes: Option<Vec<Lane>>) -> Self {
        self.lanes = lanes.map(Into::into);
        self
    }

    /// Whether this chest has per slot rules.
    pub fn has_lanes(&self) -> bool {
        self.lanes.is_some()
    }

    pub(super) fn may_give(&self, i: usize) -> bool {
        let lanes = self.lanes.as_deref();
        lanes.is_none_or(|l| l.get(i).is_some_and(|l| l.gives))
    }

    /// Room left in the slot for `item`, zero when the slot does not take it.
    fn lane_room(&self, i: usize, item: ItemId) -> u32 {
        let lane = self.lanes.as_deref().and_then(|l| l.get(i));
        let Some((kind, cap)) = lane.and_then(|l| l.wants) else {
            return 0;
        };
        match self.slots[i] {
            _ if kind != item => 0,
            None => cap,
            Some(s) if s.item == item => cap.saturating_sub(s.count),
            Some(_) => 0,
        }
    }

    pub(super) fn lane_space(&self, item: ItemId) -> Option<u32> {
        self.lanes.as_ref()?;
        Some((0..self.slots.len()).map(|i| self.lane_room(i, item)).sum())
    }

    pub(super) fn takeable_count(&self, item: ItemId) -> u32 {
        let slots = self.slots.iter().enumerate();
        let open = slots.filter(|&(i, _)| self.may_give(i));
        let same = open.filter_map(|(_, s)| *s).filter(|s| s.item == item);
        same.map(|s| s.count).sum()
    }

    /// Spreads a delivery over the slots that want it, emptiest first.
    pub(super) fn give_lanes(&mut self, stack: Stack) -> Option<u32> {
        self.lanes.as_ref()?;
        let held = |c: &Chest, i: usize| c.slots[i].map_or(0, |s| s.count);
        let mut given = 0;
        while given < stack.count {
            let open = (0..self.slots.len()).filter(|&i| self.lane_room(i, stack.item) > 0);
            let Some(i) = open.min_by_key(|&i| (held(self, i), i)) else {
                break;
            };
            let count = held(self, i) + 1;
            self.slots[i] = Some(Stack {
                item: stack.item,
                count,
            });
            given += 1;
        }
        if given > 0 {
            self.mark.touch();
            self.restock.note();
        }
        Some(given)
    }

    /// Cargo that was just taken goes back where it can be taken again.
    pub(super) fn put_back_lanes(&mut self, stack: Stack) -> Option<u32> {
        self.lanes.as_ref()?;
        let out = |i: &usize| self.may_give(*i);
        let mut open = (0..self.slots.len()).filter(out);
        let same = open
            .clone()
            .find(|&i| self.slots[i].is_some_and(|s| s.item == stack.item));
        let Some(i) = same.or_else(|| open.find(|&i| self.slots[i].is_none())) else {
            return self.give_lanes(stack);
        };
        let count = self.slots[i].map_or(0, |s| s.count) + stack.count;
        self.slots[i] = Some(Stack {
            item: stack.item,
            count,
        });
        self.mark.touch();
        self.restock.note();
        Some(stack.count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::ItemStore;

    fn ruled() -> Chest {
        let want = |item| Lane {
            wants: Some((item, 4)),
            gives: false,
        };
        let out = Lane {
            wants: None,
            gives: true,
        };
        Chest::new(4, 64).with_lanes(Some(vec![want(1), want(1), want(2), out]))
    }

    #[test]
    fn a_pipe_fills_only_the_slots_that_want_the_item_and_spreads_evenly() {
        let mut chest = ruled();
        assert_eq!(chest.give(Stack { item: 1, count: 5 }), 5);
        let held = |c: &Chest, i: usize| c.slots()[i].map_or(0, |s| s.count);
        assert_eq!((held(&chest, 0), held(&chest, 1)), (3, 2));
        assert_eq!(chest.give(Stack { item: 1, count: 9 }), 3, "两格各装到 4");
        assert_eq!(chest.give(Stack { item: 3, count: 1 }), 0);
        assert_eq!(chest.give(Stack { item: 2, count: 1 }), 1, "别的料没被挤掉");
        assert_eq!(chest.take(8, &|_| true), None, "合成格里的料抽不走");
    }

    #[test]
    fn cargo_taken_from_the_output_can_go_back_there() {
        let mut chest = ruled();
        chest.set_slot(3, Some(Stack { item: 9, count: 2 }));
        let got = chest.take(2, &|_| true).unwrap();
        assert_eq!(chest.put_back(got), 2);
        assert_eq!(chest.slots()[3], Some(got));
    }
}
