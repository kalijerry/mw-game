//! 联机库网终端单步配方合成（`VaultOp::CraftRecipe`）与自底向上连锁合成（`VaultOp::ChainCraft`）的权威执行。
//!
//! 复用 `mw_vault_host::plan_vault_craft` 做联合料池（库网盘 + 外接箱 + 可选玩家背包/行囊/副手）
//! 与 `SpacePreflight` 校验，单事务写入交接日志并合并首件合成历练。

use std::collections::BTreeMap;

use anyhow::{anyhow, bail, Result};
use mw_coord::Coord;
use mw_items::ItemId;
use mw_journal::Handoff;
use mw_mod_containers::supply_take;
use mw_mod_player::Op;
use mw_runtime::action::ResKey;
use mw_session::{Digest, OpId, PlayerId};
use mw_vault_host::{plan_vault_craft, VaultCraftConfig, VaultOp, MAX_MOVE_QTY};

use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::exec_xp;
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;

fn plain(item: &str) -> ResKey {
    ResKey {
        item: item.to_owned(),
        data: Vec::new(),
    }
}

fn push_chunked(out: &mut Vec<(String, u32)>, item: &str, mut qty: u32) {
    while qty > 0 {
        let take = qty.min(MAX_MOVE_QTY);
        out.push((item.to_owned(), take));
        qty -= take;
    }
}

/// 在权威端原子执行 `VaultOp::CraftRecipe` 或 `VaultOp::ChainCraft`。
/// 调用前已完成终端锁、玩家入场、可达距离与随身终端电量核对。
pub(super) fn run_craft(
    st: &mut AuthorityState,
    (player, op, digest): (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    remote: bool,
    now: u64,
) -> Result<CommandReceipt> {
    let AuthorityCommand::Vault { pos, op: action } = cmd else {
        bail!("not a vault command");
    };
    let (steps, pull_player) = match action {
        VaultOp::CraftRecipe {
            recipe_id,
            batches,
            pull_player,
        } => (vec![(recipe_id.clone(), *batches)], *pull_player),
        VaultOp::ChainCraft { steps, pull_player } => (steps.clone(), *pull_player),
        _ => bail!("not a vault craft op"),
    };

    let (total_stock, ext_boxes) = gather_vault_stock(st, *pos, action)?;
    let player_active = st
        .players
        .core(player)
        .ok_or_else(|| anyhow!("玩家未入场"))?
        .active()
        .clone();
    let craft_before = exec_xp::inv_counts(&player_active, st.players.registry());

    let cfg = VaultCraftConfig {
        pull_player,
        overflow_to_vault: false,
    };
    let plan = plan_vault_craft(
        &steps,
        st.players.registry(),
        &st.players.recipes,
        &total_stock,
        &player_active,
        cfg,
    )
    .map_err(|e| anyhow!("库网终端合成被拒：{e:?}"))?;

    // 按库网盘余量与外接箱子拆出实际扣料计划。
    let (disks, boxes) = split_vault_take(st, *pos, &ext_boxes, &plan.vault_take)?;

    // 组装玩家背包侧原子差量并合并首次合成历练。
    let mut ops = Vec::new();
    for (item, &count) in &plan.player_take {
        ops.push(Op::Take {
            key: plain(item),
            count,
        });
    }
    for (item, &count) in &plan.player_take_off {
        ops.push(Op::TakeOff {
            key: plain(item),
            count,
        });
    }
    for (item, &count) in &plan.player_give {
        ops.push(Op::Give {
            key: plain(item),
            count,
        });
    }
    let mut player_stage = st.players.plan_all(player, ops)?;
    exec_xp::merge_craft_xp(st, player, craft_before, &mut player_stage);

    let receipt = CommandReceipt {
        chunk: cmd.chunk_pos(),
        revision: st.factory.as_ref().map_or(0, |f| f.vault_rev()) + u64::from(disks.is_some()),
        placements: 0,
    };
    let mut parts = Vec::new();
    parts.extend(st.player_part(player, &player_stage));
    parts.extend(disks.as_ref().and_then(|d| st.vault_part(*pos, d)));
    parts.extend(boxes.as_ref().and_then(|b| st.chest_part(b)));
    let logged = st.log_parts(
        Ledger::Command,
        (player, op, now, digest),
        Handoff::None,
        parts,
        &receipt.encode(),
    )?;

    let host = st
        .factory
        .as_mut()
        .ok_or_else(|| anyhow!("no factory line"))?;
    if disks.is_some_and(|d| !host.vault_apply(*pos, &d)) {
        st.void_logged(logged, player, op, now);
        bail!("库网拒绝了本次合成扣料");
    }
    let now_ms = st.world.now_ms();
    if let Some(boxes) = boxes {
        st.chests.commit(boxes, now_ms);
    }
    st.players.commit_stage(player_stage, now_ms);
    if let (true, Some(f)) = (remote, st.factory.as_mut()) {
        f.vault_spend(player.0);
    }
    Ok(receipt)
}

type VaultStockBundle = (BTreeMap<String, u64>, Vec<[Coord; 3]>);

fn gather_vault_stock(
    st: &mut AuthorityState,
    pos: [Coord; 3],
    action: &VaultOp,
) -> Result<VaultStockBundle> {
    let host = st
        .dim
        .factory
        .as_mut()
        .ok_or_else(|| anyhow!("no factory line"))?;
    if !host.vault_ready(pos, action) {
        bail!("终端不在线");
    }
    let disk_stock = host.vault_stock(pos).ok_or_else(|| anyhow!("终端不在线"))?;
    let (ext_boxes, ext_ids) = host.vault_external(pos, &mut st.dim.chests.containers);
    let mut total: BTreeMap<String, u64> = disk_stock
        .into_iter()
        .map(|(k, v)| (k, u64::from(v)))
        .collect();
    let reg = st.players.registry();
    for (id, count) in ext_ids {
        if (id as usize) < reg.len() && count > 0 {
            let key = reg.get(ItemId(id)).key.clone();
            let entry = total.entry(key).or_insert(0);
            *entry = entry.saturating_add(count);
        }
    }
    Ok((total, ext_boxes))
}

fn split_vault_take(
    st: &mut AuthorityState,
    pos: [Coord; 3],
    ext_boxes: &[[Coord; 3]],
    vault_take: &BTreeMap<String, u32>,
) -> Result<(Option<VaultOp>, Option<mw_mod_containers::ContainersStage>)> {
    if vault_take.is_empty() {
        return Ok((None, None));
    }
    let host = st
        .factory
        .as_mut()
        .ok_or_else(|| anyhow!("no factory line"))?;
    let mut disk_rows = Vec::new();
    let mut box_need = BTreeMap::new();
    for (item, &qty) in vault_take {
        let share = host.vault_disk_share(pos, item, qty, true).unwrap_or(0);
        if share > 0 {
            push_chunked(&mut disk_rows, item, share);
        }
        if qty > share {
            box_need.insert(item.clone(), qty - share);
        }
    }
    let boxes = if box_need.is_empty() {
        None
    } else {
        Some(
            supply_take(&st.chests.containers, ext_boxes, &box_need)
                .ok_or_else(|| anyhow!("外接箱子材料不足"))?,
        )
    };
    let disks = (!disk_rows.is_empty()).then_some(VaultOp::Draw { items: disk_rows });
    Ok((disks, boxes))
}
