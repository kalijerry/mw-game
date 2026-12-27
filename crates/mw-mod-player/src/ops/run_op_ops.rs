//! 从 `ops` 拆出：`run_op`。

use super::*;
use mw_items::pack_upgrades::UpgradeKind;

/// 在 `core` 上执行操作，返回守恒账。失败时 `core` 可能已部分改动，调用方应传入副本。
/// 装着补货升级时，扣料先扣手上那一堆；手上用空了换上同种的一堆。
pub(crate) fn run_op(
    regs: (&ItemRegistry, &mw_items::RecipeRegistry),
    core: &mut PlayerCore,
    player: u64,
    op: &Op,
) -> Result<Ledger, Reject> {
    let uses_hand = matches!(
        op,
        Op::Take { .. } | Op::Exchange { .. } | Op::SwapOne { .. } | Op::WearHeld { .. }
    );
    let held = uses_hand.then(|| core.active().held()).flatten();
    // 不装升级时按种类扣料从后面的格子扣起，手上那堆不会空，这里只对装了的人改顺序。
    let hand_first = match (op, held) {
        (Op::Take { key, count }, Some(held))
            if core.active().upgrade(regs.0, UpgradeKind::Refill).is_some()
                && held.same_kind(&resolve(regs.0, key, *count)?) =>
        {
            Some((key, *count, held.count.min(*count)))
        }
        _ => None,
    };
    let ledger = if let Some((key, count, from_hand)) = hand_first {
        let inv = core.active_mut();
        inv.inv.take_from(inv.selected, from_hand);
        let rest = Op::Take {
            key: key.clone(),
            count: count - from_hand,
        };
        if count > from_hand {
            apply_op(regs, core, player, &rest)?;
        }
        let mut ledger = Ledger::default();
        let n = i64::from(count);
        ledger.push(key.clone(), Place::Inventory(player), -n);
        ledger.push(key.clone(), Place::Burn(Reason::Consume), n);
        ledger
    } else {
        apply_op(regs, core, player, op)?
    };
    if let Some(before) = held {
        core.active_mut().refill_held(regs.0, before);
    }
    Ok(ledger)
}

fn apply_op(
    (reg, recipes): (&ItemRegistry, &mw_items::RecipeRegistry),
    core: &mut PlayerCore,
    player: u64,
    op: &Op,
) -> Result<Ledger, Reject> {
    let mut l = Ledger::default();
    match op {
        Op::Inv(i) => run_inv(reg, core.active_mut(), i)?,
        Op::Clear => {
            let inv = core.active_mut();
            let mut gone: Vec<ItemStack> = inv.cursor.0.take().into_iter().collect();
            for a in 0..crate::diff::AREAS {
                let area = crate::diff::area_mut(inv, a);
                for i in 0..area.len() {
                    gone.extend(area.get(i));
                    area.set(i, None);
                }
            }
            for stack in gone {
                let (key, n) = (res_key(reg, stack), i64::from(stack.count));
                l.push(key.clone(), Place::Inventory(player), -n);
                l.push(key, Place::Burn(Reason::Consume), n);
            }
        }
        Op::Surrender { stacks } => {
            core.active_mut().stow_held(reg);
            for (key, count) in stacks {
                take(reg, core, key, *count)?;
                let n = i64::from(*count);
                l.push(key.clone(), Place::Inventory(player), -n);
                l.push(key.clone(), Place::Burn(Reason::Consume), n);
            }
        }
        Op::Give { key, count } => {
            give(reg, core, key, *count)?;
            let n = i64::from(*count);
            l.push(key.clone(), Place::Mint(Reason::Spawn), -n);
            l.push(key.clone(), Place::Inventory(player), n);
        }
        Op::Exchange {
            slot,
            key,
            returned,
        } => {
            let count =
                u32::try_from(returned.len()).map_err(|_| Reject::Invalid("换回数量过大"))?;
            if let Some(i) = slot {
                take_slot(reg, core, *i, key, count)?;
            } else {
                take(reg, core, key, count)?;
            }
            let n = i64::from(count);
            l.push(key.clone(), Place::Inventory(player), -n);
            l.push(key.clone(), Place::Burn(Reason::Consume), n);
            for k in returned {
                give(reg, core, k, 1)?;
                l.push(k.clone(), Place::Mint(Reason::Spawn), -1);
                l.push(k.clone(), Place::Inventory(player), 1);
            }
        }
        Op::SwapOne { slot, from, to } => {
            swap_one(reg, core, *slot, from, to)?;
            l.push(from.clone(), Place::Inventory(player), -1);
            l.push(from.clone(), Place::Burn(Reason::Consume), 1);
            l.push(to.clone(), Place::Mint(Reason::Spawn), -1);
            l.push(to.clone(), Place::Inventory(player), 1);
        }
        Op::Take { key, count } => {
            take(reg, core, key, *count)?;
            let n = i64::from(*count);
            l.push(key.clone(), Place::Inventory(player), -n);
            l.push(key.clone(), Place::Burn(Reason::Consume), n);
        }
        Op::TakeOff { key, count } => {
            take_off(reg, core, key, *count)?;
            let n = i64::from(*count);
            l.push(key.clone(), Place::Inventory(player), -n);
            l.push(key.clone(), Place::Burn(Reason::Consume), n);
        }
        Op::TakeCursor { key, count } => {
            take_cursor(reg, core, key, *count)?;
            let n = i64::from(*count);
            l.push(key.clone(), Place::Inventory(player), -n);
            l.push(key.clone(), Place::Burn(Reason::Consume), n);
        }
        Op::TakePack { slot, key, count } => {
            let kind = resolve(reg, key, *count)?;
            let pack = &mut core.active_mut().pack;
            let i = usize::from(*slot);
            match pack.get(i) {
                Some(s) if s.same_kind(&kind) && s.count >= *count => {}
                _ => return Err(Reject::Missing),
            }
            pack.take_from(i, *count);
            let n = i64::from(*count);
            l.push(key.clone(), Place::Inventory(player), -n);
            l.push(key.clone(), Place::Burn(Reason::Consume), n);
        }
        Op::TakeSlot { slot, key, count } => {
            take_slot(reg, core, *slot, key, *count)?;
            let n = i64::from(*count);
            l.push(key.clone(), Place::Inventory(player), -n);
            l.push(key.clone(), Place::Burn(Reason::Consume), n);
        }
        Op::RewriteSlot { slot, from, to } => {
            let i = usize::from(*slot);
            let p = core.active_mut();
            let old = p.inv.get(i).ok_or(Reject::Missing)?;
            if from.item != to.item || res_key(reg, old) != *from || old.count == 0 {
                return Err(Reject::Conflict);
            }
            if to.data.len() > crate::rec::MAX_FIELDS || from == to {
                return Err(Reject::Invalid("物品附加数据过多或未变化"));
            }
            let new = resolve(reg, to, 1)?;
            if res_key(reg, new) != *to {
                return Err(Reject::Invalid("物品附加数据不规范"));
            }
            p.inv.set(i, Some(new));
            if old.count > 1 {
                let rest = ItemStack {
                    count: old.count - 1,
                    ..old
                };
                if let Some(rest) = p.give(reg, rest) {
                    return Err(Reject::NoSpace {
                        key: from.clone(),
                        short: rest.count,
                    });
                }
            }
            l.push(from.clone(), Place::Inventory(player), -1);
            l.push(from.clone(), Place::Burn(Reason::Consume), 1);
            l.push(to.clone(), Place::Mint(Reason::Spawn), -1);
            l.push(to.clone(), Place::Inventory(player), 1);
        }
        Op::PackCompact => {
            let pairs = mw_items::pack_upgrades::compaction_pairs(recipes);
            for (part, block, times) in core.active_mut().compact(reg, &pairs) {
                for (item, n, place) in [
                    (part, -9, Place::Burn(Reason::Consume)),
                    (block, 1, Place::Mint(Reason::Spawn)),
                ] {
                    let key = res_key(reg, ItemStack::new(item, 1));
                    let n = i64::from(n) * i64::from(times);
                    l.push(key.clone(), Place::Inventory(player), n);
                    l.push(key, place, -n);
                }
            }
        }
        Op::Palette { key, button } => {
            return crate::palette_ops::run(reg, core, player, key, *button);
        }
        Op::Craft { dim, mode } => {
            return crate::craft_ops::run(reg, recipes, core, player, (*dim, *mode));
        }
        Op::SetCursor { from, to } => {
            set_cursor(reg, core, from, to)?;
            for (stack, sign) in [(from, -1i64), (to, 1)] {
                if let Some((k, n)) = stack {
                    l.push(k.clone(), Place::Inventory(player), sign * i64::from(*n));
                }
            }
        }
        Op::WearHeld { amount } => return wear(reg, core, player, *amount),
        Op::DamageArmor { raw_damage } => return Ok(damage_armor(reg, core, player, *raw_damage)),
        Op::SwitchMode(m) => core.mode = *m,
        Op::BindRespawn { pos, bed } => {
            if pos.iter().any(|v| !v.is_finite()) {
                return Err(Reject::Invalid("重生点无效"));
            }
            core.respawn = Some(crate::Respawn {
                pos: *pos,
                bed: *bed,
            });
        }
        Op::SetPose(p) => {
            if !p.is_valid() {
                return Err(Reject::Invalid("位姿无效"));
            }
            core.pose = *p;
        }
        Op::AwardXp { amount } => {
            core.progress.award_xp(*amount);
        }
        Op::SpendXp { amount } => {
            if !core.progress.spend_xp(*amount) {
                return Err(Reject::Invalid("历练点数不足"));
            }
        }
        Op::BumpEnchNonce => core.progress.bump_ench_nonce(),
        Op::FillGrid { .. } | Op::ChainCraft { .. } => unreachable!("routed in domain"),
    }
    Ok(l)
}
