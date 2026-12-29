//! 输入行的候选：命令名和固定选项沿用 [`crate::spec`]，要填物品或方块名的位置按标准名查找。

use crate::spec::suggest_for;
use mw_core::names::{search, Named};

/// 一次最多列出的名字候选。
const MAX_NAMES: usize = 50;

/// 指令里可以填的名字，由宿主在打开聊天框时装好。
#[derive(Clone, Debug, Default)]
pub struct Names {
    /// `/give` 能给的物品。
    pub items: Vec<Named>,
    /// `/setblock` 能放的方块。
    pub blocks: Vec<Named>,
    /// 在线玩家的名字；单机没开房时为空。
    pub players: Vec<String>,
}

/// 一条候选。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    /// 选中后整行的内容。
    pub line: String,
    /// 名字候选的标准名和显示名；命令和选项词为 `None`。
    pub name: Option<Named>,
}

/// `line` 的候选。名字位置至少要打出一个字才列名字。
pub fn hints(line: &str, allow_cheats: bool, names: &Names) -> Vec<Hint> {
    let words = |lines: Vec<String>| lines.into_iter().map(|line| Hint { line, name: None });
    let players = player_lines(line, allow_cheats, &names.players);
    let mut out: Vec<Hint> = words(players).collect();
    match name_hints(line, allow_cheats, names) {
        Some(found) => out.extend(found),
        None => out.extend(words(suggest_for(line, allow_cheats))),
    }
    let mut seen = std::collections::BTreeSet::new();
    out.retain(|h| seen.insert(h.line.clone()));
    out
}

/// 可以填玩家名的位置上的候选：`@a` 和在线玩家。
fn player_lines(line: &str, allow_cheats: bool, players: &[String]) -> Vec<String> {
    let Some(body) = line.strip_prefix('/') else {
        return Vec::new();
    };
    let mut head: Vec<&str> = body.split_whitespace().collect();
    let partial = match body.ends_with(char::is_whitespace) {
        true => "",
        false => head.pop().unwrap_or(""),
    };
    let Some(spec) = head.first().and_then(|w| crate::spec::find(w)) else {
        return Vec::new();
    };
    let msg_target = matches!((spec.name, head.len()), ("msg", 1));
    let cheat_target = matches!(
        (spec.name, head.len()),
        ("give" | "clear" | "kill" | "heal" | "spawnpoint" | "tp", 1) | ("gamemode" | "tp", 2)
    );
    if (!msg_target && (!allow_cheats || !cheat_target)) || players.is_empty() {
        return Vec::new();
    }
    let want = partial.to_lowercase();
    let selectors: &[&str] = if msg_target { &[] } else { &["@a", "@s"] };
    selectors
        .iter()
        .copied()
        .chain(players.iter().map(String::as_str))
        .filter(|w| w.to_lowercase().starts_with(&want))
        .map(|w| format!("/{} {w}", head.join(" ")))
        .collect()
}

fn name_hints(line: &str, allow_cheats: bool, names: &Names) -> Option<Vec<Hint>> {
    let body = line.strip_prefix('/')?;
    if !allow_cheats || body.ends_with(char::is_whitespace) {
        return None;
    }
    let words: Vec<&str> = body.split_whitespace().collect();
    let (partial, head) = words.split_last()?;
    let list = match (crate::spec::find(head.first()?)?.name, head.len()) {
        ("give", 1) => &names.items,
        ("give", 2) if partial.parse::<u32>().is_err() => &names.items,
        ("setblock", 4) => &names.blocks,
        _ => return None,
    };
    if partial.starts_with('@') {
        return None;
    }
    let prefix = format!("/{}", head.join(" "));
    Some(
        search(list, partial, MAX_NAMES)
            .into_iter()
            .map(|n| Hint {
                line: format!("{prefix} {}", n.id),
                name: Some(n.clone()),
            })
            .collect(),
    )
}
