//! 底座四幕主线权威宿主：单机（`mw-local-host`）与联机（`mw-network`）共用同一份状态与规则。
//!
//! 负责双额外维度挂载、裂隙门点燃与踏入换维、圣所定位器、门座激活、
//! 炽隙守卫与界核守卫纯底座战斗、晶柱破盾、通关账本落盘及只读 HUD 快照查询。

mod cinder_return;
pub(in crate::authority) mod combat_boss;
mod combat_step;
pub(in crate::authority) mod dims;
pub(in crate::authority) mod ledger;
mod locator;
mod pedestal;
mod portal;
mod portal_drops;
#[cfg(test)]
mod portal_drops_tests;
pub(in crate::authority) mod sync;

pub(in crate::authority) use ledger::MainlineHost;
pub(crate) use sync::MAINLINE_REQUEST;
pub use sync::MAX_MAINLINE_BYTES;

use super::command::{AuthorityCommand, CommandReceipt};
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::Result;
use mw_coord::Coord;
use mw_mainline::{
    BLOCK_CINDER_PORTAL, BLOCK_RETURN_PORTAL, BLOCK_RIFT_STONE, BLOCK_SANCTUM_PEDESTAL,
    BLOCK_SANCTUM_PORTAL, ITEM_RIFT_IGNITER, ITEM_SANCTUM_KEY, ITEM_SANCTUM_LOCATOR,
};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockPos, BlockRegistry, ChunkPos, AIR};

/// 主线方块右手使用入口；命中的不是主线交互或物品时返回 `Ok(None)`，由后续钩子或默认规则处理。
pub(in crate::authority) fn use_block(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Result<Option<CommandReceipt>> {
    let AuthorityCommand::Use {
        pos, face, hand: 0, ..
    } = *cmd
    else {
        return Ok(None);
    };
    let player = who.0;
    let held = held_item_key(st, player);
    let held_bare = held
        .as_deref()
        .map(|k| k.strip_prefix("base:").unwrap_or(k));
    let block = block_name_at(st, pos);

    if held_bare == Some(ITEM_SANCTUM_LOCATOR) {
        return locator::use_locator(st, ticket, who, pos).map(Some);
    }
    if held_bare == Some(ITEM_RIFT_IGNITER) && block.as_deref() == Some(BLOCK_RIFT_STONE) {
        return portal::ignite_cinder_portal(st, ticket, who, pos, face).map(Some);
    }
    if held_bare == Some(ITEM_SANCTUM_KEY) && block.as_deref() == Some(BLOCK_SANCTUM_PEDESTAL) {
        return pedestal::light_pedestal(st, ticket, who, pos).map(Some);
    }
    if matches!(
        block.as_deref(),
        Some(BLOCK_CINDER_PORTAL | BLOCK_SANCTUM_PORTAL | BLOCK_RETURN_PORTAL)
    ) {
        let target_block = block.as_deref().unwrap_or_default();
        return portal::use_portal_block(st, ticket, who, pos, target_block).map(Some);
    }
    Ok(None)
}

/// 每拍推进当前维度的主线逻辑：踏入传送门检测、守卫刷出/AI、晶柱状态核对与首领推进。
pub(in crate::authority) fn step_mainline(st: &mut AuthorityState) -> Result<()> {
    let now_ms = st.world.now_ms();
    if st.route.cur_dim.is_main() {
        st.story.mainline.world_ms = now_ms;
    }
    let clock = st.story.mainline.clock();
    portal::step_portals(st, clock)?;
    combat_boss::step_entities(st, clock)?;
    Ok(())
}

/// 取出主线敌怪/首领产生的待结算玩家命中。
pub(in crate::authority) fn take_hits(st: &mut AuthorityState) -> Vec<super::combat::MobHit> {
    std::mem::take(&mut st.story.mainline.pending_hits)
}

/// 玩家当前主手持物的稳定键（未持物或不在场时为 `None`）。
pub(super) fn held_item_key(st: &AuthorityState, player: PlayerId) -> Option<String> {
    let core = st.players.core(player)?;
    let stack = core.active().held()?;
    Some(st.players.registry().get(stack.item).key.clone())
}

/// 读取当前维度已驻留区块的方块名；未加载返回 `None`。
pub(super) fn block_name_at(st: &AuthorityState, pos: [Coord; 3]) -> Option<String> {
    let cell = BlockPos::new(pos[0], pos[1], pos[2]);
    let (_, terrain) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID)?;
    let id = terrain.chunks.get(&cell.chunk())?.get(cell.local());
    if id == AIR {
        return Some("base:air".to_owned());
    }
    st.catalog.block_names.get(id.0 as usize).cloned()
}

/// 检查玩家能否触及且有权编辑目标格（与远行控制台保持同一触达余量）。
pub(super) fn check_use_access(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    pos: [Coord; 3],
) -> Result<(ChunkPos, [f64; 3])> {
    let (player, _, now, _) = who;
    st.ensure_player(player, ticket, now)?;
    let chunk = BlockPos::new(pos[0], pos[1], pos[2]).chunk();
    st.grants
        .can_edit(ticket, chunk)
        .ok_or_else(|| anyhow::anyhow!("chunk access denied"))?;
    anyhow::ensure!(st.claims_allow_edit(player, pos), "claim permission denied");
    let feet = st
        .player_feet(player)
        .ok_or_else(|| anyhow::anyhow!("player missing"))?;
    let reach = f64::from(mw_actions::reach::block_reach()) + 1.0;
    if (0..3).any(|k| (pos[k] as f64 + 0.5 - feet[k]).abs() > reach) {
        anyhow::bail!("out of reach");
    }
    Ok((chunk, feet))
}

/// 构建当前维度地形修订加一的命令回执。
pub(super) fn next_receipt(st: &AuthorityState, chunk: ChunkPos, added: u64) -> CommandReceipt {
    let placed = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .map_or(0, |(_, t)| t.placements);
    let rev = st.world.revision(TERRAIN_ID).unwrap_or(0);
    CommandReceipt {
        chunk,
        revision: if added > 0 { rev + 1 } else { rev },
        placements: placed + added,
    }
}

/// 返回玩家在当前世界里是否处于创造模式。
pub(super) fn is_creative(st: &AuthorityState, player: PlayerId) -> bool {
    st.players
        .state
        .core(player.0)
        .is_some_and(|c| c.mode == mw_mod_player::Mode::Creative)
}

/// 判断方块表是否已登记全部底座主线方块。
#[allow(dead_code)]
pub(super) fn has_mainline_blocks(reg: &dyn BlockRegistry) -> bool {
    mw_mainline::MAINLINE_BLOCKS
        .iter()
        .all(|name| reg.lookup(name).is_some())
}
