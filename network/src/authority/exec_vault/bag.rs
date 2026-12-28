//! 库网命令的背包一侧：按操作算背包差量，带物品的操作以服务端背包那一格为准。

use super::super::state::AuthorityState;
use anyhow::{anyhow, bail, Result};
use mw_coord::Coord;
use mw_items::split_resource_name;
use mw_mod_player::{Op, PlayerStage};
use mw_runtime::action::ResKey;
use mw_session::PlayerId;
use mw_vault_host::{BagMove, Carried, GearOp, VaultOp};
use mw_vault_host::{EMPTY_BUCKET, VAULT_CURSOR};

/// 资源名还原成账本用的物品键。
fn resource(name: &str) -> Result<ResKey> {
    let (item, data) = split_resource_name(name).ok_or_else(|| anyhow!("物品名不对"))?;
    Ok(ResKey::new(item, data.into_iter().collect()))
}

/// 单种物品的操作：背包差量、盘里做的部分和箱子差量。
pub(super) fn moved(
    st: &mut AuthorityState,
    player: PlayerId,
    pos: [Coord; 3],
    action: &VaultOp,
) -> Result<super::craft::Planned> {
    let player_stage = match bag_stage(st, player, pos, action) {
        Ok(stage) => stage,
        Err(err) => {
            if matches!(action, VaultOp::Gear(GearOp::BulkLock { .. })) {
                let _ = st
                    .online
                    .chat
                    .tell(player, "巨库指定物品失败：物品不存在".into());
            }
            return Err(err);
        }
    };
    // 存取可能有一部分落在外接口旁的箱子里，库网只做盘里那部分。
    let (disks, boxes) = super::super::exec_vault_boxes::split(st, pos, action)?;
    Ok((player_stage, disks, boxes))
}

fn key(c: Carried) -> ResKey {
    ResKey::new(c.item, c.data)
}

/// 一件进、一件出合成一次背包操作，这样腾出的格子能接住换回来的东西。
/// 只收不交时逐件发放（机柜里拆下的服务器有好几件）。
fn gear_ops(moved: BagMove) -> Vec<Op> {
    let BagMove {
        take,
        mut give,
        rewrite,
    } = moved;
    if let Some((slot, from, to)) = rewrite {
        return vec![Op::RewriteSlot {
            slot,
            from: key(from),
            to: key(to),
        }];
    }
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
        VaultOp::Gear(GearOp::PortCardAdd { slot, card }) => (*slot, card),
        VaultOp::Gear(GearOp::MemoryCopy { slot, card }) => (*slot, card),
        VaultOp::Gear(GearOp::MemoryPaste { slot, card }) => (*slot, card),
        VaultOp::Gear(GearOp::DiskFluid { slot, card, .. }) => (*slot, card),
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

/// 存取时背包一侧的差量；订单操作不动背包。放不下、格里不是这种物品或数量不够都拒绝。
/// 物品按资源名认：带附加数据的（用过的工具、有内容的盘）连数据一起搬。
fn bag_stage(
    st: &mut AuthorityState,
    player: PlayerId,
    pos: [Coord; 3],
    action: &VaultOp,
) -> Result<Option<PlayerStage>> {
    let plain = |item: &str| ResKey::plain(item);
    let op = match action {
        VaultOp::Take { item, qty } => Op::Give {
            key: resource(item)?,
            count: *qty,
        },
        VaultOp::TakeFluid {
            slot,
            fluid,
            buckets,
        } => {
            let filled = mw_vault_host::fluid_bucket_item(fluid)
                .ok_or_else(|| anyhow!("这种液体不能用桶取出"))?;
            if st.players.registry().id(filled).is_none() {
                bail!("物品表里没有这种满桶");
            }
            Op::Exchange {
                slot: Some(*slot),
                key: plain(EMPTY_BUCKET),
                returned: vec![plain(filled); *buckets as usize],
            }
        }
        VaultOp::Put { slot, item, qty } if *slot == VAULT_CURSOR => Op::TakeCursor {
            key: resource(item)?,
            count: *qty,
        },
        VaultOp::Put { slot, item, qty } => Op::TakeSlot {
            slot: *slot,
            key: resource(item)?,
            count: *qty,
        },
        VaultOp::Draw { .. } => bail!("成批取料只由工程单位发起"),
        VaultOp::Supply(_) => bail!("跨维度供料只由服务端发起"),
        VaultOp::Craft { .. } | VaultOp::CraftRecipe { .. } | VaultOp::ChainCraft { .. } => {
            bail!("合成另算")
        }
        VaultOp::OrderStart { .. }
        | VaultOp::OrderCancel { .. }
        | VaultOp::Keep { .. }
        | VaultOp::CutFace { .. } => return Ok(None),
        VaultOp::Gear(gear) => {
            let host = st
                .factory
                .as_mut()
                .ok_or_else(|| anyhow!("no factory line"))?;
            let Some(moved) = host.vault_gear_bag(pos, gear) else {
                if matches!(gear, GearOp::MemoryPaste { .. }) {
                    let line = "记忆卡上没有能贴到这里的设置".to_owned();
                    let _ = st.online.chat.tell(player, line);
                }
                bail!("做不了这个操作");
            };
            let ops = gear_ops(moved);
            if ops.is_empty() {
                return Ok(None);
            }
            return st.players.plan_all(player, ops).map(Some);
        }
    };
    st.players.plan(player, op, None).map(Some)
}
