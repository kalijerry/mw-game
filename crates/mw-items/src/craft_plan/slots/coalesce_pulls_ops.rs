//! 从 `slots` 拆出：`coalesce_pulls`、`count_empty`、`plain_indices` 等。

use super::*;

pub(crate) fn coalesce_pulls(pulls: Vec<FillPull>) -> Vec<FillPull> {
    let mut merged: Vec<FillPull> = Vec::new();
    for p in pulls {
        if let Some(prev) = merged
            .iter_mut()
            .find(|m| m.source == p.source && m.slot == p.slot && m.stack.same_kind(&p.stack))
        {
            prev.stack.count = prev.stack.count.saturating_add(p.stack.count);
        } else {
            merged.push(p);
        }
    }
    merged
}

pub(super) fn count_empty(slots: &[Option<ItemStack>]) -> usize {
    slots.iter().filter(|s| s.is_none()).count()
}

pub(super) fn plain_indices(
    slots: &[Option<ItemStack>],
    range: std::ops::Range<usize>,
    item: ItemId,
) -> Vec<(u32, usize)> {
    range
        .filter_map(|i| {
            slots[i]
                .filter(|s| matches_plain(*s, item))
                .map(|s| (s.count, i))
        })
        .collect()
}

pub(super) fn take_from_range(
    slots: &mut [Option<ItemStack>],
    range: std::ops::Range<usize>,
    item: ItemId,
    need: &mut u32,
) {
    if *need == 0 {
        return;
    }
    let mut idxs = plain_indices(slots, range, item);
    idxs.sort_unstable();
    for (_, i) in idxs {
        if *need == 0 {
            break;
        }
        let Some(s) = slots[i] else { continue };
        let take = s.count.min(*need);
        slots[i] = (s.count > take).then(|| s.with_count(s.count - take));
        *need -= take;
    }
}

pub(super) fn merge_into(slots: &mut [Option<ItemStack>], item: ItemId, cap: u32, count: &mut u32) {
    for slot in slots.iter_mut() {
        if *count == 0 {
            return;
        }
        if let Some(s) = slot
            .as_mut()
            .filter(|s| matches_plain(**s, item) && s.count < cap)
        {
            let add = (cap - s.count).min(*count);
            s.count += add;
            *count -= add;
        }
    }
}

pub(super) fn fill_empty(slots: &mut [Option<ItemStack>], item: ItemId, cap: u32, count: &mut u32) {
    for slot in slots.iter_mut() {
        if *count == 0 {
            return;
        }
        if slot.is_none() {
            let chunk = (*count).min(cap);
            *slot = Some(ItemStack::new(item, chunk));
            *count -= chunk;
        }
    }
}
