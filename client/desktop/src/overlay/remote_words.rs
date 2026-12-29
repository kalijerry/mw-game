//! 服务端指令回执里还没有结构化的几条原话，换成本机语言。
//!
//! 结构化的结果走 `mw_chat::Done`（见 `remote_done`）；这里只认固定开头，认不出的原样返回。

use mw_ui::i18n::{item_name, tr, tr_args};

/// 换成本机语言；不认识的原话返回 `None`。
pub(crate) fn server_words(message: &str) -> Option<String> {
    missing(message)
        .or_else(|| refusal(message))
        .or_else(|| whisper(message))
        .or_else(|| summary(message))
        .or_else(|| report(message))
        .or_else(|| team(message))
}

/// `/msg` 与 `/teammsg` 的私聊和队伍消息格式化。
fn whisper(message: &str) -> Option<String> {
    if let Some((name, text)) = message
        .strip_prefix("msg from ")
        .and_then(|s| s.split_once(": "))
    {
        return Some(tr_args(
            "desk.net.whisper_in",
            &[("name", name), ("text", text)],
        ));
    }
    if let Some((name, text)) = message
        .strip_prefix("msg to ")
        .and_then(|s| s.split_once(": "))
    {
        return Some(tr_args(
            "desk.net.whisper_out",
            &[("name", name), ("text", text)],
        ));
    }
    let rest = message.strip_prefix("teammsg ")?;
    let (head, text) = rest.split_once(": ")?;
    let (team, name) = head.split_once(' ')?;
    Some(tr_args(
        "desk.net.teammsg_line",
        &[("team", team), ("name", name), ("text", text)],
    ))
}

/// `/team` 的结果。
fn team(message: &str) -> Option<String> {
    let rest = message.strip_prefix("team ")?;
    let role = |r: &str| match r {
        "owner" => Some(tr("desk.team.owner")),
        "member" => Some(tr("desk.team.member")),
        "guest" => Some(tr("desk.team.guest")),
        _ => None,
    };
    if let Some(list) = rest.strip_prefix("roster ") {
        let (name, groups) = list.split_once(": ")?;
        let groups: Option<Vec<String>> = groups
            .split("; ")
            .map(|group| {
                let (r, names) = group.split_once('=')?;
                Some(tr_args(
                    "desk.team.group",
                    &[("role", &role(r)?), ("names", names)],
                ))
            })
            .collect();
        let list = groups?.join(&tr("desk.team.sep"));
        let args = [("team", name), ("list", &list)];
        return Some(tr_args("desk.team.roster", &args));
    }
    if let Some(name) = rest.strip_prefix("left ") {
        return Some(tr_args("desk.team.left", &[("team", name)]));
    }
    if let Some(name) = rest.strip_prefix("removed ") {
        return Some(tr_args("desk.team.removed", &[("name", name)]));
    }
    for (verb, link, key) in [
        ("added ", " as ", "desk.team.added"),
        ("set ", " to ", "desk.team.set"),
    ] {
        if let Some((name, r)) = rest.strip_prefix(verb).and_then(|w| w.split_once(link)) {
            let args = [("name", name), ("role", &role(r)?)];
            return Some(tr_args(key, &args));
        }
    }
    let id = rest.strip_prefix('#')?.strip_suffix(" created")?;
    Some(tr_args("desk.team.created", &[("id", id)]))
}

/// 指定的玩家不在线或不认识。
fn missing(message: &str) -> Option<String> {
    if let Some((_, name)) = message.split_once("no player named ") {
        return Some(tr_args("desk.team.no_player", &[("name", name)]));
    }
    if let Some((_, rest)) = message.split_once("several players named ") {
        let (name, ids) = rest.split_once(", use ")?;
        let args = [("name", name), ("ids", ids)];
        return Some(tr_args("desk.team.same_name", &args));
    }
    let (_, rest) = message.split_once("no online player named ")?;
    let (name, list) = rest.split_once(" (online: ")?;
    let list = list.split(')').next()?;
    Some(tr_args(
        "desk.exec.no_player",
        &[("name", name), ("list", list)],
    ))
}

/// 对别的玩家做完后的汇总：`动作 -> 名字, 名字`。
fn summary(message: &str) -> Option<String> {
    let (done, names) = message.split_once(" -> ")?;
    let what = match done.strip_prefix("teleported to ") {
        // 传到某个玩家或路标时，保留目的地。
        Some(to) if to.parse::<f64>().is_err() && !to.contains(' ') => {
            tr_args("desk.exec.tp_to", &[("to", to)])
        }
        _ => report(done).unwrap_or_else(|| format!("/{done}")),
    };
    Some(tr_args(
        "desk.exec.for_players",
        &[("what", &what), ("names", names)],
    ))
}

/// 拒绝原因：可能裹在别的错误文字里，按包含匹配。
fn refusal(message: &str) -> Option<String> {
    [
        ("unsafe or unauthorized destination", "desk.net.tp_unsafe"),
        ("teleport coordinates out of range", "desk.net.tp_range"),
        ("player has not joined", "desk.net.not_joined"),
        ("no such waypoint", "desk.net.no_waypoint"),
        ("request rejected", "desk.net.rejected"),
        ("you are not in a team", "desk.team.none"),
        ("the team owner cannot leave", "desk.team.owner_stays"),
    ]
    .iter()
    .find(|(said, _)| message.contains(said))
    .map(|(_, key)| tr(key))
}

fn report(message: &str) -> Option<String> {
    if let Some(rest) = message.strip_prefix("teleported to ") {
        let words: Vec<&str> = rest.split(' ').collect();
        return Some(match words.as_slice() {
            [x, y, z] if words.iter().all(|w| w.parse::<f64>().is_ok()) => {
                tr_args("desk.exec.tp_ok", &[("x", x), ("y", y), ("z", z)])
            }
            _ => tr("desk.net.teleported"),
        });
    }
    if let Some(rest) = message.strip_prefix("gave ") {
        let (item, count) = rest.rsplit_once(" x")?;
        count.parse::<u32>().ok()?;
        let key = item.strip_prefix("base:").unwrap_or(item);
        let name = item_name(key, item);
        return Some(tr_args(
            "desk.exec.give_ok",
            &[("got", count), ("name", &name)],
        ));
    }
    if let Some(rest) = message.strip_prefix("time now ") {
        let hours: f64 = rest.strip_suffix('h')?.parse().ok()?;
        let minutes = (hours * 60.0).round() as u64 % (24 * 60);
        let time = format!("{:02}:{:02}", minutes / 60, minutes % 60);
        return Some(tr_args("desk.exec.time_now", &[("time", &time)]));
    }
    if let Some(id) = message.strip_prefix("weather set to ") {
        return Some(tr_args("desk.exec.weather_set", &[("weather", id)]));
    }
    if let Some(id) = message.strip_prefix("switched to ") {
        return Some(tr_args("desk.exec.dim_moved", &[("id", id)]));
    }
    if let Some(list) = message.strip_prefix("dimensions: ") {
        return Some(tr_args("desk.net.dim_list", &[("list", list)]));
    }
    (message == "killed" || message.starts_with("killed, ")).then(|| tr("desk.net.killed"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_replies_are_reworded() {
        for said in [
            "teleported to 1.00 2.00 3.00",
            "teleported to home",
            "gave base:stone x16",
            "time now 8.00h",
            "weather set to base:rain",
            "switched to base:far",
            "dimensions: base:main base:far",
            "killed, death 1 relic -1 73 -1 moved 16",
            "unsafe or unauthorized destination",
            "player has not joined",
            "gave base:stone x5 -> guest",
            "teleported to host -> guest",
            "gamemode creative -> guest, third",
            "no online player named bob (online: host, guest)",
            "request rejected",
            "team #1 created",
            "team added bob as member",
            "team set bob to guest",
            "team removed bob",
            "team left north",
            "team roster north: owner=alice; member=bob, carol",
            "no player named bob",
            "several players named bob, use #2, #3",
            "you are not in a team",
            "the team owner cannot leave",
            "msg from alice: hi",
            "msg to bob: hey",
            "teammsg north alice: group up",
        ] {
            let words = server_words(said);
            assert!(words.is_some_and(|w| w != said), "{said}");
        }
        assert_eq!(server_words("Welcome aboard"), None);
        assert_eq!(server_words("gave up"), None);
    }
}
