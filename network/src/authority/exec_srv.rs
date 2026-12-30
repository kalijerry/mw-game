//! 服务端斜杠命令（`MWX1`）鉴权、幂等执行与回执生成逻辑。

use super::handoff::Ledger;
use super::srv_cmd::{ServerCommand, ServerCommandOutcome, ServerCommandReceipt};
use super::state::AuthorityState;
use anyhow::{anyhow, bail, Context, Result};
use mw_session::{Admit, OpId, Phase, PlayerId};

mod setblock;
pub(super) mod target;
use setblock::run_setblock;

pub(super) fn execute_server_command(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    op: OpId,
    raw_line: &str,
    cmd: &ServerCommand,
) -> Result<ServerCommandReceipt> {
    let (player, generation) = st
        .grants
        .authorize_any(ticket)
        .context("command access denied")?;
    let required = cmd.required_perm();
    let hosting = required.host_grantable() && st.grants.is_host(player) && st.creative(player);
    if !hosting && !st.grants.has_command(player, required) {
        bail!("command permission denied: {}", required.as_str());
    }
    if let Some(chunk) = cmd.target_chunk() {
        st.grants
            .can_edit(ticket, chunk)
            .context("chunk access denied")?;
    }
    let now = st.server.started.elapsed().as_millis() as u64;
    st.online.active_players.insert(player, now);
    let mut digest_input = Vec::with_capacity(4 + 8 + raw_line.len());
    digest_input.extend_from_slice(b"MWX1");
    digest_input.extend_from_slice(&generation.to_le_bytes());
    digest_input.extend_from_slice(raw_line.as_bytes());
    let digest = mw_session::digest(&digest_input);

    st.online.srv_sessions.expire(player, now);
    if matches!(
        st.online.srv_sessions.phase(player),
        Phase::Suspended { .. }
    ) {
        st.online
            .srv_sessions
            .resume(player, generation, 0, now, 0)
            .map_err(|_| anyhow!("resume denied"))?;
    } else {
        st.online.srv_sessions.secure_verified(player);
        st.online
            .srv_sessions
            .authenticated(player, generation)
            .map_err(|_| anyhow!("login denied"))?;
    }
    let replay = match st.online.srv_sessions.submit(player, op, digest) {
        Ok(Admit::New) => None,
        Ok(Admit::Replay(receipt)) => Some(ServerCommandReceipt::decode(&receipt.to_bytes())?),
        Ok(Admit::InFlight) => {
            st.online.srv_sessions.disconnected(player, now);
            return Err(crate::RequestError::Busy.into());
        }
        Ok(Admit::Stale { .. }) => {
            st.online.srv_sessions.disconnected(player, now);
            return Err(crate::RequestError::ResyncRequired.into());
        }
        _ => {
            st.online.srv_sessions.disconnected(player, now);
            bail!("command rejected or conflicted");
        }
    };
    if let Some(receipt) = replay {
        st.online.srv_sessions.disconnected(player, now);
        return Ok(receipt);
    }
    let res = run_inner(st, player, ticket, (op, digest, now), cmd);
    let receipt = match res {
        Ok(r) => r,
        Err(err) => {
            st.online.srv_sessions.abort(player, op);
            st.online.srv_sessions.disconnected(player, now);
            return Err(err);
        }
    };
    let encoded = receipt.encode()?;
    st.online
        .srv_sessions
        .commit(player, op, encoded)
        .map_err(|_| anyhow!("session commit failed"))?;
    st.online.srv_sessions.disconnected(player, now);
    Ok(receipt)
}

fn run_inner(
    st: &mut AuthorityState,
    player: PlayerId,
    ticket: &[u8; 32],
    ctx: (OpId, mw_session::Digest, u64),
    cmd: &ServerCommand,
) -> Result<ServerCommandReceipt> {
    let who = (player, ctx.0, ctx.2, ctx.1);
    match cmd {
        ServerCommand::SetBlock { pos, block } => run_setblock(st, who, *pos, block),
        ServerCommand::Give {
            item,
            count,
            ench,
            access,
        } => {
            let now = st.world.now_ms();
            st.ensure_player(
                player,
                ticket,
                st.server.started.elapsed().as_millis() as u64,
            )?;
            let stage = st
                .players
                .plan_give_with(player, item, *count, ench.as_deref(), access)?;
            // 先落日志再提交：玩家域提交不可失败，修订加一即回执里的新修订。
            let bump = u64::from(!mw_runtime::action::Stage::is_empty(&stage));
            let receipt = ServerCommandReceipt {
                outcome: ServerCommandOutcome::Applied,
                revision: st.players.rev(player) + bump,
                chunk: None,
                message: format!("gave {item} x{count}"),
            };
            let parts: Vec<_> = st.player_part(player, &stage).into_iter().collect();
            st.log_parts(
                Ledger::Server,
                who,
                mw_journal::Handoff::None,
                parts,
                &receipt.encode()?,
            )?;
            let revision = st.players.commit_player(player, stage, now);
            debug_assert_eq!(revision, receipt.revision);
            Ok(receipt)
        }
        ServerCommand::Cheat(c) => super::exec_cheats::run(st, player, ticket, who, *c),
        ServerCommand::For { who: to_whom, cmd } => {
            target::run(st, player, ticket, who, to_whom, cmd)
        }
        ServerCommand::TpTo { who: to_whom, to } => target::teleport(st, who, to_whom, to),
        ServerCommand::SpectateTp { target: dest } => target::spectate_teleport(st, who, dest),
        ServerCommand::Dim { dim } => run_dim(st, player, ticket, who, dim),
        ServerCommand::Kill => super::exec_kill::run_kill(st, player, ticket, who),
        ServerCommand::Waypoint(line) => super::waypoints::run(st, player, line),
        ServerCommand::Dock(pick) => super::docks::run(st, player, *pick),
        ServerCommand::Claim(line) => super::claims::run(st, player, line),
        ServerCommand::Gate { line, write } => {
            super::pack_wire::gates::run(st, player, line, *write)
        }
        ServerCommand::WebPair => super::web_step::run_webpair(st, player),
        ServerCommand::Sculpt { args } => {
            super::sculpt::execute_sculpt(st, player, ticket, who, args)
        }
        ServerCommand::Forceload(op) => super::srv_cmd_forceload::execute_forceload(st, player, op),
        ServerCommand::Tick(op) => super::srv_cmd::hold::run(st, player, *op),
        ServerCommand::Quests(op) => super::srv_cmd::quests::run(st, player, *op),
        ServerCommand::Summon(cmd) => super::srv_cmd::summon::run(st, player, cmd),
        ServerCommand::Shell(power) => super::exec_deck::plate::run_shell(st, player, *power),
        ServerCommand::Locate(target) => super::srv_cmd::extra::run_locate(st, player, *target),
        ServerCommand::Difficulty(diff) => super::srv_cmd::extra::run_difficulty(st, *diff),
        ServerCommand::Gamerule { rule, value } => {
            super::srv_cmd::gamerule::run(st, player, rule, *value)
        }
        ServerCommand::Msg { target, text } => {
            super::srv_cmd::msg::run_msg(st, player, target, text)
        }
        ServerCommand::TeamMsg { text } => super::srv_cmd::msg::run_teammsg(st, player, text),
        ServerCommand::Tp { pos } => {
            let rev = st
                .server
                .srv_world
                .teleport_revision
                .checked_add(1)
                .context("teleport revision exhausted")?;
            let limit_f32 = mw_world::HORIZONTAL_LIMIT_F32 as f64;
            anyhow::ensure!(
                pos.iter().all(|v| v.is_finite())
                    && mw_world::in_horizontal_bounds_f64(pos[0], pos[2])
                    && pos[0].abs() <= limit_f32
                    && pos[2].abs() <= limit_f32,
                "teleport coordinates out of range"
            );
            super::presence::arrive(st, player, *pos)?;
            st.server.srv_world.teleport_revision = rev;
            Ok(ServerCommandReceipt {
                outcome: ServerCommandOutcome::Applied,
                revision: rev,
                chunk: None,
                message: format!("teleported to {:.2} {:.2} {:.2}", pos[0], pos[1], pos[2]),
            })
        }
        ServerCommand::Time(time_op) => {
            let (revision, message) = st.wildlife.adjust_time(*time_op)?;
            Ok(ServerCommandReceipt {
                outcome: ServerCommandOutcome::Applied,
                revision,
                chunk: None,
                message,
            })
        }
        ServerCommand::Weather(id) => {
            let revision = st.wildlife.adjust_weather(id)?;
            Ok(ServerCommandReceipt {
                outcome: ServerCommandOutcome::Applied,
                revision,
                chunk: None,
                message: format!("weather set to {id}"),
            })
        }
        admin => super::srv_cmd_admin::execute_admin(st, admin),
    }
}

/// `/dim`：先写交接日志，再切门禁并记下玩家的新维度。不带名字时列出维度；没有的维度由房主新建。
fn run_dim(
    st: &mut AuthorityState,
    player: PlayerId,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, mw_session::Digest),
    dim: &str,
) -> Result<ServerCommandReceipt> {
    if dim.is_empty() {
        return Ok(ServerCommandReceipt {
            outcome: ServerCommandOutcome::Applied,
            revision: st.players.stable_rev(player),
            chunk: None,
            message: format!("dimensions: {}", st.dimension_list()),
        });
    }
    let id = mw_worldgen::dimension::DimensionId::parse(dim).map_err(|e| anyhow!(e))?;
    st.ready_dim(player, &id)?;
    st.ensure_player(player, ticket, who.2)?;
    let receipt = ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: st.players.stable_rev(player) + 1,
        chunk: None,
        message: format!("switched to {dim}"),
    };
    // 离开处只在位姿有效时才有：没有已发布位姿的玩家不记。
    let leave = st.player_feet(player);
    let logged = st.log_dimension(who, dim, leave, &receipt.encode()?)?;
    if let Err(e) = st.route.dims.switch(player, id.clone()) {
        st.void_logged(logged, player, who.1, who.2);
        bail!("dimension switch failed: {e}");
    }
    st.ensure_factory_in(&id)?;
    st.players.change_dimension(player, dim, leave);
    // 位姿作废：客户端按状态 7 重取作用域后，从落点规则给出的位置重新入场。
    st.leave(player);
    Ok(receipt)
}
