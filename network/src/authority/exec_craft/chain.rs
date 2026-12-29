//! 服务端权威执行 `AuthorityCommand::ChainCraft`：同步复核 `locks.allows(pos, player)`、
//! 经 `mw_actions::base::run_base` 重跑 `SpacePreflight` 与守恒校验，并合并首件合成经验。

use super::reject;
use crate::authority::act_terrain::LocalTerrain;
use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::exec_act::Planned;
use crate::authority::exec_xp;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, Result};
use mw_actions::base::{run_base, BaseStages, BaseViews};
use mw_actions::{Action, Outcome, Request};
use mw_items::craft_plan::{ChainCraftSpec, ChainStepSpec};
use mw_runtime::action::Stage;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::ChunkPos;

pub(super) fn run_chain_craft(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    let craft_before = st
        .players
        .core(player)
        .map(|c| exec_xp::inv_counts(c.active(), st.players.registry()));
    let mut outcome = match plan_chain_craft(st, ticket, (player, op), cmd, now) {
        Ok(outcome) => outcome,
        Err(e) => return reject(st, who, now, &e),
    };
    // 合并所有实际产出成品的首次合成历练到同一 PlayerStage 事务中。
    if let Some(before) = craft_before {
        exec_xp::merge_craft_xp(st, player, before, &mut outcome.stages.player);
    }
    if Stage::is_empty(&outcome.stages.containers) {
        return crate::authority::exec_inv::commit_player_stage(
            st,
            (player, op, now, digest),
            outcome.stages.player,
        );
    }
    let planned = Planned {
        outcome,
        chunk: ChunkPos::new(0, 0, 0),
    };
    match crate::authority::exec_act_commit::commit(st, (player, op, now, digest), cmd, planned) {
        Ok(receipt) => {
            let saved = st
                .online
                .sessions
                .commit(player, op, receipt.encode().to_vec())
                .map_err(|_| anyhow!("session commit failed"));
            st.online.sessions.disconnected(player, now);
            saved?;
            Ok(receipt)
        }
        Err(e) => reject(st, who, now, &e),
    }
}

fn plan_chain_craft(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    (player, op): (PlayerId, OpId),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<Outcome<BaseStages>> {
    let AuthorityCommand::ChainCraft {
        dim,
        steps,
        containers,
        reuse_held,
    } = cmd
    else {
        bail!("not a chain craft command");
    };
    let mut spec = ChainCraftSpec {
        dim: *dim,
        steps: steps
            .iter()
            .map(|(recipe_id, runs)| ChainStepSpec {
                recipe_id: recipe_id.clone(),
                runs: *runs,
            })
            .collect(),
        containers: containers.clone(),
        reuse_held: *reuse_held,
    };
    spec.validate_bounds()
        .map_err(|e| anyhow!("invalid chain spec: {e:?}"))?;
    st.ensure_player(player, ticket, now)?;
    // 未显式指定候选容器时，由服务端按触达范围与锁权限筛选可用箱子；显式名单仍严格复核锁权限。
    if spec.containers.is_empty() {
        spec.containers = super::nearby::discover(st, player);
    } else {
        for &pos in &spec.containers {
            if !st.chests.containers.locks.allows(pos, player.0) {
                bail!("container locked");
            }
        }
    }
    let snap = st.players.snap_pose(player, st.player_pose(player));
    let terrain = LocalTerrain::gather(
        st.world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .ok_or_else(|| anyhow!("terrain unavailable"))?
            .1,
        &st.catalog.block_table,
        &st.chunk_revs,
        [0; 3],
        [-1; 3],
    );
    let boxes = st.chests.snap(&spec.containers);
    let drops = crate::authority::exec_throw::SpawnView::new(st);
    let views = BaseViews {
        player: &snap,
        terrain: &terrain,
        containers: &boxes,
        drops: &drops,
        gate: &mw_runtime::action::OpenGate,
    };
    let req = Request {
        player: player.0,
        op: op.0,
        now_ms: st.world.now_ms(),
        seq: op.0,
        action: Action::ChainCraft(spec),
        expect: Vec::new(),
    };
    run_base(&views, &req).map_err(|r| anyhow!("rejected: {r:?}"))
}
