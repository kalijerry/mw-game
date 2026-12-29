//! 遗迹封门的联机裁决：封门不可挖开，只能手持对应能级的切割工具右键切开。
//! 规则在 `mw_ruins::world_deep_ruins`，与单机同一份。

use crate::authority::exec_act::Planned;
use crate::authority::fishing::Used;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::CommandReceipt;
use anyhow::{anyhow, bail, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::reach::{check_aim_within, Sight};
use mw_actions::Outcome;
use mw_coord::{coord, Coord};
use mw_ruins::world_deep_ruins::cut_door;
use mw_runtime::action::Ledger;
use mw_session::PlayerId;
use mw_world::{ChunkPos, AIR, CHUNK_SIZE};

/// 主手右键点着遗迹封门时接手；不是封门返回 `None`。
pub(in crate::authority) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
    expect_rev: u64,
) -> Result<Option<Used>> {
    let Some(name) = views
        .terrain
        .block(pos)
        .and_then(|b| st.catalog.block_names.get(b.0 as usize))
        .map(String::as_str)
    else {
        return Ok(None);
    };
    let core = views.player.core(player.0).context("player missing")?;
    let held_key = core
        .active()
        .held()
        .map_or("", |s| views.player.registry().get(s.item).key.as_str());
    let Some(result) = cut_door(held_key, name) else {
        return Ok(None);
    };
    let eye = views.eye(player.0).context("player missing")?;
    let boxes = |p: [Coord; 3]| {
        if views.terrain.solid(p) {
            vec![mw_world::state::Aabb::FULL]
        } else {
            Vec::new()
        }
    };
    check_aim_within(views.reach(player.0), eye, pos, Sight::Block, &boxes)
        .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let [x, y, z] = pos.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    let chunk = ChunkPos::new(x, y, z);
    if expect_rev != 0 && views.terrain.chunk_rev([x, y, z]) != Some(expect_rev) {
        bail!("stale chunk revision");
    }
    if let Err(err) = result {
        st.online.chat.tell(player, err.message())?;
        let (revision, t) = st
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain unavailable")?;
        return Ok(Some(Used::Quiet(CommandReceipt {
            chunk,
            revision,
            placements: t.placements,
        })));
    }
    if core.mode == mw_mod_player::Mode::Adventure {
        let allowed = core
            .active()
            .held()
            .is_some_and(|s| views.player.registry().can_destroy(s, name));
        if !allowed {
            bail!(crate::authority::Refusal::of(
                crate::authority::RefuseRule::NoAccess
            ));
        }
    }
    st.online.chat.tell(player, "已切开遗迹封门".into())?;
    let mut stages = BaseStages::default();
    stages.terrain.set(pos, AIR);
    Ok(Some(Used::Commit(Box::new(Planned {
        outcome: Outcome {
            stages,
            ledger: Ledger::default(),
            pins: Vec::new(),
            touched: Vec::new(),
            output: Vec::new(),
            handoff: None,
        },
        chunk,
    }))))
}
