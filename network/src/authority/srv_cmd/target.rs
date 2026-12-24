//! 指令里指定别的玩家的写法。这里只认语法，名字对应哪名玩家在执行时才知道。

use super::super::srv_cmd_parse::{parse_give, parse_kill, parse_tp};
use super::ServerCommand;
use anyhow::{bail, Context, Result};
use mw_cheats::Cheat;

/// 指令作用在谁身上。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// `@a`：所有在线玩家。
    All,
    /// `@s`：发令人自己。
    Me,
    /// `@p`：离发令人最近的玩家。
    Nearest,
    /// 玩家名，不分大小写。
    Name(String),
}

impl Target {
    fn parse(word: &str) -> Result<Self> {
        Ok(match word {
            "@a" => Self::All,
            "@s" => Self::Me,
            "@p" => Self::Nearest,
            w if w.starts_with('@') => bail!("unknown selector {w}, use @a, @s, @p or a name"),
            w => Self::Name(w.to_owned()),
        })
    }
}

/// `/tp` 的去处。
#[derive(Clone, Debug, PartialEq)]
pub enum Destination {
    /// 绝对坐标，在发令人所在的维度。
    Pos([f64; 3]),
    /// 另一名玩家；单个词对不上在线玩家时按发令人的路标名找。
    Named(Target),
}

/// 带目标的写法。`None` 表示这一行没指定别人，照原来的解析走。
pub(super) fn parse(name: &str, args: &[&str]) -> Option<Result<ServerCommand>> {
    let number = |w: &str| w.parse::<u32>().is_ok();
    Some(match (name, args) {
        ("tp", [to]) => tp("@s", to),
        ("tp", [who, to]) => tp(who, to),
        ("tp", [who, pos @ ..]) if pos.len() == 3 => tp_pos(who, pos),
        ("gamemode" | "gm", [mode, who]) => cheat(who, name, &[mode]),
        ("clear" | "spawnpoint" | "setspawn", [who]) => cheat(who, name, &[]),
        ("kill", [who]) => wrap(who, parse_kill(&[])),
        ("heal", [who, amount]) => cheat(who, name, &[amount]),
        ("heal", [who]) if !number(who) => cheat(who, name, &[]),
        ("give", [who, rest @ ..])
            if who.starts_with('@') || rest.first().is_some_and(|w| !number(w)) =>
        {
            wrap(who, parse_give(rest))
        }
        _ => return None,
    })
}

fn wrap(who: &str, cmd: Result<ServerCommand>) -> Result<ServerCommand> {
    Ok(ServerCommand::For {
        who: Target::parse(who)?,
        cmd: Box::new(cmd?),
    })
}

fn cheat(who: &str, name: &str, args: &[&str]) -> Result<ServerCommand> {
    let cheat = Cheat::parse(name, args)
        .flatten()
        .with_context(|| format!("bad arguments for /{name}"))?;
    wrap(who, Ok(ServerCommand::Cheat(cheat)))
}

fn tp(who: &str, to: &str) -> Result<ServerCommand> {
    Ok(ServerCommand::TpTo {
        who: Target::parse(who)?,
        to: Destination::Named(Target::parse(to)?),
    })
}

fn tp_pos(who: &str, pos: &[&str]) -> Result<ServerCommand> {
    let ServerCommand::Tp { pos } = parse_tp(pos)? else {
        bail!("usage: /tp <player> <x> <y> <z>");
    };
    Ok(ServerCommand::TpTo {
        who: Target::parse(who)?,
        to: Destination::Pos(pos),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &str) -> ServerCommand {
        ServerCommand::parse(line).unwrap_or_else(|e| panic!("{line}: {e}"))
    }

    #[test]
    fn a_player_can_be_named_wherever_one_makes_sense() {
        for line in [
            "/gamemode creative bob",
            "/clear bob",
            "/kill @a",
            "/heal bob",
            "/heal bob 5",
            "/spawnpoint @p",
            "/give bob stone",
            "/give bob base:stone 3",
            "/give @s stone",
        ] {
            assert!(matches!(read(line), ServerCommand::For { .. }), "{line}");
        }
        for line in ["/tp bob", "/tp alice bob", "/tp bob 1 2 3", "/tp @a @s"] {
            assert!(matches!(read(line), ServerCommand::TpTo { .. }), "{line}");
        }
    }

    #[test]
    fn lines_without_a_player_keep_their_old_meaning() {
        for line in ["/gamemode creative", "/clear", "/heal 5", "/heal"] {
            assert!(matches!(read(line), ServerCommand::Cheat(_)), "{line}");
        }
        for line in ["/give stone", "/give stone 3", "/give pickaxe 1 haste:2"] {
            assert!(matches!(read(line), ServerCommand::Give { .. }), "{line}");
        }
        assert!(matches!(read("/kill"), ServerCommand::Kill));
        assert!(matches!(read("/tp 1 2 3"), ServerCommand::Tp { .. }));
        assert!(ServerCommand::parse("/kill @e").is_err());
    }
}
