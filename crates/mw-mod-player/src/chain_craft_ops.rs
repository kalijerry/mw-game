//! 玩家域原子连锁合成执行器：在 `PlayerCore` 内原子执行 `Op::ChainCraft`，
//! 复核 `SpacePreflight`、工具耐久与跨容器入料对冲，产出严格守恒的 `Burn(Consume)`/`Mint(Spawn)` 账。

use crate::rec::res_key;
use crate::PlayerCore;
use mw_items::bom::BomRules;
use mw_items::craft_plan::{simulate_chain_spec, ChainCraftSpec, PreflightError};
use mw_items::fill_plan::{ContainerSnap, FillSnapshot, FillSource};
use mw_items::{Inventory, ItemRegistry, ItemStack, RecipeRegistry};
use mw_runtime::{Ledger, Place, Reason, Reject, ResKey};
use std::collections::{BTreeMap, BTreeSet};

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
            return Err(Reject::Invalid("连锁合成容器入料无效"));
        }
        let item = reg.id(&key.item).ok_or(Reject::Missing)?;
        *expect.entry(item.0).or_insert(0u32) = expect
            .get(&item.0)
            .copied()
            .unwrap_or(0)
            .checked_add(*count)
            .ok_or(Reject::Invalid("连锁合成入料件数溢出"))?;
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

fn map_error(err: PreflightError) -> Reject {
    match err {
        PreflightError::EmptyPlan => Reject::Invalid("连锁合成步骤为空"),
        PreflightError::UnknownRecipe { .. } => Reject::Invalid("连锁合成配方无效"),
        PreflightError::TooManySteps { .. } => Reject::Invalid("连锁合成步数超过上限"),
        PreflightError::TooManyRuns { .. } => Reject::Invalid("连锁合成总次数超过上限"),
        PreflightError::TooManyContainers { .. } => Reject::Invalid("候选容器过多"),
        PreflightError::NeedsWorkbench { .. } => Reject::Invalid("该配方需要工作台"),
        PreflightError::UnsupportedStation { .. } => Reject::Invalid("不支持的合成工位"),
        PreflightError::MissingMaterial { .. } => Reject::Invalid("连锁合成原料不足"),
        PreflightError::MissingCatalyst { .. } => Reject::Invalid("缺少连锁合成催化剂"),
        PreflightError::InsufficientDurability { .. } => Reject::Invalid("工具耐久不足"),
        PreflightError::InsufficientSpace { .. } => Reject::Invalid("背包空位不足"),
    }
}

fn tally_inv(reg: &ItemRegistry, inv: &Inventory, out: &mut BTreeMap<ResKey, i64>) {
    for stack in inv.slots().iter().flatten().copied() {
        let key = res_key(reg, stack);
        *out.entry(key).or_insert(0) += i64::from(stack.count);
    }
}

fn write_slots(inv: &mut Inventory, slots: &[Option<ItemStack>]) {
    for (i, &s) in slots.iter().enumerate().take(inv.len()) {
        inv.set(i, s);
    }
}

pub(crate) fn run(
    (reg, recipes): (&ItemRegistry, &RecipeRegistry),
    core: &mut PlayerCore,
    player: u64,
    spec: &ChainCraftSpec,
    incoming: &[(ResKey, u32)],
) -> Result<Ledger, Reject> {
    let (boxes, expected_in) = build_incoming_box(reg, incoming)?;
    let p = core.active_mut();
    let snap = FillSnapshot::from_player(p, &boxes);
    let sim =
        simulate_chain_spec(reg, recipes, &snap, spec, &BomRules::default()).map_err(map_error)?;
    // 校验所有来自容器的入料恰好全部进入本次连锁合成，防止残留或错扣。
    let mut used_in: BTreeMap<u32, u32> = BTreeMap::new();
    for pull in &sim.container_pulls {
        if matches!(pull.source, FillSource::Container(_)) {
            *used_in.entry(pull.stack.item.0).or_insert(0) += pull.stack.count;
        }
    }
    if used_in != expected_in {
        return Err(Reject::Conflict);
    }
    // 统计执行前玩家域（含跨容器入料）与执行后玩家域的严格净差，确保账本 100% 守恒。
    let mut before = BTreeMap::new();
    tally_inv(reg, &p.inv, &mut before);
    tally_inv(reg, &p.pack, &mut before);
    tally_inv(reg, &p.off, &mut before);
    tally_inv(reg, &p.grid, &mut before);
    for (key, count) in incoming {
        *before.entry(key.clone()).or_insert(0) += i64::from(*count);
    }

    write_slots(&mut p.inv, &sim.inv);
    write_slots(&mut p.pack, &sim.pack);
    write_slots(&mut p.off, &sim.off);
    write_slots(&mut p.grid, &sim.grid);

    let mut after = BTreeMap::new();
    tally_inv(reg, &p.inv, &mut after);
    tally_inv(reg, &p.pack, &mut after);
    tally_inv(reg, &p.off, &mut after);
    tally_inv(reg, &p.grid, &mut after);

    let mut ledger = Ledger::default();
    for (key, count) in incoming {
        ledger.push(key.clone(), Place::Inventory(player), i64::from(*count));
    }
    let keys: BTreeSet<ResKey> = before.keys().chain(after.keys()).cloned().collect();
    for key in keys {
        let b = before.get(&key).copied().unwrap_or(0);
        let a = after.get(&key).copied().unwrap_or(0);
        let diff = a - b;
        if diff < 0 {
            let burned = -diff;
            ledger.push(key.clone(), Place::Inventory(player), -burned);
            ledger.push(key, Place::Burn(Reason::Consume), burned);
        } else if diff > 0 {
            ledger.push(key.clone(), Place::Mint(Reason::Spawn), -diff);
            ledger.push(key, Place::Inventory(player), diff);
        }
    }
    Ok(ledger)
}
