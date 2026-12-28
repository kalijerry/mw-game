//! 砂轮只改变背包。按服务端手持格和物品表试扣一件，再试放整粉和碎粉，整批提交。

use crate::authority::exec_act::Planned;
use crate::authority::fishing::Used;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::CommandReceipt;
use anyhow::{anyhow, bail, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::reach::{check_aim_within, terrain_sight, Sight};
use mw_actions::Outcome;
use mw_coord::Coord;
use mw_mod_player::Op;
use mw_runtime::{Ledger, ResKey};
use mw_session::PlayerId;
use mw_world::BlockPos;

pub(in crate::authority) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
    expect_rev: u64,
) -> Result<Option<Used>> {
    let name = views
        .terrain
        .block(pos)
        .and_then(|b| st.catalog.block_names.get(b.0 as usize));
    if name.map(String::as_str) != Some(mw_packs::GRINDSTONE) {
        return Ok(None);
    }
    let eye = views.eye(player.0).context("player missing")?;
    let aim = [pos];
    let boxes = terrain_sight(views.terrain, &aim);
    check_aim_within(views.reach(player.0), eye, pos, Sight::Block, &boxes)
        .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let chunk = BlockPos::new(pos[0], pos[1], pos[2]).chunk();
    if expect_rev != 0 && views.terrain.chunk_rev([chunk.x, chunk.y, chunk.z]) != Some(expect_rev) {
        bail!("stale chunk revision");
    }
    let active = views
        .player
        .core(player.0)
        .context("player missing")?
        .active();
    let reg = views.player.registry();
    let input = active
        .held()
        .filter(|stack| stack.data.is_none())
        .map(|s| reg.get(s.item).key.as_str());
    let Some((key, outputs)) =
        input.and_then(|key| Some((key, mw_packs::grindstone_products(key)?)))
    else {
        return hint(st, player, chunk, "手持矿石或锭，右键砂轮研磨一件。");
    };
    let mut ops = vec![Op::TakeSlot {
        slot: u16::try_from(active.selected).context("slot")?,
        key: ResKey::plain(key),
        count: 1,
    }];
    for (name, count) in outputs {
        if reg.id(&name).is_none() {
            return hint(st, player, chunk, "此材料没有可用的研磨产物。");
        }
        ops.push(Op::Give {
            key: ResKey::plain(name),
            count,
        });
    }
    let Ok(stage) = st.players.plan_all(player, ops) else {
        return hint(st, player, chunk, "背包放不下全部研磨产物，原料已保留。");
    };
    let stages = BaseStages {
        player: stage,
        ..Default::default()
    };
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

fn hint(
    st: &mut AuthorityState,
    player: PlayerId,
    chunk: mw_world::ChunkPos,
    message: &str,
) -> Result<Option<Used>> {
    st.online.chat.tell(player, message.into())?;
    let (revision, terrain) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("terrain unavailable")?;
    Ok(Some(Used::Quiet(CommandReceipt {
        chunk,
        revision,
        placements: terrain.placements,
    })))
}
