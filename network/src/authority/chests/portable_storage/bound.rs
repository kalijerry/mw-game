//! 跨维个人绑定储物箱的服务端查询与容器操作转发。
//!
//! 绑定箱不创建世界坐标容器，而是把操作玩家自身的 `BoundChest` 临时投影为虚拟容器，
//! 复用 `mw_actions::base::run_base_dig` 完成全部点选、快速移入/取出、双击凑堆与整理逻辑，
//! 再将结果写回该玩家分片并推进 `bound_chest_rev` 与 `extra_rev`。

use anyhow::{anyhow, bail, Result};
use mw_actions::base::{run_base_dig, BaseViews};
use mw_actions::{Action, ContainerOp, Request};
use mw_coord::Coord;
use mw_items::{BoundChest, BOUND_CHEST_SLOTS};
use mw_mod_containers::{commit, Chest, Containers, ContainersRead, CONTAINERS_ID};
use mw_mod_drops::DROPS_ID;
use mw_mod_player::PlayerRead;
use mw_runtime::action::{Pin, Scope, ScopeKey};
use mw_session::{Digest, OpId, PlayerId};

use super::block_name_at;
use crate::authority::act_views::DropsSnap;
use crate::authority::chest_query::{ChestSnapshot, MAX_CHEST_BYTES};
use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::exec_act_commit::chunk_of_cell;
use crate::authority::recovery::{Refusal, RefuseRule};
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};

/// 将玩家的个人绑定储物箱投影为 27 格容器副本。
fn virtual_chest(st: &AuthorityState, player: PlayerId) -> Result<Chest> {
    let reg = st.players.reg.clone();
    let bound = st
        .players
        .bound_chest(player)
        .ok_or_else(|| anyhow!("player missing"))?;
    let mut chest = Chest::new(BOUND_CHEST_SLOTS, reg);
    for (i, slot) in bound.slots().iter().enumerate() {
        let _ = chest.set_slot(i, *slot);
    }
    Ok(chest)
}

/// 应答 `MWB1` 容器查询：若 `pos` 处是绑定箱，返回操作玩家本人的个人绑定储物箱快照。
pub(in crate::authority) fn query_snapshot(
    st: &AuthorityState,
    player: PlayerId,
    pos: [Coord; 3],
) -> Result<ChestSnapshot> {
    let chest = virtual_chest(st, player)?;
    let items = st.players.reg.clone();
    let mut one = Containers::new(items);
    one.insert(pos, chest);
    let bytes = one
        .encode()
        .map_err(|e| anyhow!("encode bound chest: {e}"))?;
    anyhow::ensure!(bytes.len() <= MAX_CHEST_BYTES, "chest too large");
    Ok(ChestSnapshot {
        revision: st.players.bound_chest_rev(player),
        data: Some(bytes),
    })
}

/// 在常规动作分发前拦截针对 `base:bound_chest` 的容器交互命令。
pub(super) fn handle_container(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
    (pos, kind, slot, count, expect_rev): ([Coord; 3], u8, u16, u32, u64),
) -> Result<Option<CommandReceipt>> {
    let Some(name) = block_name_at(st, pos) else {
        return Ok(None);
    };
    if !mw_mod_containers::portable::is_bound_chest_block(&name) {
        return Ok(None);
    }
    let (player, op, now, _) = who;
    st.ensure_player(player, ticket, now)?;
    st.grants
        .can_edit(ticket, chunk_of_cell(pos))
        .ok_or_else(|| Refusal::of(RefuseRule::NoAccess))?;
    if !st.claims_allow_edit(player, pos) {
        bail!(Refusal::of(RefuseRule::NoAccess));
    }
    let bound_rev = st.players.bound_chest_rev(player);
    let chest = virtual_chest(st, player)?;
    let pose = st.player_pose(player);
    let snap = st.players.snap_pose(player, pose);
    let feet = snap
        .core(player.0)
        .map(|c| c.pose.pos)
        .ok_or_else(|| anyhow!("player missing"))?;
    let bonus = snap
        .core(player.0)
        .map_or(0, |c| c.active().loadout(snap.registry()).reach_bonus());
    crate::authority::act_window::within_coarse_reach(feet, &[pos], bonus)?;
    let (_, snapshot) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .ok_or_else(|| anyhow!("terrain unavailable"))?;
    let table = &st.catalog.block_table;
    let terrain = crate::authority::act_window::around(
        snapshot,
        table,
        &st.chunk_revs,
        (&[pos], feet.map(|v| v.floor() as Coord)),
        (None, None),
    );
    let mut boxes = st.chests.snap_at(&[], now);
    boxes.with_virtual(pos, chest.clone(), bound_rev);
    let drops = DropsSnap::new(None, st.world.revision(DROPS_ID).unwrap_or(0));
    let rules = st.place_rules();
    let views = BaseViews {
        player: &snap,
        terrain: &terrain,
        containers: &boxes,
        drops: &drops,
        gate: &rules.as_ref(),
    };
    let mut expect = Vec::new();
    if expect_rev != 0 {
        expect.push(Pin {
            scope: Scope {
                domain: CONTAINERS_ID,
                key: ScopeKey::Block(pos),
            },
            rev: expect_rev,
        });
    }
    let req = Request {
        player: player.0,
        op: op.0,
        now_ms: now,
        seq: op.0,
        action: Action::Container {
            pos,
            op: ContainerOp { kind, slot, count },
        },
        expect,
    };
    let outcome = match run_base_dig(&views, &req, None) {
        Ok(outcome) => outcome,
        Err(r) => return Err(Refusal::measured(r, &views, player.0, Some(pos))),
    };
    let mut temp = Containers::new(st.players.reg.clone());
    temp.insert(pos, chest);
    commit(&mut temp, outcome.stages.containers, now);
    let mut next_bound = BoundChest::new();
    if let Some(updated) = ContainersRead::chest(&temp, pos) {
        for (i, stack) in updated.slots().iter().enumerate() {
            next_bound.inventory_mut().set(i, *stack);
        }
    }
    st.players.commit_player(player, outcome.stages.player, now);
    let next_rev = st.players.set_bound_chest(player, next_bound);
    let placements = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .map_or(0, |(_, t)| t.placements);
    let _ = cmd;
    Ok(Some(CommandReceipt {
        chunk: chunk_of_cell(pos),
        revision: next_rev,
        placements,
    }))
}
