//! 栅栏拴绳右键交互：把玩家牵引的生物拴系到 `base:fence_wood`，或从栅栏取回/解开。

use super::rules::LEASH_ITEM;
use super::LeashTarget;
use crate::authority::command::CommandReceipt;
use crate::authority::death_scatter::table_index;
use crate::authority::fishing::Used;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::writers;
use anyhow::{anyhow, Context, Result};
use mw_actions::base::BaseViews;
use mw_actions::reach::{check_aim, Sight};
use mw_coord::{coord, Coord};
use mw_runtime::action::ResKey;
use mw_session::PlayerId;
use mw_world::{ChunkPos, CHUNK_SIZE};

const FENCE_BLOCK: &str = "base:fence_wood";

/// 右键 `base:fence_wood` 时处理拴绳拴系、取回或解开；无相关拴绳时返回 `Ok(None)`。
pub(in crate::authority) fn plan_fence_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
    expect_rev: u64,
) -> Result<Option<Used>> {
    let is_fence = views
        .terrain
        .block(pos)
        .and_then(|id| st.catalog.block_names.get(id.0 as usize))
        .is_some_and(|name| name == FENCE_BLOCK);
    if !is_fence {
        return Ok(None);
    }
    let holding_leash = views
        .player
        .core(player.0)
        .and_then(|c| c.active().held())
        .is_some_and(|s| {
            let key = views.player.registry().get(s.item).key.as_str();
            key.strip_prefix("base:").unwrap_or(key) == LEASH_ITEM
        });
    let has_held = st
        .dim
        .wildlife
        .ecology()
        .records
        .values()
        .any(|r| r.leash == Some(LeashTarget::Holder(player.0)));
    let has_tied = st
        .dim
        .wildlife
        .ecology()
        .records
        .values()
        .any(|r| r.leash == Some(LeashTarget::Fence(pos)));
    if !has_held && !has_tied {
        return Ok(None);
    }
    let eye = views.eye(player.0).context("player missing")?;
    check_aim(eye, pos, Sight::Block, &|p| {
        p == pos || views.terrain.solid(p)
    })
    .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let [cx, cy, cz] = pos.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    if expect_rev != 0 && views.terrain.chunk_rev([cx, cy, cz]) != Some(expect_rev) {
        anyhow::bail!("stale chunk revision");
    }
    let (revision, placements) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .map(|(rev, t)| (rev, t.placements))
        .context("terrain unavailable")?;
    let creative = st.creative(player);
    let msg = if has_held {
        let moved = st
            .dim
            .wildlife
            .ecology_mut()
            .tie_leashed_to_fence(player.0, pos);
        format!("已将 {moved} 只生物拴系到栅栏")
    } else if holding_leash {
        let moved = st
            .dim
            .wildlife
            .ecology_mut()
            .untie_fence(pos, Some(LeashTarget::Holder(player.0)))
            .len();
        format!("已取回栅栏上的 {moved} 只拴绳生物")
    } else {
        let freed = st.dim.wildlife.ecology_mut().untie_fence(pos, None).len();
        if freed > 0 && !creative {
            if let Some(leash_id) = table_index(st, &ResKey::plain(LEASH_ITEM.to_owned())) {
                let _ = st.land_spoil_as(writers::ECOLOGY, pos, (leash_id, freed as u32));
            }
        }
        format!("已解开栅栏上的 {freed} 只生物")
    };
    let _ = st.online.chat.tell(player, msg);
    Ok(Some(Used::Quiet(CommandReceipt {
        chunk: ChunkPos::new(cx, cy, cz),
        revision,
        placements,
    })))
}
