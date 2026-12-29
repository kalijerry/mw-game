//! 音符盒意图处理与同维邻近玩家状态行编码。

use super::NoteHost;
use crate::authority::command::{chunk_of_block, AuthorityCommand, CommandReceipt};
use crate::authority::exec_blocks::reaches;
use crate::authority::recovery::Refusal;
use crate::authority::state::AuthorityState;
use anyhow::{anyhow, bail, ensure, Context, Result};
use mw_circuit::{Cell, NoteEvent};
use mw_coord::Coord;
use mw_mod_player::PlayerRead;
use mw_player::Posture;
use mw_session::{Digest, OpId, PlayerId};
use std::fmt::Write;

/// 意图系统名：左键敲击发声等无需改方块地形的操作走此入口。
pub(in crate::authority) const SYSTEM: &str = "note_block";
/// 音符盒听觉同步半径（格），与客户端音效注册最大听距一致。
pub(in crate::authority) const HEAR_RADIUS: f64 = 48.0;
/// 状态文本中最多附带的近期音符事件条数。
const MAX_STATUS_NOTES: usize = 12;
/// 状态文本保留事件的游戏时间窗口（毫秒）。
const STATUS_TTL_MS: u64 = 5_000;

fn within_range(cell: Cell, feet: [f64; 3], radius: f64) -> bool {
    let limit = radius as i128 + 2;
    let mut dist_sq = 0.0;
    for k in 0..3 {
        let feet_cell = feet[k].floor() as Coord;
        let diff = i128::from(cell[k]) - i128::from(feet_cell);
        if diff.unsigned_abs() > limit as u128 {
            return false;
        }
        let d = (diff as f64 + 0.5) - (feet[k] - feet_cell as f64);
        dist_sq += d * d;
    }
    dist_sq <= radius * radius
}

fn parse_cell_arg(arg: &str) -> Result<Cell> {
    let mut parts = arg.split(',');
    let x = parts
        .next()
        .context("missing x")?
        .trim()
        .parse::<Coord>()
        .context("bad x")?;
    let y = parts
        .next()
        .context("missing y")?
        .trim()
        .parse::<Coord>()
        .context("bad y")?;
    let z = parts
        .next()
        .context("missing z")?
        .trim()
        .parse::<Coord>()
        .context("bad z")?;
    ensure!(parts.next().is_none(), "extra coords");
    Ok([x, y, z])
}

/// 执行 `system == "note_block"` 的意图命令（`play` 左键敲击发声，`tune` 右键调音）。
/// 失败路径按 `exec_intent` 惯例封存拒绝回执并收口断连状态，避免操作号停留在 `InFlight`。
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
    st.ensure_player(player, ticket, now)?;
    let cell = parse_cell_arg(arg)?;
    let snap = st.players.snap_pose(player, st.player_pose(player));
    let core = snap.core(player.0).context("player missing")?;
    let posture = Posture::of(snap.crouching(player.0), snap.prone(player.0));
    let bonus = core.active().loadout(snap.registry()).reach_bonus();
    ensure!(reaches(core.pose.pos, posture, cell, bonus), "out of reach");
    let chunk = chunk_of_block(&cell);
    match verb.as_str() {
        "play" => {
            st.strike_note_block(cell);
        }
        "tune" => {
            st.grants
                .can_edit(ticket, chunk)
                .ok_or_else(|| anyhow!("chunk access denied"))?;
            ensure!(
                st.claims_allow_edit(player, cell),
                "claim permission denied"
            );
            ensure!(st.tune_note_block(cell).is_some(), "not a note block");
        }
        other => bail!("unknown note_block verb: {other}"),
    }
    Ok(CommandReceipt {
        chunk,
        revision: 0,
        placements: 0,
    })
}

/// 将本维度内、该玩家听觉半径内的近期音符演奏事件编码进状态同步行。
pub(in crate::authority) fn status_lines(st: &AuthorityState, player: PlayerId) -> String {
    let host: &NoteHost = &st.dim.circuit.notes;
    if host.events.is_empty() || st.route.dims.current(player).dim != st.route.cur_dim {
        return String::new();
    }
    let Some(feet) = st.player_pose(player).map(|p| p.feet) else {
        return String::new();
    };
    let now_ms = st.dim.world.now_ms();
    let mut picked: Vec<&NoteEvent> = host
        .events
        .iter()
        .rev()
        .filter(|e| now_ms.saturating_sub(e.at_ms) <= STATUS_TTL_MS)
        .filter(|e| within_range(e.cell, feet, HEAR_RADIUS))
        .take(MAX_STATUS_NOTES)
        .collect();
    picked.reverse();
    let mut out = String::new();
    for ev in picked {
        let [x, y, z] = ev.cell;
        let _ = write!(
            out,
            "\nnote {} {} {} {x} {y} {z}",
            ev.seq,
            ev.voice.key(),
            ev.pitch.value()
        );
    }
    out
}
