//! 挖掘、使用方块与拾取：经 `mw_actions::base::run_base` 核对，再按域提交。
//!
//! 提交顺序：先提交世界里的唯一写者（地形或掉落，一次 `World::submit`，失败时状态未变），
//! 再提交玩家表（已核对的修订不可失败），最后封存会话回执并标脏。
//! 被拒时与背包命令一致：把“未执行”封存在原操作号下，同号重放仍被拒，不会再次挖或拾。

use super::act_terrain::LocalTerrain;
use super::act_views::DropsSnap;
use super::command::{AuthorityCommand, CommandReceipt};
pub(super) use super::exec_act_commit::Planned;
use super::exec_act_commit::{chunk_of_cell, commit_stages};
use super::pack_wire::hooks;
use super::recovery::{Refusal, RefuseRule};
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, Result};
use mw_actions::base::{run_base_dig, BaseViews};
use mw_actions::{face_neighbor, Action, ContainerOp, Request};
use mw_coord::Coord;
use mw_mod_containers::CONTAINERS_ID;
use mw_mod_drops::DROPS_ID;
use mw_mod_player::PlayerRead;
use mw_runtime::action::ScopeKey;
use mw_runtime::action::{Pin, Scope};
use mw_session::{Digest, OpId, PlayerId};
mod check_and_commit_ops;
use check_and_commit_ops::check_and_commit;
#[cfg(test)]
pub(in crate::authority) use check_and_commit_ops::check_use_terrain;

/// 已通过票据与会话准入的挖掘、使用与拾取命令。拒绝时状态未变，结论封存为未执行。
pub(super) fn run_act(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    (cmd, chain, sneak): (&AuthorityCommand, bool, Option<bool>),
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    if st.spectator(player) {
        return super::exec_life::settle(
            st,
            who,
            now,
            Err(anyhow!(Refusal::of(RefuseRule::NoAccess))),
        );
    }
    super::farm::plan::begin(st);
    super::hand_use::base_farming::begin(st);
    super::husbandry::plan::begin(st);
    let broken = super::farm::plan::peek_break(st, cmd);
    let pen_broken = super::husbandry::plan::peek_break(st, cmd);
    let xp_before = super::exec_xp::capture(st, player, cmd);
    let mut dug = None;
    let done = match super::chests::portable_storage::handle_cmd(
        st,
        ticket,
        (player, op, now, digest),
        cmd,
    ) {
        Ok(Some(receipt)) => Ok(receipt),
        Ok(None) => check_and_commit(
            st,
            ticket,
            (player, op, now, digest),
            (cmd, chain, sneak),
            &mut dug,
        ),
        Err(e) => Err(e),
    };
    match done {
        Ok(receipt) => {
            if matches!(cmd, AuthorityCommand::Break { .. }) {
                super::hand_use::post::on_break(st, cmd);
                if let Err(e) = super::mainline::combat_boss::on_block_broken(st, cmd) {
                    eprintln!("mw-network: mainline crystal sync skipped: {e:#}");
                }
            }
            if matches!(cmd, AuthorityCommand::Break { .. }) && !st.creative(player) {
                st.life.diets.record_activity(
                    player.0,
                    mw_mod_diet::Activity {
                        blocks_broken: 1,
                        ..Default::default()
                    },
                );
            }
            super::exec_xp::settle(st, player, xp_before, dug.as_ref());
            if let Some(dug) = &dug {
                super::exec_act_commit::after_dig(st, player, dug)?;
            }
            super::farm::plan::settle(st, broken, st.world.now_ms());
            super::hand_use::base_farming::settle(st);
            super::farm::plan::adopt_saplings(st, cmd, st.world.now_ms());
            super::husbandry::plan::settle(st, player, pen_broken);
            let saved = st
                .online
                .sessions
                .commit(player, op, receipt.encode().to_vec())
                .map_err(|_| anyhow!("session commit failed"));
            st.online.sessions.disconnected(player, now);
            saved?;
            Ok(receipt)
        }
        Err(e) => {
            let why = Refusal::from_error(&e);
            let saved = st.seal_not_executed(player, op, digest, why);
            st.online.sessions.disconnected(player, now);
            saved?;
            Err(crate::RequestError::Rejected.into())
        }
    }
}
