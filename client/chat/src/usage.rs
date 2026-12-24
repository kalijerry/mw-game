//! 输入斜杠命令参数时的用法高亮与说明提示。

use crate::spec::{find, Spec};
use crate::usage_meta as meta;
use std::ops::Range;
mod hint_tp_ops;
use hint_tp_ops::hint_forceload;
use hint_tp_ops::hint_time;
use hint_tp_ops::hint_tp;
use hint_tp_ops::hint_waypoint;

/// 当前输入行光标所在参数位置的用法提示。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArgHint {
    /// 用法串（如 `"/give [player] <item> [count]"`）。
    pub usage: &'static str,
    /// 当前参数在 `usage` 中的字符索引区间（`char` 下标，左闭右开）；
    /// 无法判定分支或参数过多时为 `None`。
    pub highlight: Option<Range<usize>>,
    /// 当前参数名（无高亮或参数过多时为 `""`）。
    pub arg_name: &'static str,
    /// 参数说明本地化键（`chat.arg.<命令>.<参数>`、`chat.arg.too_many` 或命令 help 键）。
    pub desc_key: &'static str,
    /// 是否超出当前命令允许的参数数量。
    pub too_many: bool,
}

/// 超出参数上限时的通用说明键。
pub const TOO_MANY_KEY: &str = meta::TOO_MANY_KEY;

/// 返回全部命令参数说明键（去重排序），供测试核对中英文覆盖。
pub fn all_desc_keys() -> Vec<&'static str> {
    meta::all_desc_keys()
}

/// 返回指定单形态命令的参数元数据；多分支命令返回 `None`。
pub fn simple_params(cmd: &str) -> Option<&'static [meta::ParamMeta]> {
    meta::simple_params(cmd)
}

/// 计算输入行 `line` 在字符光标 `cursor` 处的参数提示。
///
/// 仅当行以 `/` 开头、命令名（含别名）已识别且其后已有空格、光标已越过命令名时返回 `Some`。
/// 当 `allow_cheats == false` 且命令需要作弊权限时返回 `None`。
pub fn arg_hint(line: &str, cursor: usize, allow_cheats: bool) -> Option<ArgHint> {
    let mut chars = line.char_indices();
    if chars.next()?.1 != '/' {
        return None;
    }
    let mut cmd_end_byte = None;
    let mut cmd_end_char = 0;
    for (idx, (byte, ch)) in chars.enumerate() {
        if ch.is_whitespace() {
            cmd_end_byte = Some(byte);
            cmd_end_char = idx + 1;
            break;
        }
    }
    let cmd_end_byte = cmd_end_byte?;
    if cmd_end_byte <= 1 || cursor <= cmd_end_char {
        return None;
    }
    let cmd_name = &line[1..cmd_end_byte];
    let spec = find(cmd_name)?;
    if !allow_cheats && spec.privileged {
        return None;
    }
    let (args, arg_idx) = split_args(line, cmd_end_byte, cmd_end_char, cursor);
    Some(match spec.name {
        "give" => hint_give(spec, &args, arg_idx),
        "tp" => hint_tp(spec, &args, arg_idx),
        "time" => hint_time(spec, &args, arg_idx),
        "waypoint" => hint_waypoint(spec, &args, arg_idx),
        "forceload" => hint_forceload(spec, &args, arg_idx),
        _ => {
            let params = meta::simple_params(spec.name)?;
            hint_params(spec.usage, params, arg_idx)
        }
    })
}

#[derive(Clone, Copy)]
struct Span<'a> {
    end_char: usize,
    text: &'a str,
}

fn split_args(
    line: &str,
    start_byte: usize,
    start_char: usize,
    cursor: usize,
) -> (Vec<Span<'_>>, usize) {
    let mut args = Vec::new();
    let mut in_word = false;
    let mut word_byte = 0;
    let mut char_pos = start_char;
    for (rel_byte, ch) in line[start_byte..].char_indices() {
        let abs_byte = start_byte + rel_byte;
        if ch.is_whitespace() {
            if in_word {
                args.push(Span {
                    end_char: char_pos,
                    text: &line[word_byte..abs_byte],
                });
                in_word = false;
            }
        } else if !in_word {
            word_byte = abs_byte;
            in_word = true;
        }
        char_pos += 1;
    }
    if in_word {
        args.push(Span {
            end_char: char_pos,
            text: &line[word_byte..],
        });
    }
    let mut arg_idx = args.len();
    for (i, span) in args.iter().enumerate() {
        if cursor <= span.end_char {
            arg_idx = i;
            break;
        }
    }
    (args, arg_idx)
}

fn token_range(usage: &str, token: &str) -> Option<Range<usize>> {
    let byte_start = usage.find(token)?;
    let char_start = usage[..byte_start].chars().count();
    let char_len = token.chars().count();
    Some(char_start..char_start + char_len)
}

fn hint_one(usage: &'static str, param: &meta::ParamMeta) -> ArgHint {
    ArgHint {
        usage,
        highlight: token_range(usage, param.token),
        arg_name: param.name,
        desc_key: param.desc_key,
        too_many: false,
    }
}

fn hint_too_many(usage: &'static str) -> ArgHint {
    ArgHint {
        usage,
        highlight: None,
        arg_name: "",
        desc_key: meta::TOO_MANY_KEY,
        too_many: true,
    }
}

fn hint_ambiguous(usage: &'static str, desc_key: &'static str) -> ArgHint {
    ArgHint {
        usage,
        highlight: None,
        arg_name: "",
        desc_key,
        too_many: false,
    }
}

fn hint_params(usage: &'static str, params: &[meta::ParamMeta], idx: usize) -> ArgHint {
    if let Some(p) = params.get(idx) {
        return hint_one(usage, p);
    }
    if let Some(last) = params.last().filter(|p| p.variadic) {
        return hint_one(usage, last);
    }
    hint_too_many(usage)
}

fn hint_give(spec: &'static Spec, args: &[Span<'_>], idx: usize) -> ArgHint {
    let with_target = args.first().is_some_and(|s| s.text.starts_with('@'))
        || args.get(1).is_some_and(|s| s.text.parse::<u32>().is_err());
    let params = if with_target {
        meta::GIVE_WITH_TARGET
    } else {
        meta::GIVE_NO_TARGET
    };
    hint_params(spec.usage, params, idx)
}
