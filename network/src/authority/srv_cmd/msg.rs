//! `/msg`（含 `/tell`、`/whisper`、`/w`）与 `/teammsg`（含 `/tm`）私密聊天指令。
//!
//! 严格经由 `ChatHub::tell` 按单接收者隔离写入，绝不进入公共广播队列，确保第三方玩家不可见。

use super::{ServerCommand, ServerCommandOutcome, ServerCommandReceipt};
use crate::authority::chat::validate_chat_text;
use crate::authority::state::AuthorityState;
use anyhow::{bail, ensure, Result};
use mw_session::PlayerId;

/// 解析 `/msg <player> <message>`（及 `/tell`、`/whisper`、`/w`）。
pub(super) fn parse_msg(args: &[&str]) -> Result<ServerCommand> {
    let [target, rest @ ..] = args else {
        bail!("usage: /msg <player> <message>");
    };
    ensure!(!rest.is_empty(), "usage: /msg <player> <message>");
    let text = validate_chat_text(rest.join(" ").as_bytes())?;
    Ok(ServerCommand::Msg {
        target: (*target).to_owned(),
        text,
    })
}

/// 解析 `/teammsg <message>`（及 `/tm`）。
pub(super) fn parse_teammsg(args: &[&str]) -> Result<ServerCommand> {
    ensure!(!args.is_empty(), "usage: /teammsg <message>");
    let text = validate_chat_text(args.join(" ").as_bytes())?;
    Ok(ServerCommand::TeamMsg { text })
}

fn display_name(st: &AuthorityState, id: PlayerId) -> String {
    st.grants
        .display_name(id)
        .unwrap_or_else(|| format!("#{}", id.0))
}

/// 按名称（忽略大小写）或 `#编号` 解析当前在线目标玩家。
fn resolve_online(st: &AuthorityState, target: &str) -> Result<PlayerId> {
    let online: Vec<PlayerId> = st.online.active_players.keys().copied().collect();
    let matches: Vec<PlayerId> = online
        .iter()
        .copied()
        .filter(|&id| {
            st.grants
                .display_name(id)
                .is_some_and(|n| n.eq_ignore_ascii_case(target))
        })
        .collect();
    match matches.as_slice() {
        [id] => Ok(*id),
        [] => {
            if let Ok(raw) = target.strip_prefix('#').unwrap_or(target).parse::<u64>() {
                let id = PlayerId(raw);
                if st.online.active_players.contains_key(&id) {
                    return Ok(id);
                }
            }
            let mut names: Vec<String> = online
                .iter()
                .take(16)
                .map(|&id| display_name(st, id))
                .collect();
            names.sort();
            bail!(
                "no online player named {target} (online: {})",
                names.join(", ")
            )
        }
        many => {
            let ids: Vec<String> = many.iter().take(8).map(|id| format!("#{}", id.0)).collect();
            bail!("several players named {target}, use {}", ids.join(", "))
        }
    }
}

/// 执行私聊 `/msg`：目标玩家经 `ChatHub::tell` 独收，发送方仅通过指令回执确认。
pub(in crate::authority) fn run_msg(
    st: &mut AuthorityState,
    sender: PlayerId,
    target: &str,
    text: &str,
) -> Result<ServerCommandReceipt> {
    let clean = validate_chat_text(text.as_bytes())?;
    let to = resolve_online(st, target)?;
    ensure!(to != sender, "cannot whisper to yourself");
    let sender_name = display_name(st, sender);
    let target_name = display_name(st, to);
    let line = format!("msg from {sender_name}: {clean}");
    st.online.chat.tell(to, line)?;
    Ok(ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: st.players.stable_rev(sender),
        chunk: None,
        message: format!("msg to {target_name}: {clean}"),
    })
}

/// 执行队伍消息 `/teammsg`：仅投递给发送方所在队伍成员，绝不泄露给队外玩家。
pub(in crate::authority) fn run_teammsg(
    st: &mut AuthorityState,
    sender: PlayerId,
    text: &str,
) -> Result<ServerCommandReceipt> {
    let clean = validate_chat_text(text.as_bytes())?;
    let (team_name, members) = crate::authority::claims::team_members(st, sender)?;
    let sender_name = display_name(st, sender);
    let payload = format!("teammsg {team_name} {sender_name}: {clean}");
    for member in members.into_iter().filter(|&id| id != sender) {
        st.online.chat.tell(member, payload.clone())?;
    }
    Ok(ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: st.players.stable_rev(sender),
        chunk: None,
        message: payload,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::life_tick_tests::{host, P};
    use mw_mod_diet::Intensity;

    #[test]
    fn whisper_reaches_only_target_and_never_third_player() {
        let mut st = host(Intensity::Standard, 20);
        let bob = PlayerId(2);
        let eve = PlayerId(3);
        st.admit_player(bob, None, [1.5, 1.0, 1.5], 0);
        st.admit_player(eve, None, [2.5, 1.0, 1.5], 0);
        st.online.active_players.insert(P, 0);
        st.online.active_players.insert(bob, 0);
        st.online.active_players.insert(eve, 0);

        let receipt = run_msg(&mut st, P, "#2", "secret plan").unwrap();
        assert!(receipt.message.starts_with("msg to #2: secret plan"));
        let bob_msgs = st.online.chat.poll_since(bob, 0, 16).messages;
        assert_eq!(bob_msgs.len(), 1);
        assert!(bob_msgs[0].text.contains("secret plan"));
        assert!(st.online.chat.poll_since(eve, 0, 16).messages.is_empty());
        assert!(st.online.chat.poll_since(P, 0, 16).messages.is_empty());
        assert!(run_msg(&mut st, P, &format!("#{}", P.0), "self").is_err());
    }

    #[test]
    fn parse_rejects_empty_and_control_chars() {
        assert!(parse_msg(&["bob"]).is_err());
        assert!(parse_msg(&["bob", "hi\x07there"]).is_err());
        assert!(parse_teammsg(&[]).is_err());
        assert!(matches!(
            parse_msg(&["bob", "hello", "world"]).unwrap(),
            ServerCommand::Msg { .. }
        ));
    }
}
