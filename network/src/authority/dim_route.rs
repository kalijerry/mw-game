//! 请求按维度进入模拟实例的路由辅助。

use super::srv_cmd::ServerCommand;
use super::state::{refresh_publications, AuthorityState, DimensionState};
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, Result};
use mw_mod_drops::{DropsSnapshot, DROPS_ID};

/// 一条服务端命令从哪个维度执行。作用于指定玩家的要进出对方的维度，从主维度出发。
pub(super) fn command_dim(
    st: &AuthorityState,
    ticket: &[u8; 32],
    cmd: &ServerCommand,
) -> mw_worldgen::dimension::DimensionId {
    match cmd {
        ServerCommand::For { .. } | ServerCommand::TpTo { .. } => {
            mw_worldgen::dimension::DimensionId::main()
        }
        _ => issuer_dim(st, ticket),
    }
}

/// 服务端命令作用在发令玩家当前所在维度；没有实例的维度退回主维度（`/dim` 本身只改玩家）。
pub(super) fn issuer_dim(
    st: &AuthorityState,
    ticket: &[u8; 32],
) -> mw_worldgen::dimension::DimensionId {
    let current = st
        .grants
        .authorize_any(ticket)
        .map(|(player, _)| st.route.dims.current(player).dim);
    match current {
        Some(dim) if st.extra_dims().contains(&dim) => dim,
        _ => mw_worldgen::dimension::DimensionId::main(),
    }
}

fn is_dormant(slot: &DimensionState) -> bool {
    let terrain_empty = slot
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .is_none_or(|(_, t)| t.chunks.is_empty());
    let drops_empty = slot
        .world
        .snapshot_of::<DropsSnapshot>(DROPS_ID)
        .is_none_or(|(_, d)| d.drops.is_empty());
    slot.resident.is_empty()
        && terrain_empty
        && drops_empty
        && slot.load_tickets.is_empty()
        && slot.forced_sim_chunks.effective().is_empty()
        && slot.factory.is_none()
        && slot.decks.is_empty()
        && slot.warp_pearls.is_empty()
        && slot.chests.containers.is_empty()
        && slot.chests.jukebox.records.is_empty()
        && slot.copper_golems.golems.is_empty()
        && slot.copper_golems.chest_ox.is_empty()
        && slot.copper_golems.statues.is_empty()
        && slot.wildlife.is_dormant()
        && slot.circuit.is_dormant()
        && slot.farm.as_ref().is_none_or(|f| f.is_dormant())
        && slot.husbandry.as_ref().is_none_or(|h| h.is_dormant())
        && slot.combat.as_ref().is_none_or(|c| c.is_dormant())
}

fn advance_dormant(slot: &mut DimensionState) -> Result<()> {
    let dt = u64::from(slot.world.tick_ms());
    slot.world
        .advance(dt)
        .map_err(|e| anyhow!("authority step {e:?}"))?;
    let now = slot.world.now_ms();
    slot.wildlife.skip_dormant_to(now);
    if let Some(farm) = &mut slot.farm {
        farm.skip_dormant_to(now);
    }
    if let Some(husbandry) = &mut slot.husbandry {
        husbandry.skip_dormant_to(now);
    }
    if let Some(combat) = &mut slot.combat {
        combat.skip_dormant_to(now);
    }
    Ok(())
}

fn needs_refresh(slot: &DimensionState, drops_enabled: bool, has_bobbers: bool) -> bool {
    let cur_terrain = slot.world.revision(TERRAIN_ID).unwrap_or(0);
    let cur_drops = slot.world.revision(DROPS_ID).unwrap_or(0);
    cur_terrain != slot.last_terrain_rev
        || cur_drops != slot.last_drops_rev
        || (drops_enabled && !slot.drop_feed.is_synced())
        || !slot.published_beams.is_empty()
        || slot.factory.is_some()
        || !slot.chests.jukebox.records.is_empty()
        || has_bobbers
}

/// 额外维度各自走统一的 [`super::tick::step_dimension`] 推进一步；完全休眠的空维度只推进时钟。
pub(super) fn tick_extra(st: &mut AuthorityState) -> Result<()> {
    let occupied = st.route.dims.occupied_extra_dims();
    let has_packs = !st.packs.custom.is_empty();
    let mut active = Vec::new();
    for (dim, slot) in &mut st.route.parked {
        if !has_packs && !occupied.contains(dim) && is_dormant(slot) {
            advance_dormant(slot)?;
        } else {
            active.push(dim.clone());
        }
    }
    for dim in active {
        st.in_dim(&dim, super::tick::step_dimension)??;
    }
    Ok(())
}

/// 刷新需要更新的场景发布缓存，跳过无变化的停放维度。
pub(super) fn refresh_extra(st: &mut AuthorityState) -> Result<()> {
    let drops_enabled = st.catalog.drops_enabled;
    let has_bobbers = !st.tools.angling.replicated_bobbers().is_empty();
    let dirty: Vec<_> = st
        .route
        .parked
        .iter()
        .filter(|(_, slot)| needs_refresh(slot, drops_enabled, has_bobbers))
        .map(|(dim, _)| dim.clone())
        .collect();
    for dim in dirty {
        st.in_dim(&dim, |st| refresh_publications(st).map(|_| ()))??;
    }
    Ok(())
}
