//! 照明棒头：在点中方块的顶面立一支火把。

use super::{chunk_of, op, stage, BlockId};
use crate::authority::exec_act::Planned;
use crate::authority::fishing::Used;
use crate::authority::state::AuthorityState;
use anyhow::{anyhow, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::reach::{check_aim, Sight};
use mw_actions::Outcome;
use mw_coord::Coord;
use mw_items::Inventory;
use mw_runtime::action::Ledger;
use mw_sandbox::wand::{self, Focus};
use mw_session::PlayerId;

/// 手持照明棒头点实心方块顶面、上面空着时接手：扣炽谐质，立一支火把。
pub(super) fn light(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    main: &Inventory,
    slot: usize,
    pos: [Coord; 3],
) -> Result<Option<Used>> {
    let Some(edit) = wand::spend(views.player.registry(), main, slot, Focus::Light) else {
        return Ok(None);
    };
    let [x, y, z] = pos;
    let above = [x, y + 1, z];
    let torch = st
        .catalog
        .block_names
        .iter()
        .position(|n| n == "base:torch");
    let free = views.terrain.block(above) == Some(BlockId(0));
    let (Some(torch), true, true) = (torch, free, views.terrain.solid(pos)) else {
        return Ok(None);
    };
    let eye = views.eye(player.0).context("player missing")?;
    check_aim(eye, pos, Sight::Block, &|p| {
        p == pos || views.terrain.solid(p)
    })
    .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let mut stages = BaseStages {
        player: stage(views, player, vec![op(views, main, edit)?])?,
        ..BaseStages::default()
    };
    let torch = BlockId(u32::try_from(torch).context("torch id")?);
    stages.terrain.set(above, torch);
    Ok(Some(Used::Commit(Box::new(Planned {
        outcome: Outcome {
            stages,
            ledger: Ledger::default(),
            pins: Vec::new(),
            touched: Vec::new(),
            output: Vec::new(),
            handoff: None,
        },
        chunk: chunk_of(above),
    }))))
}
