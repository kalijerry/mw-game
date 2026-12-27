//! 填料批次目标与缺口槽位计算：支持 1×、最大批量、补齐与部分填料。

use std::collections::BTreeMap;

use super::{matches, FillError, FillMode, SlotDeficit};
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
    // 合成手具每格只放一把、可反复用，不限制批数；只要求每格都有。
    let have = |item: &ItemId| avail.get(item).copied().unwrap_or(0);
    let (tools, goods): (Vec<_>, Vec<_>) = per_batch
        .iter()
        .partition(|(&item, _)| reg.is_grid_tool(item));
    if tools.iter().any(|(item, &need)| have(item) < need) {
        return 0;
    }
    let cap = goods
        .iter()
        .map(|(&item, _)| reg.max_stack(item).max(1))
        .min()
        .unwrap_or(1);
    goods
        .iter()
        .map(|(item, &need)| (have(item) / need).min(cap))
        .min()
        .unwrap_or(1)
}

fn build_deficits(
    reg: &ItemRegistry,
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
            .saturating_mul(per_cell(reg, item, batches));
        let cur = rem.entry(item).or_insert(0);
        let want = per_cell(reg, item, batches);
        if *cur >= want {
            *cur -= want;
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

/// 做 `batches` 批时这一格该放几件：手具固定一件。
fn per_cell(reg: &ItemRegistry, item: ItemId, batches: u32) -> u32 {
    if reg.is_grid_tool(item) {
        batches.min(1)
    } else {
        batches
    }
}

pub(super) fn select_targets(
    reg: &ItemRegistry,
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
            deficits: build_deficits(reg, cells, per_batch, avail, 1),
        });
    }
    let n = match mode {
        FillMode::Once => {
            let cur = existing_full_batches(reg, grid, cells);
            if cur >= 1 && cur < max_n {
                cur + 1
            } else {
                1
            }
        }
        FillMode::MaxBatch => max_n,
        FillMode::TopUpMissing => cells
            .iter()
            .filter(|&&(_, item)| !reg.is_grid_tool(item))
            .filter_map(|&(gs, item)| {
                grid.get(gs)
                    .filter(|s| matches(reg, *s, item))
                    .map(|s| s.count)
            })
            .max()
            .unwrap_or(1)
            .max(1)
            .min(max_n),
        FillMode::Partial => unreachable!(),
    };
    let slots = cells
        .iter()
        .map(|&(gs, item)| (gs, item, per_cell(reg, item, n)))
        .collect();
    Ok(Targets {
        batches: n,
        slots,
        deficits: Vec::new(),
    })
}

fn existing_full_batches(reg: &ItemRegistry, grid: &Inventory, cells: &[(usize, ItemId)]) -> u32 {
    for g in 0..grid.len().min(GRID_SLOTS) {
        if !cells.iter().any(|&(gs, _)| gs == g) && grid.get(g).is_some() {
            return 0;
        }
    }
    cells
        .iter()
        .filter(|&&(_, item)| !reg.is_grid_tool(item))
        .map(|&(gs, item)| {
            grid.get(gs)
                .filter(|s| matches(reg, *s, item))
                .map_or(0, |s| s.count)
        })
        .min()
        .unwrap_or(0)
}
