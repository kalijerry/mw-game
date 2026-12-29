//! `/gamerule` 客户端解析与补全辅助，复用 `mw-cheats` 规则元数据。

use crate::command::Command;

const BOOL_VALUES: &[&str] = &["false", "true"];

/// 解析 `/gamerule <规则名> [新值]`；未知规则名与非法取值直接返回可读错误。
pub(crate) fn parse_gamerule(
    args: &[&str],
    bad: impl FnOnce() -> String,
) -> Result<Command, String> {
    let (name, raw_val) = match args {
        [name] => (*name, None),
        [name, val] => (*name, Some(*val)),
        _ => return Err(bad()),
    };
    let Some(spec) = mw_cheats::find_rule(name) else {
        return Err(crate::i18n::tr_args(
            "chat.err.gamerule_unknown",
            &[("rule", name)],
        ));
    };
    let value = match raw_val {
        None => None,
        Some(raw) => {
            spec.parse_value(raw)?;
            Some(raw.to_owned())
        }
    };
    Ok(Command::Gamerule {
        rule: spec.name.to_owned(),
        value,
    })
}

/// 返回 `/gamerule` 第 `done` 个参数位置的补全候选池。
pub(crate) fn suggest_pool(words: &[&str], done: usize) -> Vec<String> {
    match done {
        1 => mw_cheats::rule_names().map(str::to_owned).collect(),
        2 => match words.get(1).and_then(|name| mw_cheats::find_rule(name)) {
            Some(spec) => match spec.kind {
                mw_cheats::RuleKind::Bool(_) => {
                    BOOL_VALUES.iter().map(|s| (*s).to_owned()).collect()
                }
                mw_cheats::RuleKind::Int { default, .. } => vec![default.to_string()],
            },
            None => Vec::new(),
        },
        _ => Vec::new(),
    }
}
