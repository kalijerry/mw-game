//! 填料批次目标与缺口槽位计算：支持 1×、最大批量、补齐与部分填料。

use std::collections::BTreeMap;

use super::{matches_plain, FillError, FillMode, SlotDeficit};
use crate::inventory::Inventory;
use crate::item::{ItemId, ItemRegistry};
use crate::player::GRID_SLOTS;

pub(super) struct Targets {
    pub batches: u32,
    pub slots: Vec<(usize, ItemId, u32)>,
    pub deficits: Vec<SlotDeficit>,
}

pub(super) fn per_batch_need(cells: &[(usize, ItemId)]) -> BTreeMap<ItemId, u32> {
    let mut out = BTreeMap::new();
    for &(_, item) in cells {
        *out.entry(item).or_insert(0) += 1;
    }
    out
}

pub(super) fn compute_max_batches(
    reg: &ItemRegistry,
    per_batch: &BTreeMap<ItemId, u32>,
    avail: &BTreeMap<ItemId, u32>,
) -> u32 {
    if per_batch.is_empty() {
        return 0;
    }
    let cap = per_batch
        .keys()
        .map(|&item| reg.max_stack(item).max(1))
        .min()
        .unwrap_or(1);
    per_batch
        .iter()
        .map(|(&item, &need)| (avail.get(&item).copied().unwrap_or(0) / need).min(cap))
        .min()
        .unwrap_or(0)
}

fn build_deficits(
    cells: &[(usize, ItemId)],
    per_batch: &BTreeMap<ItemId, u32>,
    avail: &BTreeMap<ItemId, u32>,
    batches: u32,
) -> Vec<SlotDeficit> {
    let mut out = Vec::new();
    let mut rem = avail.clone();
    for &(gs, item) in cells {
        let have = avail.get(&item).copied().unwrap_or(0);
        let need = per_batch
            .get(&item)
            .copied()
            .unwrap_or(1)
            .saturating_mul(batches);
        let cur = rem.entry(item).or_insert(0);
        if *cur >= batches {
            *cur -= batches;
        } else {
            *cur = 0;
            out.push(SlotDeficit {
                grid_slot: gs,
                item,
                have,
                need,
            });
        }
    }
    out
}

pub(super) fn select_targets(
    grid: &Inventory,
    cells: &[(usize, ItemId)],
    per_batch: &BTreeMap<ItemId, u32>,
    avail: &BTreeMap<ItemId, u32>,
    max_n: u32,
    mode: FillMode,
) -> Result<Targets, FillError> {
    if mode == FillMode::Partial {
        let mut rem = avail.clone();
        let (mut slots, mut deficits, mut any) =
            (Vec::with_capacity(cells.len()), Vec::new(), false);
        for &(gs, item) in cells {
            let left = rem.entry(item).or_insert(0);
            if *left > 0 {
                *left -= 1;
                any = true;
                slots.push((gs, item, 1));
            } else {
                slots.push((gs, item, 0));
                deficits.push(SlotDeficit {
                    grid_slot: gs,
                    item,
                    have: avail.get(&item).copied().unwrap_or(0),
                    need: per_batch.get(&item).copied().unwrap_or(1),
                });
            }
        }
        if !any {
            return Err(FillError::MissingIngredients { deficits });
        }
        return Ok(Targets {
            batches: u32::from(deficits.is_empty()),
            slots,
            deficits,
        });
    }
    if max_n == 0 {
        return Err(FillError::MissingIngredients {
            deficits: build_deficits(cells, per_batch, avail, 1),
        });
    }
    let n = match mode {
        FillMode::Once => {
            let cur = existing_full_batches(grid, cells);
            if cur >= 1 && cur < max_n {
                cur + 1
            } else {
                1
            }
        }
        FillMode::MaxBatch => max_n,
        FillMode::TopUpMissing => cells
            .iter()
            .filter_map(|&(gs, item)| {
                grid.get(gs)
                    .filter(|s| matches_plain(*s, item))
                    .map(|s| s.count)
            })
            .max()
            .unwrap_or(1)
            .max(1)
            .min(max_n),
        FillMode::Partial => unreachable!(),
    };
    let slots = cells.iter().map(|&(gs, item)| (gs, item, n)).collect();
    Ok(Targets {
        batches: n,
        slots,
        deficits: Vec::new(),
    })
}

fn existing_full_batches(grid: &Inventory, cells: &[(usize, ItemId)]) -> u32 {
    for g in 0..grid.len().min(GRID_SLOTS) {
        if !cells.iter().any(|&(gs, _)| gs == g) && grid.get(g).is_some() {
            return 0;
        }
    }
    cells
        .iter()
        .map(|&(gs, item)| {
            grid.get(gs)
                .filter(|s| matches_plain(*s, item))
                .map_or(0, |s| s.count)
        })
        .min()
        .unwrap_or(0)
}
