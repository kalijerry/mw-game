//! 工具与在身护甲的耐久磨损及护甲穿戴操作，以及对应守恒账。

use super::resolve;
use crate::rec::res_key;
use crate::PlayerCore;
use mw_items::{ItemRegistry, ARMOR_KINDS};
use mw_runtime::{Ledger, Place, Reason, Reject, ResKey};

/// 将一件护甲穿戴到空着的对应护甲槽；槽位已占用或物品不是护甲时拒绝。
pub(super) fn equip_armor(
    reg: &ItemRegistry,
    core: &mut PlayerCore,
    player: u64,
    key: &ResKey,
) -> Result<Ledger, Reject> {
    let stack = resolve(reg, key, 1)?;
    let spec = reg
        .get(stack.item)
        .armor
        .ok_or(Reject::Invalid("不是护甲"))?;
    let slot = ARMOR_KINDS
        .iter()
        .position(|&k| k == spec.slot)
        .ok_or(Reject::Invalid("护甲槽位无效"))?;
    let p = core.active_mut();
    if p.armor.get(slot).is_some() {
        return Err(Reject::Conflict);
    }
    p.armor.set(slot, Some(stack));
    let mut l = Ledger::default();
    l.push(key.clone(), Place::Mint(Reason::Spawn), -1);
    l.push(key.clone(), Place::Inventory(player), 1);
    Ok(l)
}

/// 对手持工具扣除 `amount` 点耐久，耗尽则移除。
pub(super) fn wear(
    reg: &ItemRegistry,
    core: &mut PlayerCore,
    player: u64,
    amount: u32,
) -> Result<Ledger, Reject> {
    let p = core.active_mut();
    let held = p.held().ok_or(Reject::Missing)?;
    if reg.tool_durability(held).is_none() || amount == 0 {
        return Err(Reject::Invalid("手持物不是工具或磨损为零"));
    }
    let n = i64::from(held.count);
    let old = res_key(reg, held);
    let mut l = Ledger::default();
    l.push(old.clone(), Place::Inventory(player), -n);
    l.push(old, Place::Burn(Reason::ToolWear), n);
    let sel = p.selected;
    match reg.damage_tool(held, amount) {
        Some(new) => {
            let key = res_key(reg, new);
            l.push(key.clone(), Place::Mint(Reason::ToolWear), -n);
            l.push(key, Place::Inventory(player), n);
            p.inv.set(sel, Some(new));
        }
        None => p.inv.set(sel, None),
    }
    Ok(l)
}

/// 对所有在身护甲按一次受击原始伤害扣除耐久，耗尽则损坏移除。
pub(super) fn damage_armor(
    reg: &ItemRegistry,
    core: &mut PlayerCore,
    player: u64,
    raw_damage: u32,
) -> Ledger {
    let p = core.active_mut();
    let wear = p.armor_hit_wear(reg, raw_damage);
    let mut l = Ledger::default();
    if wear == 0 {
        return l;
    }
    for slot in 0..p.armor.len() {
        let Some(stack) = p.armor.get(slot) else {
            continue;
        };
        if reg.get(stack.item).armor.is_none() {
            continue;
        }
        let n = i64::from(stack.count);
        let old = res_key(reg, stack);
        l.push(old.clone(), Place::Inventory(player), -n);
        l.push(old, Place::Burn(Reason::ToolWear), n);
        match reg.damage_armor(stack, wear) {
            Some(new) => {
                let key = res_key(reg, new);
                l.push(key.clone(), Place::Mint(Reason::ToolWear), -n);
                l.push(key, Place::Inventory(player), n);
                p.armor.set(slot, Some(new));
            }
            None => p.armor.set(slot, None),
        }
    }
    l
}
