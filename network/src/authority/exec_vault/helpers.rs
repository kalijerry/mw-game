//! 库网写命令的断面权校验、盘卡背包换算与携带物品核对辅助。

use anyhow::{anyhow, Result};
use mw_coord::Coord;
use mw_mod_player::Op;
use mw_runtime::action::ResKey;
use mw_session::PlayerId;
use mw_vault_host::{BagMove, Carried, GearOp, VaultOp};

use crate::authority::command::chunk_of_block;
use crate::authority::state::AuthorityState;

/// 断面是改动世界里的线缆：要拿着库网扳手，并且这里许他改。
pub(super) fn may_cut(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    player: PlayerId,
    pos: [Coord; 3],
) -> Result<()> {
    let held = st.players.core(player).and_then(|c| c.active().held());
    let wrench =
        held.is_some_and(|h| st.players.registry().get(h.item).key == mw_vault_host::tools::WRENCH);
    anyhow::ensure!(wrench, "要拿着库网扳手");
    let chunk = chunk_of_block(&pos);
    st.grants
        .can_edit(ticket, chunk)
        .ok_or_else(|| anyhow!("chunk access denied"))?;
    anyhow::ensure!(st.claims_allow_edit(player, pos), "claim permission denied");
    // 刚放下的线缆要先收进工厂镜像。
    st.sync_factory()
}

fn key(c: Carried) -> ResKey {
    ResKey::new(c.item, c.data)
}

/// 一件进、一件出合成一次背包操作，这样腾出的格子能接住换回来的东西。
/// 只收不交时逐件发放（机柜里拆下的服务器有好几件）。
pub(super) fn gear_ops(moved: BagMove) -> Vec<Op> {
    let BagMove { take, mut give } = moved;
    let Some((slot, take)) = take else {
        return give
            .into_iter()
            .map(|c| Op::Give {
                key: key(c),
                count: 1,
            })
            .collect();
    };
    vec![match give.pop() {
        Some(back) => Op::Exchange {
            slot: Some(slot),
            key: key(take),
            returned: vec![key(back)],
        },
        None => Op::TakeSlot {
            slot,
            key: key(take),
            count: 1,
        },
    }]
}

/// 插盘、放卡和点机柜：物品内容以服务端背包那一格为准，客户端给的一概不用。
pub(super) fn fill_carried(
    st: &AuthorityState,
    player: PlayerId,
    action: &VaultOp,
) -> Result<VaultOp> {
    let mut out = action.clone();
    let (slot, to) = match &mut out {
        VaultOp::Gear(GearOp::RackInsert { slot, disk, .. }) => (*slot, disk),
        VaultOp::Gear(GearOp::CardInsert { slot, stack, .. }) => (*slot, stack),
        VaultOp::Gear(GearOp::CabinetClick { slot, part, .. }) => {
            // 空格就是空手。
            let held = slot.and_then(|s| st.players.held_in(player, s));
            if held.is_none() {
                *slot = None;
            }
            *part = held.unwrap_or_default();
            return Ok(out);
        }
        _ => return Ok(out),
    };
    *to = st
        .players
        .held_in(player, slot)
        .ok_or_else(|| anyhow!("那一格是空的"))?;
    Ok(out)
}
