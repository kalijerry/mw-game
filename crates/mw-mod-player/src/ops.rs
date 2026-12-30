//! 各操作对玩家状态的纯变换，并同时给出守恒账。`check` 与 `apply` 共用。

use crate::inv_ops::run_inv;
use crate::rec::res_key;
use crate::{Op, PlayerCore};
use mw_items::{Inventory, ItemData, ItemRegistry, ItemStack};
use mw_runtime::{Ledger, Place, Reason, Reject, ResKey};

mod cursor;
mod wear;
use cursor::{set_cursor, take_cursor};
use wear::{damage_armor, equip_armor, wear};
mod run_op_ops;
pub(crate) use run_op_ops::run_op;

fn resolve(reg: &ItemRegistry, key: &ResKey, count: u32) -> Result<ItemStack, Reject> {
    if count == 0 {
        return Err(Reject::Invalid("件数须为正"));
    }
    let item = reg.id(&key.item).ok_or(Reject::Missing)?;
    let data: ItemData = key.data.iter().cloned().collect();
    Ok(ItemStack {
        item,
        count,
        data: reg.intern_data(data),
    })
}

fn count_kind(inv: &Inventory, kind: &ItemStack) -> u64 {
    inv.slots()
        .iter()
        .flatten()
        .filter(|s| s.same_kind(kind))
        .map(|s| u64::from(s.count))
        .sum()
}

/// 从后往前扣除同种物品，返回尚未扣够的件数。
fn take_kind(inv: &mut Inventory, kind: &ItemStack, mut n: u32) -> u32 {
    for i in (0..inv.len()).rev() {
        if n == 0 {
            break;
        }
        if inv.get(i).is_some_and(|s| s.same_kind(kind)) {
            n -= inv.take_from(i, n).map_or(0, |s| s.count);
        }
    }
    n
}

fn give(reg: &ItemRegistry, core: &mut PlayerCore, key: &ResKey, count: u32) -> Result<(), Reject> {
    let stack = resolve(reg, key, count)?;
    let mut trial = core.active().clone();
    if let Some(rest) = trial.give(reg, stack) {
        return Err(Reject::NoSpace {
            key: key.clone(),
            short: rest.count,
        });
    }
    *core.active_mut() = trial;
    Ok(())
}

fn take(reg: &ItemRegistry, core: &mut PlayerCore, key: &ResKey, count: u32) -> Result<(), Reject> {
    let kind = resolve(reg, key, count)?;
    let p = core.active_mut();
    let have = count_kind(&p.inv, &kind) + count_kind(&p.pack, &kind);
    if have < u64::from(count) {
        return Err(Reject::Missing);
    }
    // 先扣手上那一堆，不够的再从后面的格子扣起。
    let mut left = count;
    if p.inv.get(p.selected).is_some_and(|s| s.same_kind(&kind)) {
        left -= p.inv.take_from(p.selected, left).map_or(0, |s| s.count);
    }
    let left = take_kind(&mut p.inv, &kind, left);
    take_kind(&mut p.pack, &kind, left);
    Ok(())
}

fn take_off(
    reg: &ItemRegistry,
    core: &mut PlayerCore,
    key: &ResKey,
    count: u32,
) -> Result<(), Reject> {
    let kind = resolve(reg, key, count)?;
    let off = &mut core.active_mut().off;
    if count_kind(off, &kind) < u64::from(count) {
        return Err(Reject::Missing);
    }
    take_kind(off, &kind, count);
    Ok(())
}

fn take_slot(
    reg: &ItemRegistry,
    core: &mut PlayerCore,
    slot: u16,
    key: &ResKey,
    count: u32,
) -> Result<(), Reject> {
    let kind = resolve(reg, key, count)?;
    let inv = &mut core.active_mut().inv;
    let i = usize::from(slot);
    if i >= inv.len() {
        return Err(Reject::Invalid("槽位越界"));
    }
    match inv.get(i) {
        Some(s) if s.same_kind(&kind) && s.count >= count => {}
        _ => return Err(Reject::Missing),
    }
    inv.take_from(i, count);
    Ok(())
}

/// 见 [`Op::SwapOne`]。
fn swap_one(
    reg: &ItemRegistry,
    core: &mut PlayerCore,
    slot: u16,
    from: &ResKey,
    to: &ResKey,
) -> Result<(), Reject> {
    let i = usize::from(slot);
    let single = core.active().inv.get(i).is_some_and(|s| s.count == 1);
    take_slot(reg, core, slot, from, 1)?;
    if single {
        let new = resolve(reg, to, 1)?;
        core.active_mut().inv.set(i, Some(new));
        Ok(())
    } else {
        give(reg, core, to, 1)
    }
}
