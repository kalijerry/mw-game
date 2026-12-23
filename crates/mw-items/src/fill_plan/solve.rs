//! 原子配方填料的核心求解步骤：小堆优先取料、原位复用与计划装配。

use std::collections::BTreeMap;

use mw_coord::Coord;

use super::returns::{plan_returns, pull_range};
use super::targets::{compute_max_batches, per_batch_need, select_targets, Targets};
use super::{
    available_counts, recipe_layout, FillError, FillMode, FillPlan, FillSlotPlan, FillSnapshot,
    FillSource,
};
use crate::inventory::Inventory;
use crate::item::{ItemId, ItemRegistry, ItemStack};
use crate::player::{GRID_SLOTS, HOTBAR};
use crate::recipe::Recipe;

fn validate_layout(recipe: &Recipe, dim: u8) -> Result<Vec<(usize, ItemId)>, FillError> {
    if !recipe.is_grid() || !(2..=3).contains(&dim) {
        return Err(FillError::UnsupportedRecipe);
    }
    recipe_layout(recipe, usize::from(dim)).ok_or(FillError::NeedsWorkbench)
}

pub(super) fn max_batches_inner(
    reg: &ItemRegistry,
    snapshot: &FillSnapshot<'_>,
    recipe: &Recipe,
    dim: u8,
) -> Result<u32, FillError> {
    let cells = validate_layout(recipe, dim)?;
    let per_batch = per_batch_need(&cells);
    let avail = available_counts(snapshot);
    Ok(compute_max_batches(reg, &per_batch, &avail))
}

/// 纯规划函数：同时供客户端 UI 预览与服务端权威执行复用。
pub fn plan_fill(
    reg: &ItemRegistry,
    snapshot: &FillSnapshot<'_>,
    recipe: &Recipe,
    dim: u8,
    mode: FillMode,
) -> Result<FillPlan, FillError> {
    let cells = validate_layout(recipe, dim)?;
    let per_batch = per_batch_need(&cells);
    let avail = available_counts(snapshot);
    let max_n = compute_max_batches(reg, &per_batch, &avail);
    let Targets {
        batches,
        slots: slot_targets,
        deficits,
    } = select_targets(snapshot.grid, &cells, &per_batch, &avail, max_n, mode)?;
    let mut total_need: BTreeMap<ItemId, u32> = BTreeMap::new();
    for &(_, item, cnt) in &slot_targets {
        if cnt > 0 {
            *total_need.entry(item).or_insert(0) += cnt;
        }
    }
    let (kept, to_return) = partition_grid(snapshot.grid, &total_need);
    let mut inv_slots = snapshot.inv.slots().to_vec();
    let mut pack_slots = snapshot.pack.slots().to_vec();
    let mut off_slots = snapshot.off.slots().to_vec();
    let mut box_slots: Vec<([Coord; 3], Vec<Option<ItemStack>>)> = snapshot
        .containers
        .iter()
        .map(|c| (c.pos, c.slots.clone()))
        .collect();
    let (inv_len, pack_len, off_len) = (inv_slots.len(), pack_slots.len(), off_slots.len());
    let split = HOTBAR.min(inv_len);
    let mut pulls = Vec::new();
    for (&item, &need) in &total_need {
        let mut rem = need.saturating_sub(kept.get(&item).copied().unwrap_or(0));
        pull_range(
            &mut inv_slots,
            split..inv_len,
            FillSource::PlayerMain,
            item,
            &mut rem,
            &mut pulls,
        );
        pull_range(
            &mut inv_slots,
            0..split,
            FillSource::PlayerHotbar,
            item,
            &mut rem,
            &mut pulls,
        );
        pull_range(
            &mut pack_slots,
            0..pack_len,
            FillSource::PlayerPack,
            item,
            &mut rem,
            &mut pulls,
        );
        pull_range(
            &mut off_slots,
            0..off_len,
            FillSource::PlayerOffhand,
            item,
            &mut rem,
            &mut pulls,
        );
        for (pos, slots) in &mut box_slots {
            let len = slots.len();
            pull_range(
                slots,
                0..len,
                FillSource::Container(*pos),
                item,
                &mut rem,
                &mut pulls,
            );
        }
        debug_assert_eq!(rem, 0, "plan_fill supply mismatch");
    }
    let returns = plan_returns(reg, &mut inv_slots, &mut pack_slots, &to_return)?;
    let mut target_grid = [None; GRID_SLOTS];
    let mut slots = Vec::new();
    for (grid_slot, item, count) in slot_targets {
        if count > 0 {
            target_grid[grid_slot] = Some(ItemStack::new(item, count));
            slots.push(FillSlotPlan {
                grid_slot,
                item,
                data: None,
                count,
            });
        }
    }
    Ok(FillPlan {
        recipe_id: recipe.id.clone(),
        dim,
        mode,
        batches,
        slots,
        pulls,
        returns,
        deficits,
        target_grid,
    })
}

fn partition_grid(
    grid: &Inventory,
    total_need: &BTreeMap<ItemId, u32>,
) -> (BTreeMap<ItemId, u32>, Vec<(usize, ItemStack)>) {
    let mut kept: BTreeMap<ItemId, u32> = BTreeMap::new();
    let mut to_return = Vec::new();
    for g in 0..grid.len().min(GRID_SLOTS) {
        let Some(stack) = grid.get(g) else { continue };
        let want = total_need.get(&stack.item).copied().unwrap_or(0);
        let have = kept.get(&stack.item).copied().unwrap_or(0);
        if stack.data.is_none() && have < want {
            let take = stack.count.min(want - have);
            *kept.entry(stack.item).or_insert(0) += take;
            if stack.count > take {
                to_return.push((g, stack.with_count(stack.count - take)));
            }
        } else {
            to_return.push((g, stack));
        }
    }
    (kept, to_return)
}
