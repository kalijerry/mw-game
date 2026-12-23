//! 槽位级虚拟缓冲与工具耐久模拟原语（供 `preflight` 与 `chunk` 共用）。

use std::collections::BTreeMap;

use super::tool_sim::{damage_any_tool, stack_durability};
use crate::fill_plan::{matches_plain, ContainerSnap, FillPull, FillSnapshot, FillSource};
use crate::item::{ItemId, ItemRegistry, ItemStack};
use crate::player::HOTBAR;

#[derive(Clone)]
pub(crate) struct SimState {
    pub inv: Vec<Option<ItemStack>>,
    pub pack: Vec<Option<ItemStack>>,
    pub off: Vec<Option<ItemStack>>,
    pub grid: Vec<Option<ItemStack>>,
    pub containers: Vec<ContainerSnap>,
    pub overflow: Vec<ItemStack>,
    pub container_pulls: Vec<FillPull>,
    pub raw_consumed: BTreeMap<String, u32>,
    pub remainders: BTreeMap<String, u32>,
    pub tool_wear: BTreeMap<String, u32>,
    pub initial_free: usize,
    pub peak_slots_needed: usize,
}

impl SimState {
    pub(crate) fn from_snapshot(snap: &FillSnapshot<'_>) -> Self {
        let inv = snap.inv.slots().to_vec();
        let pack = snap.pack.slots().to_vec();
        let initial_free = count_empty(&inv) + count_empty(&pack);
        Self {
            inv,
            pack,
            off: snap.off.slots().to_vec(),
            grid: snap.grid.slots().to_vec(),
            containers: snap.containers.to_vec(),
            overflow: Vec::new(),
            container_pulls: Vec::new(),
            raw_consumed: BTreeMap::new(),
            remainders: BTreeMap::new(),
            tool_wear: BTreeMap::new(),
            initial_free,
            peak_slots_needed: 0,
        }
    }

    pub(crate) fn free_now(&self) -> usize {
        count_empty(&self.inv) + count_empty(&self.pack)
    }

    pub(crate) fn update_peak(&mut self) {
        let used = self
            .initial_free
            .saturating_sub(self.free_now())
            .saturating_add(self.overflow.len());
        self.peak_slots_needed = self.peak_slots_needed.max(used);
    }

    pub(crate) fn has_item(&self, item: ItemId) -> bool {
        let any_in =
            |s: &[Option<ItemStack>]| s.iter().flatten().any(|x| x.item == item && x.count > 0);
        any_in(&self.inv)
            || any_in(&self.pack)
            || any_in(&self.off)
            || any_in(&self.grid)
            || self.overflow.iter().any(|x| x.item == item && x.count > 0)
            || self.containers.iter().any(|c| any_in(&c.slots))
    }

    pub(crate) fn count_plain(&self, item: ItemId) -> u32 {
        let sum = |slots: &[Option<ItemStack>]| -> u32 {
            slots
                .iter()
                .flatten()
                .filter(|s| matches_plain(**s, item))
                .fold(0u32, |acc, s| acc.saturating_add(s.count))
        };
        let mut total = sum(&self.inv)
            .saturating_add(sum(&self.pack))
            .saturating_add(sum(&self.off))
            .saturating_add(sum(&self.grid));
        for s in &self.overflow {
            if matches_plain(*s, item) {
                total = total.saturating_add(s.count);
            }
        }
        for c in &self.containers {
            total = total.saturating_add(sum(&c.slots));
        }
        total
    }

    pub(crate) fn take_plain(&mut self, item: ItemId, mut need: u32) -> bool {
        if self.count_plain(item) < need {
            return false;
        }
        let mut i = 0;
        while need > 0 && i < self.overflow.len() {
            if matches_plain(self.overflow[i], item) {
                let take = self.overflow[i].count.min(need);
                self.overflow[i].count -= take;
                need -= take;
                if self.overflow[i].count == 0 {
                    self.overflow.remove(i);
                    continue;
                }
            }
            i += 1;
        }
        let (inv_len, pack_len, off_len, grid_len) = (
            self.inv.len(),
            self.pack.len(),
            self.off.len(),
            self.grid.len(),
        );
        let hot = HOTBAR.min(inv_len);
        take_from_range(&mut self.inv, hot..inv_len, item, &mut need);
        take_from_range(&mut self.inv, 0..hot, item, &mut need);
        take_from_range(&mut self.pack, 0..pack_len, item, &mut need);
        take_from_range(&mut self.off, 0..off_len, item, &mut need);
        take_from_range(&mut self.grid, 0..grid_len, item, &mut need);
        for c in &mut self.containers {
            if need == 0 {
                break;
            }
            let mut idxs = plain_indices(&c.slots, 0..c.slots.len(), item);
            idxs.sort_unstable();
            for (_, idx) in idxs {
                if need == 0 {
                    break;
                }
                let Some(stack) = c.slots[idx] else { continue };
                let take = stack.count.min(need);
                self.container_pulls.push(FillPull {
                    source: FillSource::Container(c.pos),
                    slot: idx,
                    stack: stack.with_count(take),
                });
                c.slots[idx] = (stack.count > take).then(|| stack.with_count(stack.count - take));
                need -= take;
            }
        }
        need == 0
    }

    pub(crate) fn deposit_plain(&mut self, reg: &ItemRegistry, item: ItemId, mut count: u32) {
        if count == 0 {
            return;
        }
        let cap = reg.max_stack(item).max(1);
        merge_into(&mut self.inv, item, cap, &mut count);
        merge_into(&mut self.pack, item, cap, &mut count);
        fill_empty(&mut self.inv, item, cap, &mut count);
        fill_empty(&mut self.pack, item, cap, &mut count);
        for s in &mut self.overflow {
            if count == 0 {
                break;
            }
            if matches_plain(*s, item) && s.count < cap {
                let add = (cap - s.count).min(count);
                s.count += add;
                count -= add;
            }
        }
        while count > 0 {
            let chunk = count.min(cap);
            self.overflow.push(ItemStack::new(item, chunk));
            count -= chunk;
        }
    }

    pub(crate) fn tool_durability_have(&self, reg: &ItemRegistry, item: ItemId) -> u32 {
        let sum = |slots: &[Option<ItemStack>]| -> u32 {
            slots
                .iter()
                .flatten()
                .filter(|s| s.item == item)
                .fold(0u32, |acc, s| {
                    acc.saturating_add(stack_durability(reg, *s).saturating_mul(s.count))
                })
        };
        sum(&self.inv)
            .saturating_add(sum(&self.pack))
            .saturating_add(sum(&self.off))
            .saturating_add(sum(&self.grid))
    }

    pub(crate) fn apply_tool_wear(&mut self, reg: &ItemRegistry, item: ItemId, mut wear: u32) {
        for slots in [&mut self.inv, &mut self.pack, &mut self.off, &mut self.grid] {
            for slot in slots.iter_mut() {
                if wear == 0 {
                    return;
                }
                let Some(stack) = *slot else { continue };
                if stack.item != item {
                    continue;
                }
                let rem = stack_durability(reg, stack);
                if rem == 0 {
                    continue;
                }
                let take = rem.min(wear);
                *slot = damage_any_tool(reg, stack, take);
                wear -= take;
            }
        }
    }
}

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

fn count_empty(slots: &[Option<ItemStack>]) -> usize {
    slots.iter().filter(|s| s.is_none()).count()
}

fn plain_indices(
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

fn take_from_range(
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

fn merge_into(slots: &mut [Option<ItemStack>], item: ItemId, cap: u32, count: &mut u32) {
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

fn fill_empty(slots: &mut [Option<ItemStack>], item: ItemId, cap: u32, count: &mut u32) {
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
