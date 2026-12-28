//! 联机手提篮权威操作：规则与编解码全部复用 `mw_mod_farm::host`。
//!
//! 每次操作把手提篮附加数据重写与背包/光标变动放进同一份 `PlayerStage`，
//! 经交接日志原子提交并推进玩家修订，绝不出现半提交或刷物。

use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::exec_inv::commit_player_stage;
use crate::authority::state::AuthorityState;
use crate::authority::Refusal;
use anyhow::{anyhow, ensure, Result};
use mw_items::{ItemData, ItemRegistry, ItemStack};
use mw_mod_farm::host::{
    basket_allows, basket_left, basket_place, basket_put, basket_right, decode_basket,
    encode_basket, is_basket_key, parse_basket_op, BasketOp, BasketSlot, BASKET_KEY, BASKET_SLOTS,
    BASKET_SYSTEM,
};
use mw_mod_player::Op;
use mw_runtime::ResKey;
use mw_session::{Digest, OpId, PlayerId};

/// 意图命令的系统名。
pub(in crate::authority) const SYSTEM: &str = BASKET_SYSTEM;

fn to_slot(reg: &ItemRegistry, stack: ItemStack) -> BasketSlot {
    let data = stack
        .data
        .and_then(|d| reg.try_item_data(d))
        .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default();
    BasketSlot {
        item: reg.get(stack.item).key.clone(),
        count: stack.count,
        data,
    }
}

fn to_stack(reg: &ItemRegistry, slot: &BasketSlot) -> Result<ItemStack> {
    let id = reg
        .id(&slot.item)
        .ok_or_else(|| anyhow!("未知物品 {}", slot.item))?;
    let data: ItemData = slot.data.iter().cloned().collect();
    Ok(ItemStack {
        item: id,
        count: slot.count,
        data: reg.intern_data(data),
    })
}

fn res_key_of(reg: &ItemRegistry, stack: ItemStack) -> ResKey {
    let s = to_slot(reg, stack);
    ResKey::new(s.item, s.data)
}

fn cursor_key(slot: Option<&BasketSlot>) -> Option<(ResKey, u32)> {
    slot.map(|s| (ResKey::new(s.item.clone(), s.data.clone()), s.count))
}

fn is_food(reg: &ItemRegistry, key: &str) -> bool {
    reg.id(key)
        .and_then(|id| reg.get(id).food.as_ref())
        .is_some_and(|f| f.satiety > 0)
}

fn max_of(reg: &ItemRegistry, key: &str) -> u32 {
    reg.id(key).map_or(0, |id| reg.max_stack(id))
}

fn basket_rewrite_op(
    reg: &ItemRegistry,
    hand: usize,
    basket: ItemStack,
    slots: &[Option<BasketSlot>],
) -> Result<Option<Op>> {
    let encoded = encode_basket(slots).map_err(|e| anyhow!(e))?;
    let next = reg.with_entry(basket, BASKET_KEY, encoded);
    if next == basket {
        return Ok(None);
    }
    let slot = u16::try_from(hand).map_err(|_| anyhow!("槽号越界"))?;
    Ok(Some(Op::RewriteSlot {
        slot,
        from: res_key_of(reg, basket),
        to: res_key_of(reg, next),
    }))
}

/// 处理一条 `farm_basket` 意图命令；拒绝时封存未执行，不向全服广播聊天。
pub(in crate::authority) fn run(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    let planned = st
        .ensure_player(player, ticket, now)
        .and_then(|()| plan(st, player, cmd));
    match planned {
        Ok(stage) => commit_player_stage(st, (player, op, now, digest), stage),
        Err(e) => {
            let why = Refusal::from_error(&e);
            let saved = st.seal_not_executed(player, op, digest, why);
            st.online.sessions.disconnected(player, now);
            saved?;
            Err(crate::RequestError::Rejected.into())
        }
    }
}

fn plan(
    st: &AuthorityState,
    player: PlayerId,
    cmd: &AuthorityCommand,
) -> Result<mw_mod_player::PlayerStage> {
    let AuthorityCommand::Intent { verb, arg, .. } = cmd else {
        return Err(anyhow!("not a basket command"));
    };
    let (hand, bop) = parse_basket_op(verb, arg).map_err(|e| anyhow!(e))?;
    let core = st
        .players
        .core(player)
        .ok_or_else(|| anyhow!("player missing"))?;
    let reg = st.players.registry();
    let inv = &core.active().inv;
    ensure!(hand < inv.len(), "手提篮格号越界");
    let basket = inv.get(hand).ok_or_else(|| anyhow!("格子里没有手提篮"))?;
    ensure!(
        basket.count == 1 && is_basket_key(&reg.get(basket.item).key),
        "手持物品不是手提篮"
    );
    let raw = reg.entry(basket, BASKET_KEY);
    let mut slots = decode_basket(raw.as_deref()).map_err(|e| anyhow!(e))?;
    let old_cursor = core.active().cursor.0.map(|s| to_slot(reg, s));
    let mut cursor = old_cursor.clone();
    let allow = |k: &str| basket_allows(k, is_food(reg, k));
    let max_stack = |k: &str| max_of(reg, k);

    let mut ops = Vec::new();
    match bop {
        BasketOp::Left(idx) => {
            basket_left(&mut slots, idx, &mut cursor, &allow, &max_stack)
                .map_err(|e| anyhow!(e))?;
            if let Some(rw) = basket_rewrite_op(reg, hand, basket, &slots)? {
                ops.push(rw);
            }
            if cursor != old_cursor {
                ops.push(Op::SetCursor {
                    from: cursor_key(old_cursor.as_ref()),
                    to: cursor_key(cursor.as_ref()),
                });
            }
        }
        BasketOp::Right(idx) => {
            basket_right(&mut slots, idx, &mut cursor, &allow, &max_stack)
                .map_err(|e| anyhow!(e))?;
            if let Some(rw) = basket_rewrite_op(reg, hand, basket, &slots)? {
                ops.push(rw);
            }
            if cursor != old_cursor {
                ops.push(Op::SetCursor {
                    from: cursor_key(old_cursor.as_ref()),
                    to: cursor_key(cursor.as_ref()),
                });
            }
        }
        BasketOp::Place { slot: idx, count } => {
            basket_place(&mut slots, idx, &mut cursor, count, &allow, &max_stack)
                .map_err(|e| anyhow!(e))?;
            if let Some(rw) = basket_rewrite_op(reg, hand, basket, &slots)? {
                ops.push(rw);
            }
            if cursor != old_cursor {
                ops.push(Op::SetCursor {
                    from: cursor_key(old_cursor.as_ref()),
                    to: cursor_key(cursor.as_ref()),
                });
            }
        }
        BasketOp::Take(idx) => {
            ensure!(idx < BASKET_SLOTS, "手提篮格号越界");
            let Some(item) = slots[idx].clone() else {
                return st.players.plan_all(player, ops);
            };
            let stack = to_stack(reg, &item)?;
            let mut trial = core.active().clone();
            let rest = trial.give(reg, stack);
            let left = rest.map_or(0, |r| r.count);
            let moved = item.count - left;
            ensure!(moved > 0, "背包已满");
            slots[idx] = (left > 0).then(|| BasketSlot {
                count: left,
                ..item.clone()
            });
            if let Some(rw) = basket_rewrite_op(reg, hand, basket, &slots)? {
                ops.push(rw);
            }
            ops.push(Op::Give {
                key: ResKey::new(item.item, item.data),
                count: moved,
            });
        }
        BasketOp::Put(inv_slot) => {
            ensure!(inv_slot < inv.len() && inv_slot != hand, "背包格号无效");
            let Some(src) = inv.get(inv_slot) else {
                return st.players.plan_all(player, ops);
            };
            let entry = to_slot(reg, src);
            let moved = basket_put(
                &mut slots,
                &entry,
                is_food(reg, &entry.item),
                max_of(reg, &entry.item),
            );
            ensure!(moved > 0, "物品不能放入手提篮或已满");
            ops.push(Op::TakeSlot {
                slot: u16::try_from(inv_slot).map_err(|_| anyhow!("槽号越界"))?,
                key: ResKey::new(entry.item, entry.data),
                count: moved,
            });
            if let Some(rw) = basket_rewrite_op(reg, hand, basket, &slots)? {
                ops.push(rw);
            }
        }
    }
    st.players.plan_all(player, ops)
}

#[cfg(test)]
mod tests;
