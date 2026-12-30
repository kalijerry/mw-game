//! 便携折叠储物箱、收纳袋与跨维个人绑定储物箱的服务端权威拆放入口。
//!
//! 与单机共用 `mw-items` 载荷规则及 `mw-mod-containers::portable` 容器规则：
//! - 破坏便携箱时整箱打包入破坏者背包（背包满则拒绝破坏，绝不吞物或刷物）；
//! - 放置便携箱时将物品载荷解包写入带 `PORTABLE_FLAG` 的 27 格容器（禁止套娃）；
//! - 破坏个人绑定箱时精准采集掉箱体自身，普通工具掉 8 块冷却玄武岩，绝不影响任何玩家库存。

use anyhow::{anyhow, bail, Result};
use mw_actions::base::BaseStages;
use mw_actions::{reach::check_reach, HandoffKind};
use mw_coord::{coord, Coord};
use mw_items::{enchant_stats::tool_enchant_state, ItemRegistry, ItemStack, PORTABLE_BOX_SLOTS};
use mw_mod_containers::portable::{
    bound_chest_break_drops, is_bound_chest_block, is_portable_box_block, pack_box_item,
};
use mw_mod_containers::{ContainersStage, Write};
use mw_mod_drops::DropsStage;
use mw_mod_player::{Mode, Op, PlayerStage};
use mw_mod_terrain::TerrainStage;
use mw_runtime::action::ResKey;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{ChunkPos, LocalPos, AIR, CHUNK_SIZE};

use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::death_scatter::table_index;
use crate::authority::exec_act_commit::{chunk_of_cell, commit_stages};
use crate::authority::exec_throw::spawn_line;
use crate::authority::recovery::{Refusal, RefuseRule};
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};

pub(in crate::authority) mod bound;
mod ops;
mod place;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_place;

pub(in crate::authority) fn res_key(reg: &ItemRegistry, stack: ItemStack) -> ResKey {
    let data = stack
        .data
        .and_then(|d| reg.try_item_data(d))
        .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default();
    ResKey::new(reg.get(stack.item).key.clone(), data)
}

pub(super) fn block_id_at(st: &AuthorityState, pos: [Coord; 3]) -> Option<mw_world::BlockId> {
    let (_, snap) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID)?;
    let chunk_pos = ChunkPos::new(
        pos[0].div_euclid(coord(CHUNK_SIZE)),
        pos[1].div_euclid(coord(CHUNK_SIZE)),
        pos[2].div_euclid(coord(CHUNK_SIZE)),
    );
    let local = LocalPos::new(
        pos[0].rem_euclid(coord(CHUNK_SIZE)) as u8,
        pos[1].rem_euclid(coord(CHUNK_SIZE)) as u8,
        pos[2].rem_euclid(coord(CHUNK_SIZE)) as u8,
    );
    Some(snap.chunks.get(&chunk_pos)?.get(local))
}

pub(super) fn block_name_at(st: &AuthorityState, pos: [Coord; 3]) -> Option<String> {
    let id = block_id_at(st, pos)?;
    st.catalog.block_names.get(id.0 as usize).cloned()
}

pub(super) fn keyed_slots(
    reg: &ItemRegistry,
    slots: &[Option<ItemStack>],
) -> Vec<mw_mod_containers::Slot> {
    slots
        .iter()
        .map(|cell| cell.map(|s| (res_key(reg, s), s.count)))
        .collect()
}

pub(super) fn check_edit(
    st: &AuthorityState,
    ticket: &[u8; 32],
    player: PlayerId,
    pos: [Coord; 3],
) -> Result<()> {
    st.grants
        .can_edit(ticket, chunk_of_cell(pos))
        .ok_or_else(|| Refusal::of(RefuseRule::NoAccess))?;
    if !st.claims_allow_edit(player, pos) {
        bail!(Refusal::of(RefuseRule::NoAccess));
    }
    let pose = st
        .player_pose(player)
        .map(|p| p.feet)
        .or_else(|| st.players.core(player).map(|c| c.pose.pos))
        .ok_or_else(|| Refusal::of(RefuseRule::NoAccess))?;
    let eye = [pose[0], pose[1] + 1.62, pose[2]];
    let bonus = st.players.core(player).map_or(0, |c| {
        c.active().loadout(st.players.registry()).reach_bonus()
    });
    let reach = 6.0_f32 + bonus as f32;
    check_reach(eye, pos, reach).map_err(|_| Refusal::cell(eye, pos, reach))?;
    Ok(())
}

/// 在常规动作分发前拦截便携折叠储物箱拆放与个人绑定储物箱破坏。
pub(in crate::authority) fn handle_cmd(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Result<Option<CommandReceipt>> {
    match *cmd {
        AuthorityCommand::Break { pos, .. } => {
            let Some(name) = block_name_at(st, pos) else {
                return Ok(None);
            };
            if is_portable_box_block(&name) {
                return break_portable_box(st, ticket, who, cmd, pos, &name).map(Some);
            }
            if is_bound_chest_block(&name) {
                return break_bound_chest(st, ticket, who, cmd, pos).map(Some);
            }
            Ok(None)
        }
        AuthorityCommand::Use {
            pos, face, hand, ..
        } => place::place_portable_box(st, ticket, who, cmd, pos, face, hand),
        AuthorityCommand::Container {
            pos,
            kind,
            slot,
            count,
            ..
        } if bound::is_bound_chest_at(st, pos) => {
            bound::run(st, ticket, who, cmd, pos, (kind, slot, count)).map(Some)
        }
        _ => Ok(None),
    }
}

fn break_portable_box(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
    pos: [Coord; 3],
    block_name: &str,
) -> Result<CommandReceipt> {
    let (player, _, now, _) = who;
    st.ensure_player(player, ticket, now)?;
    check_edit(st, ticket, player, pos)?;
    let reg = st.players.reg.clone();
    let slots = st
        .chests
        .containers
        .get(pos)
        .map(|c| c.slots().to_vec())
        .unwrap_or_else(|| vec![None; PORTABLE_BOX_SLOTS]);
    let packed = pack_box_item(&reg, block_name, &slots)
        .map_err(|e| anyhow!("pack portable box failed: {e}"))?;
    let player_stage = st.players.plan(
        player,
        Op::Give {
            key: res_key(&reg, packed),
            count: 1,
        },
        None,
    )?;
    let mut terrain = TerrainStage::default();
    terrain.set(pos, AIR);
    let mut containers = ContainersStage::default();
    if st.chests.containers.get(pos).is_some() {
        containers.put(pos, Write::Remove);
    }
    let stages = BaseStages {
        player: player_stage,
        terrain,
        containers,
        drops: DropsStage::default(),
    };
    commit_stages(
        st,
        who,
        cmd,
        (
            chunk_of_cell(pos),
            stages,
            Some(HandoffKind::BreakContainer),
        ),
        None,
    )
}

fn break_bound_chest(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
    pos: [Coord; 3],
) -> Result<CommandReceipt> {
    let (player, _, now, _) = who;
    st.ensure_player(player, ticket, now)?;
    check_edit(st, ticket, player, pos)?;
    let reg = st.players.reg.clone();
    let creative = st
        .players
        .core(player)
        .is_some_and(|c| c.mode == Mode::Creative);
    let silk = st
        .players
        .core(player)
        .and_then(|c| c.active().held())
        .filter(|s| reg.tool_spec(*s).is_some())
        .is_some_and(|s| tool_enchant_state(&reg, s, false).0.silk_shape);
    let mut terrain = TerrainStage::default();
    terrain.set(pos, AIR);
    let mut player_stage = PlayerStage::default();
    let mut extra = None;
    if !creative {
        let mut lines = Vec::new();
        for (item_key, count) in bound_chest_break_drops(silk) {
            let key = ResKey::plain(item_key);
            if let Some(index) = table_index(st, &key) {
                let center = pos.map(|v| v as f64 + 0.5);
                lines.push(spawn_line(
                    st,
                    None,
                    (center, [0.0, 2.0, 0.0]),
                    (index, count, 400),
                ));
            } else {
                player_stage = st.players.plan(player, Op::Give { key, count }, None)?;
            }
        }
        if !lines.is_empty() {
            extra = Some(lines.join("\n").into_bytes());
        }
    }
    let stages = BaseStages {
        player: player_stage,
        terrain,
        containers: ContainersStage::default(),
        drops: DropsStage::default(),
    };
    commit_stages(st, who, cmd, (chunk_of_cell(pos), stages, None), extra)
}
