//! 对指定玩家执行的指令：认名字、进对方的维度、把结果告诉对方。
//! 权限已按发令人核对过，这里不再看被作用的玩家有没有权限。

use super::run_inner;
use crate::authority::srv_cmd::{
    Destination, ServerCommand, ServerCommandOutcome, ServerCommandReceipt, Target,
};
use crate::authority::state::{refresh_publications, AuthorityState};
use anyhow::{anyhow, bail, ensure, Context, Result};
use mw_cheats::{Cheat, Done};
use mw_session::{Digest, OpId, PlayerId};
use mw_worldgen::dimension::DimensionId;

type Who = (PlayerId, OpId, u64, Digest);

/// `who.0` 是发令人。每名目标按自己的身份走原指令，日志也记在目标名下。
pub(super) fn run(
    st: &mut AuthorityState,
    issuer: PlayerId,
    ticket: &[u8; 32],
    who: Who,
    target: &Target,
    cmd: &ServerCommand,
) -> Result<ServerCommandReceipt> {
    let ids = resolve(st, issuer, target)?;
    each(st, who, ids, None, |st, id| {
        let dim = dim_of(st, id);
        st.in_dim(&dim, |st| {
            let receipt = run_inner(st, id, ticket, (who.1, who.3, who.2), cmd)?;
            refresh_publications(st)?;
            Ok(receipt)
        })?
    })
}

/// `/tp` 到另一名玩家、路标或坐标。
pub(super) fn teleport(
    st: &mut AuthorityState,
    who: Who,
    target: &Target,
    to: &Destination,
) -> Result<ServerCommandReceipt> {
    let issuer = who.0;
    let ids = resolve(st, issuer, target)?;
    let (dim, feet, arrived, label) = match to {
        Destination::Pos(feet) => {
            let [x, y, z] = *feet;
            let label = format!("{x:.2} {y:.2} {z:.2}");
            (dim_of(st, issuer), *feet, None, label)
        }
        Destination::Named(Target::All) => bail!("cannot teleport to @a"),
        Destination::Named(to) => match resolve(st, issuer, to) {
            Ok(found) => {
                let id = found[0];
                let feet = st.joined_feet(id).context("position unknown")?;
                (dim_of(st, id), feet, Some(id), name_of(st, id))
            }
            Err(missing) => {
                let Target::Name(mark) = to else {
                    return Err(missing);
                };
                let dim = dim_of(st, issuer);
                let [x, y, z] = st
                    .packs
                    .waypoints
                    .as_ref()
                    .and_then(|w| w.named(issuer.0, dim.as_str(), mark))
                    .with_context(|| format!("{missing}; no waypoint named {mark} either"))?;
                let feet = [x as f64 + 0.5, y as f64, z as f64 + 0.5];
                (dim, feet, None, mark.clone())
            }
        },
    };
    let ids: Vec<_> = ids.into_iter().filter(|&id| Some(id) != arrived).collect();
    ensure!(!ids.is_empty(), "nobody to teleport");
    let summary = format!("teleported to {label}");
    each(st, who, ids, Some(summary), |st, id| {
        move_to(st, who, id, &dim, feet)?;
        let done = match id == issuer {
            true => format!("teleported to {label}"),
            // 对方的客户端把这行认成指令结果，用自己的语言说一声。
            false => Done::Applied(Cheat::Home).line(),
        };
        Ok(receipt(done))
    })
}

/// 旁观者专用：仅允许处于旁观模式的发令人将自己传送到另一名在线玩家身边。
pub(in crate::authority) fn spectate_teleport(
    st: &mut AuthorityState,
    who: Who,
    dest: &str,
) -> Result<ServerCommandReceipt> {
    let issuer = who.0;
    ensure!(st.spectator(issuer), "only spectators can use /spectatetp");
    let found = resolve(st, issuer, &Target::Name(dest.to_owned()))?;
    let target_id = found[0];
    ensure!(target_id != issuer, "cannot spectate yourself");
    let feet = st.joined_feet(target_id).context("position unknown")?;
    let dim = dim_of(st, target_id);
    let label = name_of(st, target_id);
    move_to(st, who, issuer, &dim, feet)?;
    Ok(receipt(format!("teleported to {label}")))
}

/// 逐个执行。发令人是唯一目标时回原回执；否则汇总，并把各自的结果发给对方。
fn each(
    st: &mut AuthorityState,
    who: Who,
    ids: Vec<PlayerId>,
    // 汇总里写的动作；没给就用对方收到的那行。
    action: Option<String>,
    mut apply: impl FnMut(&mut AuthorityState, PlayerId) -> Result<ServerCommandReceipt>,
) -> Result<ServerCommandReceipt> {
    let issuer = who.0;
    let alone = ids == [issuer];
    let (mut mine, mut others, mut failed) = (None, Vec::new(), Vec::new());
    for id in ids {
        st.server.srv_world.on_behalf = id != issuer;
        let result = apply(st, id);
        st.server.srv_world.on_behalf = false;
        match result {
            Ok(done) if id == issuer => mine = Some(done),
            Ok(done) => {
                others.push((name_of(st, id), done.message.clone()));
                st.online.chat.tell(id, done.message)?;
            }
            Err(e) if alone => return Err(e),
            Err(e) => failed.push(format!("{}: {e}", name_of(st, id))),
        }
    }
    if mine.is_none() && others.is_empty() {
        return Err(anyhow!(clip(failed.join("; "))));
    }
    if others.is_empty() && failed.is_empty() {
        return mine.context("nobody was affected");
    }
    let mut lines = Vec::new();
    if let Some((_, first)) = others.first() {
        let names: Vec<&str> = others.iter().map(|(n, _)| n.as_str()).collect();
        let what = action.unwrap_or_else(|| first.trim_start_matches('/').to_owned());
        lines.push(format!("{what} -> {}", names.join(", ")));
    }
    lines.extend(failed);
    let summary = clip(lines.join("; "));
    match mine {
        // 发令人自己那份要让客户端照做，汇总另发一条。
        Some(mine) => {
            st.online.chat.tell(issuer, summary)?;
            Ok(mine)
        }
        None => Ok(receipt(summary)),
    }
}

/// 把 `id` 送到 `dim` 的 `feet`，不同维度先换过去；坐骑和载具上的人先下来。
fn move_to(
    st: &mut AuthorityState,
    who: Who,
    id: PlayerId,
    dim: &DimensionId,
    feet: [f64; 3],
) -> Result<()> {
    let from = dim_of(st, id);
    let leave = st.joined_feet(id);
    st.in_dim(&from, |st| st.wildlife.set_rider(id.0, None))?;
    if from == *dim {
        return st.in_dim(dim, |st| {
            crate::authority::presence::arrive(st, id, feet)?;
            refresh_publications(st).map(|_| ())
        })?;
    }
    // 换维和 `/dim` 一样：先记日志再切门禁，落点记成对方在目标维度的上次位置，入场时回到那里。
    let logged_as = (id, who.1, who.2, who.3);
    let logged = st.log_dimension(logged_as, dim.as_str(), leave, &[])?;
    if let Err(e) = st.route.dims.switch(id, dim.clone()) {
        st.void_logged(logged, id, who.1, who.2);
        bail!("dimension switch failed: {e}");
    }
    st.ensure_factory_in(dim)?;
    st.players.change_dimension(id, dim.as_str(), leave);
    st.players.remember(id, dim.as_str(), feet);
    st.in_dim(dim, |st| st.decks.saved_players.remove(&id))?;
    st.leave(id);
    Ok(())
}

fn resolve(st: &AuthorityState, issuer: PlayerId, target: &Target) -> Result<Vec<PlayerId>> {
    Ok(match target {
        Target::Me | Target::Nearest => vec![issuer],
        Target::All => st.joined_ids(),
        Target::Name(word) => {
            let online = st.joined_ids();
            let found = online.iter().copied().find(|&id| {
                let named = st.grants.display_name(id);
                named.is_some_and(|n| n.to_lowercase() == word.to_lowercase())
                    || *word == format!("#{}", id.0)
            });
            let Some(id) = found else {
                let names: Vec<_> = online.iter().map(|&id| name_of(st, id)).collect();
                bail!(clip(format!(
                    "no online player named {word} (online: {})",
                    names.join(", ")
                )));
            };
            vec![id]
        }
    })
}

/// 能在指令里打出来的叫法：登记的名字，没有就是 `#编号`。
fn name_of(st: &AuthorityState, id: PlayerId) -> String {
    let named = st.grants.display_name(id);
    named.unwrap_or_else(|| format!("#{}", id.0))
}

fn dim_of(st: &AuthorityState, id: PlayerId) -> DimensionId {
    let dim = st.route.dims.current(id).dim;
    match st.extra_dims().contains(&dim) {
        true => dim,
        false => DimensionId::main(),
    }
}

fn receipt(message: String) -> ServerCommandReceipt {
    ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: 0,
        chunk: None,
        message,
    }
}

/// 回执和聊天都有长度上限。
fn clip(mut text: String) -> String {
    let mut end = text.len().min(400);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    text
}
