//! 便携折叠储物箱的放置拦截：解包手持载荷并原子写入带防套娃标记的 27 格容器。

use anyhow::{anyhow, bail, Result};
use mw_actions::base::BaseStages;
use mw_actions::{face_neighbor, HandoffKind};
use mw_coord::Coord;
use mw_mod_containers::portable::unpack_box_item;
use mw_mod_containers::{ContainersStage, Write, PORTABLE_FLAG};
use mw_mod_drops::DropsStage;
use mw_mod_player::{Mode, Op, PlayerStage};
use mw_mod_terrain::TerrainStage;
use mw_session::{Digest, OpId, PlayerId};

use super::{block_name_at, check_edit, keyed_slots, res_key};
use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::exec_act_commit::{chunk_of_cell, commit_stages};
use crate::authority::recovery::{Refusal, RefuseRule};
use crate::authority::state::AuthorityState;

pub(super) fn place_portable_box(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
    clicked: [Coord; 3],
    face: u8,
    hand: u8,
) -> Result<Option<CommandReceipt>> {
    let (player, _, now, _) = who;
    if !st.players.is_present(player) {
        return Ok(None);
    }
    let reg = st.players.reg.clone();
    let held = st.players.core(player).and_then(|c| {
        if hand == 0 {
            c.active().held()
        } else {
            c.active().off_held()
        }
    });
    let Some(stack) = held else {
        return Ok(None);
    };
    let Some(block_name) = mw_items::storage::portable_box_block(&reg.get(stack.item).key) else {
        return Ok(None);
    };
    let Some(target) = face_neighbor(clicked, face) else {
        return Ok(None);
    };
    if block_name_at(st, target).is_some_and(|n| n != "base:air") {
        return Ok(None);
    }
    st.ensure_player(player, ticket, now)?;
    check_edit(st, ticket, player, target)?;
    let Some(block_id) = st.catalog.block_table.id(&block_name) else {
        bail!(Refusal::of(RefuseRule::NotPlaceable));
    };
    st.ensure_unoccupied(player, &[(target, block_id)])?;
    let unpacked = unpack_box_item(&reg, stack).map_err(|e| anyhow!("invalid box payload: {e}"))?;
    let creative = st
        .players
        .core(player)
        .is_some_and(|c| c.mode == Mode::Creative);
    let take_key = res_key(&reg, stack);
    let player_stage = if creative {
        PlayerStage::default()
    } else {
        let op = if hand == 0 {
            Op::Take {
                key: take_key,
                count: 1,
            }
        } else {
            Op::TakeOff {
                key: take_key,
                count: 1,
            }
        };
        st.players.plan(player, op, None)?
    };
    let mut terrain = TerrainStage::default();
    terrain.set(target, block_id);
    let mut containers = ContainersStage::default();
    containers.put(
        target,
        Write::Drawer(PORTABLE_FLAG, keyed_slots(&reg, &unpacked)),
    );
    let stages = BaseStages {
        player: player_stage,
        terrain,
        containers,
        drops: DropsStage::default(),
    };
    let handoff = Some(HandoffKind::ContainerTransfer);
    commit_stages(st, who, cmd, (chunk_of_cell(target), stages, handoff), None).map(Some)
}
