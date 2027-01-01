//! 跃迁珍珠投掷意图入口：无需假方块坐标、无需改动线协议，统一复用 `AuthorityCommand::Intent`。

use super::view::chunk_of_f64;
use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::presence::motion;
use crate::authority::recovery::Refusal;
use crate::authority::state::AuthorityState;
use anyhow::{anyhow, bail, ensure, Context, Result};
use mw_mod_player::PlayerRead;
use mw_session::{Digest, OpId, PlayerId};

/// 跃迁珍珠意图系统名。
pub(in crate::authority) const SYSTEM: &str = "mobility";
/// 投掷跃迁珍珠的意图动词。
pub(in crate::authority) const VERB_THROW: &str = "throw_warp_pearl";

/// 解析 `dx,dy,dz` 毫单位方向向量；空串时改用权威端当前位姿的朝向。
fn parse_dir_arg(arg: &str, yaw: f32, pitch: f32) -> Result<[f32; 3]> {
    let trimmed = arg.trim();
    if trimmed.is_empty() {
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        return Ok([sy * cp, sp, -cy * cp]);
    }
    let mut parts = trimmed.split(',');
    let mut raw = [0i32; 3];
    for slot in &mut raw {
        *slot = parts
            .next()
            .context("missing direction component")?
            .trim()
            .parse::<i32>()
            .context("bad direction component")?;
    }
    ensure!(parts.next().is_none(), "extra direction components");
    ensure!(raw != [0, 0, 0], "zero warp pearl direction");
    Ok(raw.map(|v| v as f32 / 1_000.0))
}

/// 执行 `system == "mobility"` 意图；失败时按 `exec_intent` 惯例封存拒绝回执。
pub(in crate::authority) fn run_intent(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    match apply_intent(st, ticket, player, cmd, now) {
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
        Err(why) => {
            let refusal = Refusal::from_error(&why);
            let saved = st.seal_not_executed(player, op, digest, refusal);
            st.online.sessions.disconnected(player, now);
            saved?;
            Err(crate::RequestError::Rejected.into())
        }
    }
}

fn apply_intent(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    player: PlayerId,
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let AuthorityCommand::Intent { verb, arg, .. } = cmd else {
        bail!("not an intent command");
    };
    ensure!(verb == VERB_THROW, "unknown mobility verb: {verb}");
    st.ensure_player(player, ticket, now)?;
    ensure!(!st.spectator(player), "spectator cannot throw warp pearl");
    let pose = st.player_pose(player).context("player pose missing")?;
    let snap = st.players.snap_pose(player, Some(pose));
    let _core = snap.core(player.0).context("player missing")?;
    let eye_h = motion::eye_height(&pose);
    let origin = [pose.feet[0], pose.feet[1] + eye_h, pose.feet[2]];
    let dir = parse_dir_arg(arg, pose.yaw, pose.pitch)?;
    let pid = st.throw_warp_pearl(player, origin, dir)?;
    Ok(CommandReceipt {
        chunk: chunk_of_f64(origin),
        revision: pid,
        placements: 0,
    })
}
