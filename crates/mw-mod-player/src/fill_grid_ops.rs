//! 玩家域原子配方填料执行器：在 `PlayerCore` 内原子执行 `inv` + `pack` + `off` + `grid`
//! 之间的 `FillPlan`，不依赖 `cursor` 是否为空；若本次事务包含容器取料（`incoming`），
//! 为对应入账记 `Place::Inventory(player) +n`，由容器域的 `-n` 行严格对冲。

use crate::PlayerCore;
use mw_items::fill_plan::{
    plan_fill, ContainerSnap, FillError, FillMode, FillSnapshot, FillSource,
};
use mw_items::player::GRID_SLOTS;
use mw_items::{ItemRegistry, ItemStack, RecipeRegistry};
use mw_runtime::{Ledger, Place, Reject, ResKey};
use std::collections::BTreeMap;

/// 容器入料在虚拟快照中使用的占位坐标（仅用于与玩家随身来源区分）。
const VIRTUAL_BOX: [mw_runtime::Coord; 3] = [0, 0, 0];

fn build_incoming_box(
    reg: &ItemRegistry,
    incoming: &[(ResKey, u32)],
) -> Result<(Vec<ContainerSnap>, BTreeMap<u32, u32>), Reject> {
    if incoming.is_empty() {
        return Ok((Vec::new(), BTreeMap::new()));
    }
    let mut slots = Vec::new();
    let mut expect = BTreeMap::new();
    for (key, count) in incoming {
        if *count == 0 || !key.data.is_empty() {
            return Err(Reject::Invalid("填料容器入料无效"));
        }
        let item = reg.id(&key.item).ok_or(Reject::Missing)?;
        *expect.entry(item.0).or_insert(0u32) = expect
            .get(&item.0)
            .copied()
            .unwrap_or(0)
            .checked_add(*count)
            .ok_or(Reject::Invalid("填料件数溢出"))?;
        let cap = reg.max_stack(item).max(1);
        let mut left = *count;
        while left > 0 {
            let chunk = left.min(cap);
            slots.push(Some(ItemStack::new(item, chunk)));
            left -= chunk;
        }
    }
    Ok((
        vec![ContainerSnap {
            pos: VIRTUAL_BOX,
            slots,
        }],
        expect,
    ))
}

fn map_error(err: FillError) -> Reject {
    match err {
        FillError::UnsupportedRecipe => Reject::Invalid("非合成格配方或合成格尺寸无效"),
        FillError::NeedsWorkbench => Reject::Invalid("该配方需要工作台"),
        FillError::MissingIngredients { .. } => Reject::Invalid("配方原料不足"),
        FillError::InventoryFull { .. } => Reject::Invalid("背包已满，无法归还合成格物品"),
    }
}

pub(crate) fn run(
    (reg, recipes): (&ItemRegistry, &RecipeRegistry),
    core: &mut PlayerCore,
    player: u64,
    recipe_id: &str,
    (dim, mode): (u8, FillMode),
    incoming: &[(ResKey, u32)],
) -> Result<Ledger, Reject> {
    let recipe = recipes.get(recipe_id).ok_or(Reject::Missing)?;
    let (boxes, expected_in) = build_incoming_box(reg, incoming)?;
    let p = core.active_mut();
    let snap = FillSnapshot::from_player(p, &boxes);
    let plan = plan_fill(reg, &snap, recipe, dim, mode).map_err(map_error)?;
    // 校验所有来自容器的入料恰好全部进入本次合成格计划，防止凭空残留或错扣。
    let mut used_in: BTreeMap<u32, u32> = BTreeMap::new();
    for pull in &plan.pulls {
        if matches!(pull.source, FillSource::Container(_)) {
            *used_in.entry(pull.stack.item.0).or_insert(0) += pull.stack.count;
        }
    }
    if used_in != expected_in {
        return Err(Reject::Conflict);
    }
    // 先按计划扣除玩家随身来源（腾空源槽位供原位交换）。
    for pull in &plan.pulls {
        let taken = match pull.source {
            FillSource::PlayerMain | FillSource::PlayerHotbar => {
                p.inv.take_from(pull.slot, pull.stack.count)
            }
            FillSource::PlayerPack => p.pack.take_from(pull.slot, pull.stack.count),
            FillSource::PlayerOffhand => p.off.take_from(pull.slot, pull.stack.count),
            FillSource::Container(_) => Some(pull.stack),
            FillSource::Grid => return Err(Reject::Conflict),
        };
        if taken != Some(pull.stack) {
            return Err(Reject::Conflict);
        }
    }
    // 再将合成格无关/多余物品安全归还或原位交换入主包/快捷栏/行囊。
    for ret in &plan.returns {
        let inv = match ret.dest {
            FillSource::PlayerMain | FillSource::PlayerHotbar => &mut p.inv,
            FillSource::PlayerPack => &mut p.pack,
            _ => return Err(Reject::Conflict),
        };
        let next = match inv.get(ret.dest_slot) {
            Some(cur) if cur.same_kind(&ret.stack) => {
                let sum = cur.count + ret.stack.count;
                if sum > reg.max_stack(cur.item).max(1) {
                    return Err(Reject::Conflict);
                }
                cur.with_count(sum)
            }
            None => ret.stack,
            Some(_) => return Err(Reject::Conflict),
        };
        inv.set(ret.dest_slot, Some(next));
    }
    // 写入目标合成格，全程不触碰 cursor。
    for (i, stack) in plan.target_grid.iter().enumerate().take(GRID_SLOTS) {
        p.grid.set(i, *stack);
    }
    let mut ledger = Ledger::default();
    for (key, count) in incoming {
        ledger.push(key.clone(), Place::Inventory(player), i64::from(*count));
    }
    Ok(ledger)
}
