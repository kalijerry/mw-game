//! `/team`：解析，以及执行前把玩家名换成编号。队伍规则在 `mw_claims`。

use super::super::srv_cmd::ServerCommand;
use super::super::state::AuthorityState;
use anyhow::{bail, ensure, Context, Result};
use mw_mod_claims::Tier;
use mw_session::PlayerId;

const USAGE: &str = "usage: /team <name> | list | leave | invite <player> <guest|member> | tier <player> <guest|member> | remove <player> | public <on|off>";

/// 服务端解析 `/team`。玩家原样保留写法，执行时才认。
pub(in crate::authority) fn parse_team(args: &[&str]) -> Result<ServerCommand> {
    let line = match args {
        [op @ ("list" | "leave")] => (*op).to_owned(),
        ["invite" | "tier", who, tier] if matches!(*tier, "guest" | "member") => {
            format!("{} {who} {tier}", args[0])
        }
        ["remove", who] => format!("remove {who}"),
        ["public", flag] if matches!(*flag, "on" | "off" | "true" | "false") => {
            format!("public {flag}")
        }
        ["invite" | "tier" | "remove" | "public"] => bail!(USAGE),
        [name] => format!("team {name}"),
        _ => bail!(USAGE),
    };
    ensure!(line.len() <= 128, "team command too long");
    Ok(ServerCommand::Claim(line))
}

/// 把队伍命令改成领地域认的写法，并给出回话。
/// 改出的命令为空表示只查询；回话为空表示沿用通用回话。
pub(super) fn prepare(
    st: &AuthorityState,
    player: PlayerId,
    line: &str,
) -> Result<(String, Option<String>)> {
    let parts: Vec<&str> = line.split_ascii_whitespace().collect();
    Ok(match parts.as_slice() {
        ["list"] => (String::new(), Some(roster(st, player)?)),
        ["leave"] => {
            let (team, owner) = own_team(st, player)?;
            ensure!(!owner, "the team owner cannot leave");
            let said = format!("team left {team}");
            (format!("remove {}", player.0), Some(said))
        }
        [op @ ("invite" | "tier"), who, level] => {
            let id = find(st, who)?;
            let name = name_of(st, id);
            let said = match *op {
                "invite" => format!("team added {name} as {level}"),
                _ => format!("team set {name} to {level}"),
            };
            (format!("{op} {} {level}", id.0), Some(said))
        }
        ["remove", who] => {
            let id = find(st, who)?;
            let said = format!("team removed {}", name_of(st, id));
            (format!("remove {}", id.0), Some(said))
        }
        _ => (line.to_owned(), None),
    })
}

/// 玩家名（不分大小写，离线的也认）；对不上名字时按编号认（`#3` 或 `3`）。
fn find(st: &AuthorityState, word: &str) -> Result<PlayerId> {
    match st.grants.players_named(word).as_slice() {
        [id] => Ok(*id),
        [] => {
            let number = word.strip_prefix('#').unwrap_or(word).parse();
            let id = number
                .ok()
                .with_context(|| format!("no player named {word}"))?;
            Ok(PlayerId(id))
        }
        many => {
            let ids: Vec<_> = many.iter().take(8).map(|id| format!("#{}", id.0)).collect();
            bail!("several players named {word}, use {}", ids.join(", "))
        }
    }
}

fn name_of(st: &AuthorityState, id: PlayerId) -> String {
    let named = st.grants.display_name(id);
    named.unwrap_or_else(|| format!("#{}", id.0))
}

/// 发令人所在队伍的名字，以及是不是队长。
fn own_team(st: &AuthorityState, player: PlayerId) -> Result<(String, bool)> {
    let claims = st.packs.claims.as_ref().context("claims are not enabled")?;
    let registry = claims.state.permissions();
    let id = registry
        .team_of(player.0)
        .context("you are not in a team")?;
    let name = registry.team_name(id).unwrap_or_default().to_owned();
    let owner = registry.owner_of(id) == Some(player.0);
    Ok((name, owner))
}

/// 返回发令人所在队伍名称与全部成员编号（不含无队伍或未启用领地时的情况）。
pub(in crate::authority) fn team_members(
    st: &AuthorityState,
    player: PlayerId,
) -> Result<(String, Vec<PlayerId>)> {
    let (name, _) = own_team(st, player)?;
    let claims = st.packs.claims.as_ref().context("claims are not enabled")?;
    let registry = claims.state.permissions();
    let id = registry
        .team_of(player.0)
        .context("you are not in a team")?;
    let members = registry
        .roster(id)
        .into_iter()
        .map(|(who, _)| PlayerId(who))
        .collect();
    Ok((name, members))
}

/// `team roster 队名: owner=甲; member=乙, 丙; guest=丁`，客户端按这个格式翻译。
fn roster(st: &AuthorityState, player: PlayerId) -> Result<String> {
    let (team, _) = own_team(st, player)?;
    let claims = st.packs.claims.as_ref().context("claims are not enabled")?;
    let registry = claims.state.permissions();
    let id = registry
        .team_of(player.0)
        .context("you are not in a team")?;
    let owner = registry.owner_of(id);
    let (mut leads, mut members, mut guests) = (Vec::new(), Vec::new(), Vec::new());
    for (who, tier) in registry.roster(id) {
        let name = name_of(st, PlayerId(who));
        match tier {
            _ if Some(who) == owner => leads.push(name),
            Tier::Member => members.push(name),
            _ => guests.push(name),
        }
    }
    let groups = [("owner", leads), ("member", members), ("guest", guests)];
    let listed: Vec<_> = groups
        .into_iter()
        .filter(|(_, names)| !names.is_empty())
        .map(|(role, names)| format!("{role}={}", names.join(", ")))
        .collect();
    let mut said = format!("team roster {team}: {}", listed.join("; "));
    // 回执有长度上限。
    let mut end = said.len().min(400);
    while !said.is_char_boundary(end) {
        end -= 1;
    }
    said.truncate(end);
    Ok(said)
}
