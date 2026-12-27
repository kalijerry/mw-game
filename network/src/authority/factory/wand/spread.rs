//! 换位、铺设棒头：改哪些格在 `area::wand`，这里扣谐并拼成一次提交。

use super::{chunk_of, op, stage};
use crate::authority::area::wand::plan;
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

/// 手持换位或铺设棒头点方块时接手：谐不够、没料或没有可改的格返回 `None`。
pub(super) fn spread(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    main: &Inventory,
    slot: usize,
    pos: [Coord; 3],
) -> Result<Option<Used>> {
    let reg = views.player.registry();
    let spend = |f| wand::spend(reg, main, slot, f);
    let (edit, swap) = match (spend(Focus::Swap), spend(Focus::Fill)) {
        (Some(edit), _) => (edit, true),
        (_, Some(edit)) => (edit, false),
        _ => return Ok(None),
    };
    let eye = views.eye(player.0).context("player missing")?;
    check_aim(eye, pos, Sight::Block, &|p| {
        p == pos || views.terrain.solid(p)
    })
    .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let core = views.player.core(player.0).context("player missing")?;
    let who = (player, core.pose.pos);
    let Some(change) = plan(st, who, main, pos, swap)? else {
        return Ok(None);
    };
    let mut ops = vec![op(views, main, edit)?];
    ops.extend(change.ops);
    let mut stages = BaseStages {
        player: stage(views, player, ops)?,
        ..BaseStages::default()
    };
    for (cell, block) in change.sets {
        stages.terrain.set(cell, block);
    }
    Ok(Some(Used::Commit(Box::new(Planned {
        outcome: Outcome {
            stages,
            ledger: Ledger::default(),
            pins: Vec::new(),
            touched: Vec::new(),
            output: Vec::new(),
            handoff: None,
        },
        chunk: chunk_of(pos),
    }))))
}
