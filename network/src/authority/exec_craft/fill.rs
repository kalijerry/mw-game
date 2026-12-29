//! 服务端权威执行 `AuthorityCommand::FillGrid`：同步复核 `locks.allows(pos, player)`、
//! 按权威背包与可达容器经 `mw_actions::base::run_base` 原子规划并提交；失败零修改回滚。

use super::reject;
use crate::authority::act_terrain::LocalTerrain;
use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::exec_act::Planned;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, Result};
use mw_actions::base::{run_base, BaseStages, BaseViews};
use mw_actions::{Action, Outcome, Request};
use mw_items::fill_plan::FillMode;
use mw_mod_containers::fill_pull::MAX_FILL_CONTAINERS;
use mw_runtime::action::Stage;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::ChunkPos;

pub(super) fn run_fill_grid(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    let outcome = match plan_fill_grid(st, ticket, (player, op), cmd, now) {
        Ok(outcome) => outcome,
        Err(e) => return reject(st, who, now, &e),
    };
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

fn plan_fill_grid(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    (player, op): (PlayerId, OpId),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<Outcome<BaseStages>> {
    let AuthorityCommand::FillGrid {
        recipe_id,
        dim,
        mode,
        containers,
    } = cmd
    else {
        bail!("not a fill grid command");
    };
    let mode = FillMode::from_code(*mode).ok_or_else(|| anyhow!("bad fill mode"))?;
    if containers.len() > MAX_FILL_CONTAINERS {
        bail!("too many containers");
    }
    st.ensure_player(player, ticket, now)?;
    // 未显式指定候选容器时，由服务端按触达范围与锁权限筛选可用箱子；显式名单仍严格复核锁权限。
    let resolved;
    let containers = if containers.is_empty() {
        resolved = super::nearby::discover(st, player);
        &resolved
    } else {
        for &pos in containers {
            if !st.chests.containers.locks.allows(pos, player.0) {
                bail!("container locked");
            }
        }
        containers
    };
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
    let boxes = st.chests.snap(containers);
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
        action: Action::FillGrid {
            recipe_id: recipe_id.clone(),
            dim: *dim,
            mode,
            containers: containers.clone(),
        },
        expect: Vec::new(),
    };
    run_base(&views, &req).map_err(|r| anyhow!("rejected: {r:?}"))
}
