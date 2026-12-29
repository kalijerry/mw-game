//! 手持门地址簿右键：只读列出已登记的门地址、链路相位、能量与货运状态。
//! 不改世界、不扣地址簿。

use crate::authority::fishing::Used;
use crate::authority::pack_wire::gates::summary_lines;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::CommandReceipt;
use anyhow::{Context, Result};
use mw_actions::base::BaseViews;
use mw_coord::{coord, Coord};
use mw_session::PlayerId;
use mw_world::{ChunkPos, CHUNK_SIZE};

pub(super) const ITEM_KEY: &str = "gate_address_book";

/// 主手拿着地址簿右键时接手；只读回话，不改世界、不扣物品。
pub(in crate::authority) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
) -> Result<Option<Used>> {
    let core = views.player.core(player.0).context("player missing")?;
    let holding = core
        .active()
        .held()
        .is_some_and(|s| views.player.registry().get(s.item).key == ITEM_KEY);
    if !holding {
        return Ok(None);
    }
    for line in summary_lines(st) {
        st.online.chat.tell(player, line)?;
    }
    let [x, y, z] = pos.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    let (revision, t) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("terrain unavailable")?;
    Ok(Some(Used::Quiet(CommandReceipt {
        chunk: ChunkPos::new(x, y, z),
        revision,
        placements: t.placements,
    })))
}
