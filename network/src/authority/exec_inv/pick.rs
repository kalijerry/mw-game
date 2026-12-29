//! 创造模式带数据选取（`PickBlock`，标签 36）与放回容器载荷还原。
//!
//! 安全契约：
//! - 生存/冒险/旁观玩家发来 `with_data = true` 时一律硬拒绝并封存为未执行，绝不泄露容器或凭空造物；
//! - 普通生存 `with_data = false` 仅在玩家既有背包内切格或交换，绝不产生新物品；
//! - 创造模式复制载荷受区块授权、触达距离、容器锁、反嵌套与 32 KiB 字节上限多重约束；
//! - 放置时仅创造模式还原载荷，与地形写入共享同一次交接日志原子提交。

use super::super::command::{AuthorityCommand, CommandReceipt};
use super::super::recovery::Refusal;
use super::super::state::AuthorityState;
use super::super::terrain::{TerrainSnapshot, TERRAIN_ID};
use super::commit_player_stage;
use crate::cells;
use anyhow::{anyhow, bail, ensure, Context, Result};
use mw_actions::reach::{block_reach, check_reach};
use mw_coord::Coord;
use mw_items::player::HOTBAR;
use mw_mod_player::{creative_pick_stage, survival_pick_stage, Mode};
use mw_runtime::action::ResKey;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::BlockPos;

mod payload;
use payload::encode_container_payload;
pub(in crate::authority) use payload::{
    create_and_restore, has_pick_payload, restore_picked_container,
};

/// 物品附加数据里存放单容器快照字节的键名。
pub(in crate::authority) const PICK_CONTAINER_KEY: &str = "mw.pick.container";
/// 物品附加数据里记录来源方块稳定名的键名。
pub(in crate::authority) const PICK_BLOCK_KEY: &str = "mw.pick.block";
/// 单次带数据选取允许复制的容器编码字节上限（防 OOM 与嵌套炸弹）。
pub(in crate::authority) const MAX_PICK_DATA_BYTES: usize = 32 * 1024;
/// 创造模式中键选取允许的最大触达距离（格）。
const CREATIVE_PICK_REACH: f32 = 12.0;

pub(in crate::authority) const TAG: u8 = 36;

/// 编码 `PickBlock` 定长小端载荷（27 字节含标签）。
pub(in crate::authority) fn encode(pos: [Coord; 3], with_data: bool, slot: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(1 + cells::BYTES + 2);
    out.push(TAG);
    cells::put(&mut out, pos);
    out.push(u8::from(with_data));
    out.push(slot);
    out
}

/// 解码 `PickBlock` 载荷（不含标签），拒绝非布尔标记、越界槽号与多余字节。
pub(in crate::authority) fn decode(input: &[u8]) -> Result<AuthorityCommand> {
    let (pos, rest) = cells::split(input)?;
    ensure!(rest.len() == 2, "bad pick block command length");
    let with_data = match rest[0] {
        0 => false,
        1 => true,
        _ => bail!("invalid pick block data flag"),
    };
    let slot = rest[1];
    ensure!(usize::from(slot) < HOTBAR, "pick block slot out of range");
    Ok(AuthorityCommand::PickBlock {
        pos,
        with_data,
        slot,
    })
}

/// 执行已通过票据与会话准入的 `PickBlock` 命令。
pub(in crate::authority) fn run_pick(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    match plan_pick(st, ticket, player, cmd, now) {
        Ok(stage) => commit_player_stage(st, (player, op, now, digest), stage),
        Err(e) => {
            let saved = st.seal_not_executed(player, op, digest, Refusal::from_error(&e));
            st.online.sessions.disconnected(player, now);
            saved?;
            Err(crate::RequestError::Rejected.into())
        }
    }
}

fn plan_pick(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    player: PlayerId,
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<mw_mod_player::PlayerStage> {
    let AuthorityCommand::PickBlock {
        pos,
        with_data,
        slot,
    } = *cmd
    else {
        bail!("not a pick block command");
    };
    ensure!(usize::from(slot) < HOTBAR, "pick slot out of range");
    let chunk = super::super::command::chunk_of_block(&pos);
    st.grants
        .authorize(ticket, chunk)
        .context("chunk access denied")?;
    st.ensure_player(player, ticket, now)?;
    let core = st.players.core(player).context("player missing")?;
    let creative = core.mode == Mode::Creative;
    if with_data && !creative {
        bail!("带数据选取仅在创造模式可用");
    }
    let feet = st
        .player_feet(player)
        .or_else(|| st.players.core(player).map(|c| c.pose.pos))
        .context("player pose missing")?;
    let eye = [
        feet[0],
        feet[1] + f64::from(mw_player::PlayerConfig::default().eye_height),
        feet[2],
    ];
    let reach = if creative {
        CREATIVE_PICK_REACH
    } else {
        block_reach()
    };
    check_reach(eye, pos, reach).map_err(|_| anyhow!("target out of reach"))?;
    let (_, terrain) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("terrain missing")?;
    let loaded = terrain
        .chunks
        .get(&chunk)
        .context("target chunk not loaded")?;
    let cell = BlockPos::new(pos[0], pos[1], pos[2]);
    let block_id = loaded.get(cell.local());
    let block_name = st
        .catalog
        .block_table
        .spec(block_id)
        .map(|s| s.name.clone())
        .context("target block missing")?;
    let items = st.players.reg.clone();
    let item_key = mw_sandbox::mapping::item_for_block(&items, &block_name)
        .context("target block has no pick item")?;
    let item_id = items
        .id(&item_key)
        .context("target pick item missing from registry")?;
    if !creative {
        return plan_survival_pick(st, player, item_id);
    }
    let mut data: Vec<(String, Vec<u8>)> = Vec::new();
    let mut count = items.max_stack(item_id);
    if with_data {
        if let Some(chest) = st.chests.containers.get(pos) {
            ensure!(
                st.chests.containers.locks.allows(pos, player.0),
                "目标容器已上锁，无法复制载荷"
            );
            let encoded = encode_container_payload(&items, chest)?;
            data.push((PICK_BLOCK_KEY.to_owned(), block_name.into_bytes()));
            data.push((PICK_CONTAINER_KEY.to_owned(), encoded));
            data.sort_by(|a, b| a.0.cmp(&b.0));
            count = 1;
        }
    }
    let key = ResKey::new(item_key, data);
    creative_pick_stage(&items, core, player.0, slot, &key, count)
        .map_err(|r| anyhow!("pick rejected: {r:?}"))
}

fn plan_survival_pick(
    st: &AuthorityState,
    player: PlayerId,
    item_id: mw_items::ItemId,
) -> Result<mw_mod_player::PlayerStage> {
    let core = st.players.core(player).context("player missing")?;
    Ok(survival_pick_stage(
        st.players.registry(),
        core,
        player.0,
        item_id,
    ))
}

#[cfg(test)]
mod pick_tests;
