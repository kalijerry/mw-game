//! 权威勘测与定向：右键手持勘测探头或已知矿石，核对触达和容器锁。

use crate::authority::fishing::Used;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::CommandReceipt;
use anyhow::{anyhow, Context, Result};
use mw_actions::base::BaseViews;
use mw_actions::reach::{check_aim_within, Sight};
use mw_coord::Coord;
use mw_factory_host::{is_deposit_extractor_tool, DEPOSIT_SURVEY_PROBE};
use mw_session::PlayerId;
use mw_world::BlockPos;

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
    let key = &views.player.registry().get(held.item).key;
    let Some(block) = views
        .terrain
        .block(pos)
        .and_then(|b| st.catalog.block_names.get(b.0 as usize))
    else {
        return Ok(None);
    };
    if !is_deposit_extractor_tool(block, key) {
        return Ok(None);
    }
    if !st.claims_allow_edit(player, pos) {
        return Err(anyhow!("没有权限调整此处的萃取塔"));
    }
    if !st.chests.containers.locks.allows(pos, player.0) {
        return Err(anyhow!("容器已上锁"));
    }
    let eye = views.eye(player.0).context("player missing")?;
    check_aim_within(views.reach(player.0), eye, pos, Sight::Block, &|p| {
        if p == pos || views.terrain.solid(p) {
            vec![mw_world::state::Aabb::FULL]
        } else {
            Vec::new()
        }
    })
    .map_err(|r| anyhow!("rejected: {r:?}"))?;

    st.step_factory_slice()?;
    let loader = st.deposit_extractor_loader();
    let now_ms = st.world.now_ms();
    let (revision, terrain) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("terrain unavailable")?;
    let at = BlockPos::new(pos[0], pos[1], pos[2]);
    let receipt = CommandReceipt {
        chunk: at.chunk(),
        revision,
        placements: terrain.placements,
    };
    let state = st.factory.as_mut().context("工厂玩法未启用")?.state_mut();
    let message = if key == DEPOSIT_SURVEY_PROBE {
        let parts = loader.and_then(|loader| {
            loader.survey_deposit_extractor(pos, now_ms, state.industry.items())
        });
        match parts {
            None => "这个维度没有可用的矿床勘测来源。".to_owned(),
            Some(parts) => {
                let count = parts.len();
                let items = state.industry.items();
                match state
                    .process
                    .survey_deposit_extractor(at, parts, |name| items.id(name).map(|id| id.0))
                {
                    Ok(()) => format!("已完成 {count} 种矿床的成分勘测。"),
                    Err(why) => why.to_owned(),
                }
            }
        }
    } else {
        match state.process.focus_deposit_extractor(at, held.item.0) {
            Ok(()) => "已切换萃取塔的定向选择。".to_owned(),
            Err(why) => why.to_owned(),
        }
    };
    let _ = st.online.chat.tell(player, message);
    Ok(Some(Used::Quiet(receipt)))
}
