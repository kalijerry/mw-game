//! 扳手右键换朝向。潜行拆下在动作那一步就改成挖掘了，见 `tool_use::resolve`。

use crate::authority::exec_act::Planned;
use crate::authority::fishing::Used;
use crate::authority::state::AuthorityState;
use crate::authority::{Refusal, RefuseRule};
use anyhow::{anyhow, bail, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::reach::{check_aim_within, Sight};
use mw_actions::Outcome;
use mw_coord::{coord, Coord};
use mw_mod_terrain::{Intent, TerrainDomain};
use mw_runtime::action::{Domain, Ledger};
use mw_session::PlayerId;
use mw_world::{ChunkPos, CHUNK_SIZE};

/// 主手拿扳手右键点着分朝向的方块时接手；换不了朝向的返回 `None`。
pub(in crate::authority) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
    expect_rev: u64,
) -> Result<Option<Used>> {
    let core = views.player.core(player.0).context("player missing")?;
    let held = core.active().held();
    let key = held.map(|s| views.player.registry().get(s.item).key.as_str());
    if !key.is_some_and(mw_factory_host::is_wrench) {
        return Ok(None);
    }
    let home = mw_mod_terrain::home(views.terrain, pos);
    let Some(block) = views.terrain.block(home) else {
        return Ok(None);
    };
    let turns = st.catalog.block_table.wrench_turns(block);
    if turns.is_empty() {
        return Ok(None);
    }
    let eye = views.eye(player.0).context("player missing")?;
    let boxes = |p: [Coord; 3]| views.terrain.sight_boxes(p);
    check_aim_within(views.reach(player.0), eye, pos, Sight::Block, &boxes)
        .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let [x, y, z] = pos.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    let chunk = ChunkPos::new(x, y, z);
    if expect_rev != 0 && views.terrain.chunk_rev([x, y, z]) != Some(expect_rev) {
        bail!("stale chunk revision");
    }
    // 按顺序找第一个放得下的朝向：长机器转四分之一圈常常放不下，转半圈可以。
    let mut refused = None;
    for next in turns {
        let intent = Intent::Turn {
            pos: home,
            block: next,
            expect: None,
        };
        match TerrainDomain::check(views.terrain, &intent) {
            Ok(checked) => {
                let mut stages = BaseStages::default();
                for (at, id) in checked.plan.sets {
                    if !st.claims_allow_edit(player, at) {
                        bail!(Refusal::of(RefuseRule::NoAccess));
                    }
                    stages.terrain.set(at, id);
                }
                return Ok(Some(Used::Commit(Box::new(Planned {
                    outcome: Outcome {
                        stages,
                        ledger: Ledger::default(),
                        pins: Vec::new(),
                        touched: Vec::new(),
                        output: Vec::new(),
                        handoff: None,
                    },
                    chunk,
                }))));
            }
            Err(why) => refused = Some(why),
        }
    }
    bail!("rejected: {refused:?}")
}
