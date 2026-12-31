//! 指令里指定别的玩家的写法。名字认不认得、有没有权限由服务端判断。

use crate::command::{Command, TpOther};
use crate::parse::coord;

/// `@s`、`@p` 指自己（发令人就是离自己最近的玩家），其余要交给服务端。
fn other(who: &str) -> bool {
    !matches!(who, "@s" | "@p")
}

/// 把指令套上目标；目标是自己时原样返回。
pub(crate) fn wrap(who: &str, cmd: Command) -> Command {
    match other(who) {
        true => Command::For {
            who: who.to_owned(),
            cmd: Box::new(cmd),
        },
        false => cmd,
    }
}

/// 发给自己的写法去掉开头的 `@s`、`@p`。
pub(crate) fn without_self<'a>(args: &'a [&'a str]) -> &'a [&'a str] {
    match args.first() {
        Some(first) if !other(first) => &args[1..],
        _ => args,
    }
}

/// `/tp` 里指定了别人的写法；`None` 表示传自己，照原来解析。
pub(crate) fn tp(args: &[&str]) -> Option<Command> {
    let tp = |who: &str, to| Command::TpOther {
        who: who.to_owned(),
        to,
    };
    let number = |w: &str| coord(w).is_some();
    match args {
        [who, to] if !number(who) && !number(to) => Some(tp(who, TpOther::Named((*to).into()))),
        [who, x, y, z] if !number(who) => {
            let at = [coord(x)?, coord(y)?, coord(z)?];
            Some(tp(who, TpOther::Coords(at)))
        }
        _ => None,
    }
}

fn parse_give_tags(args: &[&str], bad: &impl Fn() -> String) -> Result<Vec<String>, String> {
    let mut tags = Vec::with_capacity(args.len());
    for raw in args {
        let Some((key, val)) = raw.split_once('=') else {
            return Err(bad());
        };
        let lower = key.to_ascii_lowercase();
        let valid_key = matches!(
            lower.as_str(),
            "can_destroy" | "candestroy" | "can_place_on" | "canplaceon"
        );
        if !valid_key || val.is_empty() || val.split(',').any(|s| s.trim().is_empty()) {
            return Err(bad());
        }
        tags.push((*raw).to_owned());
    }
    Ok(tags)
}

/// `/give [玩家] 物品 [数量] [can_destroy=...|can_place_on=...]`。第二个词不是数字时第一个词是玩家。
pub(crate) fn give(args: &[&str], bad: impl Fn() -> String) -> Result<Command, String> {
    let named = args.first().is_some_and(|w| w.starts_with('@'))
        || args.get(1).is_some_and(|w| w.parse::<u32>().is_err());
    let (who, rest) = match args {
        [who, rest @ ..] if named => (*who, rest),
        _ => ("@s", args),
    };
    let (item, count, tags) = match rest {
        [item] => (item, 1, Vec::new()),
        [item, n, extras @ ..] => match n.parse::<u32>() {
            Ok(count) if (1..=9999).contains(&count) => {
                (item, count, parse_give_tags(extras, &bad)?)
            }
            _ => return Err(crate::i18n::tr("chat.err.count_range")),
        },
        _ => return Err(bad()),
    };
    let item = (*item).into();
    Ok(wrap(who, Command::Give { item, count, tags }))
}

pub(crate) fn heal(n: &str) -> Result<Command, String> {
    match n.parse::<u32>() {
        Ok(n) if (1..=1000).contains(&n) => Ok(Command::Heal(Some(n))),
        _ => Err(crate::i18n::tr("chat.err.heal_range")),
    }
}
