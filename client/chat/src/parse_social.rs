//! 聊天框的私聊、队伍消息与社交面板命令解析，从 `parse.rs` 拆出控制单文件行数。

use crate::command::{Command, WaypointOp};

pub(crate) fn waypoint(args: &[&str]) -> Option<WaypointOp> {
    match args {
        ["list"] => Some(WaypointOp::List),
        ["add", name @ ..] if !name.is_empty() => Some(WaypointOp::Add(name.join(" "))),
        ["remove" | "rm" | "del", name @ ..] if !name.is_empty() => {
            Some(WaypointOp::Remove(name.join(" ")))
        }
        _ => None,
    }
}

pub(crate) fn weather(word: &str) -> Option<String> {
    let lower = word.to_lowercase();
    match lower.as_str() {
        "clear" => Some("clear".into()),
        w if crate::i18n::matches_alias("chat.alias.clear", w) => Some("clear".into()),
        "rain" => Some("rain".into()),
        w if crate::i18n::matches_alias("chat.alias.rain", w) => Some("rain".into()),
        "thunder" => Some("thunder".into()),
        w if crate::i18n::matches_alias("chat.alias.thunder", w) => Some("thunder".into()),
        _ if lower
            .split_once(':')
            .is_some_and(|(ns, p)| !ns.is_empty() && !p.is_empty()) =>
        {
            Some(lower)
        }
        _ => None,
    }
}

pub(crate) fn msg(args: &[&str]) -> Option<Command> {
    match args {
        [target, rest @ ..] if !rest.is_empty() => Some(Command::Msg {
            target: (*target).to_owned(),
            text: rest.join(" "),
        }),
        _ => None,
    }
}

pub(crate) fn teammsg(args: &[&str]) -> Option<Command> {
    (!args.is_empty()).then(|| Command::TeamMsg {
        text: args.join(" "),
    })
}
