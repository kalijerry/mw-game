//! 铜傀儡交接日志与跨世界域（地形/掉落）原子提交及崩溃重放入口。

use super::rules::stack_from_key;
use super::{CopperGolemHost, HeldItem, DOMAIN};
use crate::authority::death_scatter::DROP_CAP;
use crate::authority::exec_act_commit::chunk_of_cell;
use crate::authority::handoff::Ledger;
use crate::authority::handoff_hook::Part;
use crate::authority::state::{qualify, split_qualified, AuthorityState};
use crate::authority::terrain::TERRAIN_ID;
use anyhow::{anyhow, bail, ensure, Result};
use mw_actions::base::BaseStages;
use mw_coord::Coord;
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_runtime::action::Stage;
use mw_runtime::{GroupCmd, Part as WorldPart, RawCmd};
use mw_session::{Digest, OpId, PlayerId};
use std::collections::BTreeSet;

use super::interact::CopperGolemEffect;
use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::exec_act::Planned;
use crate::authority::exec_act_commit::chunk_of_cell as cell_chunk;
use crate::authority::terrain::TerrainSnapshot;

/// 铜傀儡日志写者编号。
pub(super) const WRITER: u64 = crate::authority::writers::COPPER_GOLEM;

/// 重放时读取当前维度铜傀儡域修订号。
pub(in crate::authority) fn current_rev(st: &mut AuthorityState, name: &str) -> Result<u64> {
    let (_, dim) = split_qualified(name)?;
    st.in_dim(&dim, |st| st.copper_golems.rev)
}

/// 重放日志里的铜傀儡域快照并核对修订号。
pub(in crate::authority) fn redo(
    st: &mut AuthorityState,
    name: &str,
    stage: &[u8],
    post_rev: u64,
) -> Result<()> {
    let (_, dim) = split_qualified(name)?;
    let next = CopperGolemHost::decode(stage)?;
    if next.rev != post_rev {
        bail!(
            "domain {name} redone to revision {}, expected {post_rev}",
            next.rev
        );
    }
    st.in_dim(&dim, |st| {
        st.copper_golems = next;
    })?;
    Ok(())
}

/// 基于当前状态构造修订号加一的下一份快照。
pub(super) fn next_host(st: &AuthorityState) -> Result<CopperGolemHost> {
    let mut next = st.copper_golems.clone();
    next.rev = next
        .rev
        .checked_add(1)
        .ok_or_else(|| anyhow!("{DOMAIN} revision overflow"))?;
    Ok(next)
}

/// 生成铜傀儡域对应的日志分片。
pub(super) fn golem_part(st: &AuthorityState, next: &CopperGolemHost) -> Result<Part> {
    Ok(Part {
        name: qualify(DOMAIN, &st.route.cur_dim),
        pre: st.copper_golems.rev,
        post: next.rev,
        stage: next.encode()?,
    })
}

/// 将若干 `(pos, block_name)` 编成地形写入载荷。
pub(super) fn terrain_payload(edits: &[([Coord; 3], &str)]) -> Vec<u8> {
    edits
        .iter()
        .map(|(p, name)| format!("place {} {} {} {name}", p[0], p[1], p[2]))
        .collect::<Vec<_>>()
        .join("\n")
        .into_bytes()
}

/// 将铜傀儡手持物严格编码为掉落域生成载荷；带附加数据、未登记物品或超出掉落上限一律报错。
pub(super) fn build_drop_payload(
    st: &AuthorityState,
    pos_mm: [Coord; 3],
    held: &HeldItem,
) -> Result<Vec<u8>> {
    ensure!(held.count > 0, "cannot drop zero copper golem items");
    ensure!(
        held.data.is_empty(),
        "cannot drop copper golem item with extra data: {}",
        held.item
    );
    let items = st.chests.items().clone();
    let key = held.res_key();
    ensure!(
        stack_from_key(&items, &key, held.count).is_some(),
        "unregistered copper golem item: {}",
        key.item
    );
    let item_idx = st
        .catalog
        .items
        .names()
        .iter()
        .position(|n| n == &key.item)
        .and_then(|i| u32::try_from(i).ok())
        .ok_or_else(|| anyhow!("copper golem item missing from world table: {}", key.item))?;
    let max_stack = items
        .id(&key.item)
        .map_or(1, |id| items.max_stack(id))
        .max(1);
    let piles = st
        .world
        .snapshot_of::<DropsSnapshot>(DROPS_ID)
        .map_or(DROP_CAP, |(_, s)| s.drop_count);
    let need = u64::from(held.count).div_ceil(u64::from(max_stack));
    ensure!(
        need <= DROP_CAP.saturating_sub(piles) as u64,
        "drop cap reached for copper golem drop"
    );
    let pos = [
        pos_mm[0] as f64 / 1000.0,
        pos_mm[1] as f64 / 1000.0 + 0.5,
        pos_mm[2] as f64 / 1000.0,
    ];
    let mut lines = Vec::with_capacity(need as usize);
    let mut left = held.count;
    while left > 0 {
        let take = left.min(max_stack);
        lines.push(crate::authority::exec_throw::spawn_line(
            st,
            None,
            (pos, [0.0; 3]),
            (item_idx, take, 0),
        ));
        left -= take;
    }
    Ok(lines.join("\n").into_bytes())
}

/// 将零/一/多个世界域写入与铜傀儡域快照放入同一条交接日志原子提交。
pub(super) fn commit_world_and_golem(
    st: &mut AuthorityState,
    now: u64,
    mut world_writes: Vec<(&'static str, Vec<u8>)>,
    mut next: CopperGolemHost,
    dirty_cells: &[[Coord; 3]],
) -> Result<()> {
    let mut floor = st.chests.rev();
    for &(target, _) in &world_writes {
        floor = floor.max(st.world.revision(target).unwrap_or(0));
    }
    let op = next.alloc_op(floor);
    let who = (PlayerId(WRITER), OpId(op), now, Digest(0));
    let mut parts = Vec::with_capacity(world_writes.len() + 1);
    let wrote_drops = world_writes.iter().any(|&(t, _)| t == DROPS_ID);
    for (target, payload) in &world_writes {
        parts.push(st.world_part(target, (WRITER, op), payload));
    }
    parts.push(golem_part(st, &next)?);
    let logged = st.log_parts(Ledger::Server, who, mw_journal::Handoff::None, parts, &[])?;
    if world_writes.len() == 1 {
        let (target, payload) = world_writes.pop().unwrap();
        let expected_revision = st.world.revision(target).unwrap_or(0);
        if let Err(err) = st.world.submit(RawCmd {
            target: target.into(),
            player: WRITER,
            op,
            expected_revision,
            payload,
        }) {
            st.void_logged(logged, who.0, who.1, now);
            return Err(anyhow!("copper golem {target} commit: {err:?}"));
        }
    } else if world_writes.len() > 1 {
        let group_parts = world_writes
            .into_iter()
            .map(|(target, payload)| WorldPart {
                target: target.into(),
                expected_revision: st.world.revision(target).unwrap_or(0),
                payload,
            })
            .collect();
        if let Err(err) = st.world.submit_group(GroupCmd {
            player: WRITER,
            op,
            parts: group_parts,
        }) {
            st.void_logged(logged, who.0, who.1, now);
            return Err(anyhow!("copper golem group commit: {err:?}"));
        }
    }
    st.copper_golems = next;
    if wrote_drops {
        if let Some(next_rev) = st.online.next_scene_rev.checked_add(1) {
            st.online.next_scene_rev = next_rev;
        }
    }
    let chunks: BTreeSet<_> = dirty_cells.iter().map(|&p| chunk_of_cell(p)).collect();
    for chunk in chunks {
        st.mark_chunk_dirty(chunk);
    }
    Ok(())
}

/// 在编辑权校验通过后，将铜箱/雕像右键产生的地形、扣蜂蜡与铜傀儡域变更放入同一条日志原子提交。
pub(in crate::authority) fn commit_block_use(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    _cmd: &AuthorityCommand,
    planned: Planned,
    effect: CopperGolemEffect,
) -> Result<CommandReceipt> {
    let (player, op, now, digest) = who;
    let Planned { outcome, chunk } = planned;
    let BaseStages {
        player: player_stage,
        terrain,
        ..
    } = outcome.stages;
    let mut next = next_host(st)?;
    let game_now = st.world.now_ms();
    match effect {
        CopperGolemEffect::ClearChestOx(pos) => {
            next.chest_ox.remove(&pos);
        }
        CopperGolemEffect::ReviveStatue { pos, oxidation } => {
            next.statues.remove(&pos);
            next.spawn_at(pos, oxidation, game_now)?;
        }
        CopperGolemEffect::CycleStatue(pos) => {
            next.cycle_statue_pose(pos);
        }
    }
    let edits: Vec<_> = terrain
        .iter()
        .map(|(p, b)| {
            let name = st
                .catalog
                .block_names
                .get(b.0 as usize)
                .map(String::as_str)
                .ok_or_else(|| anyhow!("block missing"))?;
            Ok((p, name))
        })
        .collect::<Result<Vec<_>>>()?;
    let placed = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .map_or(0, |(_, t)| t.placements);
    let terrain_bytes = (!edits.is_empty()).then(|| terrain_payload(&edits));
    let expected = CommandReceipt {
        chunk,
        revision: st.world.revision(TERRAIN_ID).unwrap_or(0) + u64::from(terrain_bytes.is_some()),
        placements: placed + edits.len() as u64,
    };
    let mut parts = Vec::new();
    if let Some(payload) = &terrain_bytes {
        parts.push(st.world_part(TERRAIN_ID, (player.0, op.0), payload));
    }
    parts.extend(st.player_part(player, &player_stage));
    parts.push(golem_part(st, &next)?);
    let logged = st.log_parts(
        Ledger::Command,
        (player, op, game_now, digest),
        mw_journal::Handoff::None,
        parts,
        &expected.encode(),
    )?;
    if let Some(payload) = terrain_bytes {
        let expected_revision = st.world.revision(TERRAIN_ID).unwrap_or(0);
        if let Err(err) = st.world.submit(RawCmd {
            target: TERRAIN_ID.into(),
            player: player.0,
            op: op.0,
            expected_revision,
            payload,
        }) {
            st.void_logged(logged, player, op, now);
            return Err(anyhow!("copper golem block use submit: {err:?}"));
        }
    }
    if !Stage::is_empty(&player_stage) {
        st.players.commit_stage(player_stage, game_now);
    }
    st.copper_golems = next;
    let touched: BTreeSet<_> = terrain.iter().map(|(p, _)| cell_chunk(p)).collect();
    for pos in touched {
        st.mark_chunk_dirty(pos);
    }
    Ok(expected)
}
