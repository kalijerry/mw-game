//! 拿条痕板敲地面认矿。规则在 `mw_sandbox::assay`，这里只核对触达并回话。

use super::campfire::{block_at, terrain};
use crate::authority::fishing::Used;
use crate::authority::state::AuthorityState;
use crate::authority::CommandReceipt;
use anyhow::{anyhow, Context, Result};
use mw_actions::base::BaseViews;
use mw_actions::reach::{check_aim, Sight};
use mw_coord::Coord;
use mw_sandbox::assay::{assay, describe, STREAK_PLATE};
use mw_session::PlayerId;
use mw_world::{BlockId, BlockPos};

/// 手持条痕板点实心方块时接手；其余返回 `None`。
pub(in crate::authority) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
) -> Result<Option<Used>> {
    let core = views.player.core(player.0).context("player missing")?;
    let Some(held) = core.active().held() else {
        return Ok(None);
    };
    if views.player.registry().get(held.item).key != STREAK_PLATE || !views.terrain.solid(pos) {
        return Ok(None);
    }
    let eye = views.eye(player.0).context("player missing")?;
    check_aim(eye, pos, Sight::Block, &|p| {
        p == pos || views.terrain.solid(p)
    })
    .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let snap = terrain(st)?;
    let found = assay(
        |name| {
            let index = st.catalog.block_names.iter().position(|n| n == name);
            index.and_then(|i| u32::try_from(i).ok()).map(BlockId)
        },
        |p: BlockPos| block_at(snap, [p.x, p.y, p.z]),
        BlockPos::new(pos[0], pos[1], pos[2]),
    );
    let placements = snap.placements;
    st.online.chat.tell(player, describe(found))?;
    let chunk = BlockPos::new(pos[0], pos[1], pos[2]).chunk();
    let (revision, _) = st
        .world
        .snapshot_of::<crate::authority::terrain::TerrainSnapshot>(
            crate::authority::terrain::TERRAIN_ID,
        )
        .context("terrain unavailable")?;
    Ok(Some(Used::Quiet(CommandReceipt {
        chunk,
        revision,
        placements,
    })))
}
