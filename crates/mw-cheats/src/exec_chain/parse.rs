//! `/execute` 文本指令词法与语法解析前端。
//!
//! 将文本形式的 `/execute ...`（或省略 `/execute` 前缀的子句链）解析为
//! [`ExecChain`]，可直接交由 [`ExecChain::execute`] 求值。
//! 世界坐标固定使用 64 位 [`Coord`]，所有数值与深度限制均做严格校验。

use super::{
    ExecChain, ExecClause, ExecCondition, ExecError, StoreMode, StoreTarget, DEFAULT_EXEC_MAX_DEPTH,
};
use crate::RangeBound;
use mw_coord::Coord;

fn err(msg: impl Into<String>) -> ExecError {
    ExecError::InvalidClause(msg.into())
}

/// 使用默认深度上限（[`DEFAULT_EXEC_MAX_DEPTH`]）解析 `/execute` 文本指令。
pub fn parse_execute_chain(input: &str) -> Result<ExecChain, ExecError> {
    parse_execute_chain_with_limit(input, DEFAULT_EXEC_MAX_DEPTH)
}

/// 使用指定子句数量上限解析 `/execute` 文本指令，防止过深输入消耗预算。
pub fn parse_execute_chain_with_limit(
    input: &str,
    max_clauses: usize,
) -> Result<ExecChain, ExecError> {
    let mut s = Scanner::new(input);
    let Some(first) = s.peek_token() else {
        return Err(err("empty execute command"));
    };
    if first == "/execute" || first == "execute" {
        let _ = s.next_token();
    }

    let mut clauses = Vec::new();
    while let Some(kw) = s.next_token() {
        if clauses.len() >= max_clauses {
            return Err(ExecError::MaxDepthExceeded { limit: max_clauses });
        }
        let clause = match kw {
            "as" => ExecClause::As(s.req("as <target>")?.to_owned()),
            "at" => ExecClause::At(s.req("at <target>")?.to_owned()),
            "positioned" => parse_positioned(&mut s)?,
            "rotated" => ExecClause::Rotated {
                yaw_deg: parse_finite_angle(s.req("rotated <yaw>")?, "yaw")?,
                pitch_deg: parse_finite_angle(s.req("rotated <pitch>")?, "pitch")?,
            },
            "facing" => ExecClause::Facing(parse_abs_pos(&mut s, "facing")?),
            "in" => ExecClause::In(s.req("in <dimension>")?.to_owned()),
            "if" => ExecClause::If(parse_condition(&mut s, "if")?),
            "unless" => ExecClause::Unless(parse_condition(&mut s, "unless")?),
            "store" => parse_store(&mut s)?,
            "run" => {
                let cmd = s.rest_trimmed();
                if cmd.is_empty() {
                    return Err(err("missing command after 'run'"));
                }
                clauses.push(ExecClause::Run(cmd.to_owned()));
                break;
            }
            other => return Err(err(format!("unknown execute clause '{other}'"))),
        };
        clauses.push(clause);
    }

    if clauses.is_empty() {
        return Err(err("empty execute command"));
    }
    Ok(ExecChain::new(clauses))
}

struct Scanner<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Scanner<'a> {
    fn new(src: &'a str) -> Self {
        Self { src, pos: 0 }
    }

    fn skip_ws(&mut self) {
        let rest = &self.src[self.pos..];
        match rest.find(|c: char| !c.is_whitespace()) {
            Some(off) => self.pos += off,
            None => self.pos = self.src.len(),
        }
    }

    fn peek_token(&self) -> Option<&'a str> {
        let rest = &self.src[self.pos..];
        let after = &rest[rest.find(|c: char| !c.is_whitespace())?..];
        Some(&after[..after.find(char::is_whitespace).unwrap_or(after.len())])
    }

    fn next_token(&mut self) -> Option<&'a str> {
        self.skip_ws();
        let rest = &self.src[self.pos..];
        if rest.is_empty() {
            return None;
        }
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        self.pos += end;
        Some(&rest[..end])
    }

    fn req(&mut self, ctx: &str) -> Result<&'a str, ExecError> {
        self.next_token()
            .ok_or_else(|| err(format!("missing argument for {ctx}")))
    }

    fn rest_trimmed(&mut self) -> &'a str {
        self.skip_ws();
        self.src[self.pos..].trim_end()
    }
}

fn parse_positioned(s: &mut Scanner<'_>) -> Result<ExecClause, ExecError> {
    let raw = [
        s.req("positioned <x>")?,
        s.req("positioned <y>")?,
        s.req("positioned <z>")?,
    ];
    let rel = raw.map(|t| t.starts_with('~'));
    if rel.iter().all(|&r| r) {
        Ok(ExecClause::PositionedOffset([
            parse_rel_coord(raw[0], "positioned")?,
            parse_rel_coord(raw[1], "positioned")?,
            parse_rel_coord(raw[2], "positioned")?,
        ]))
    } else if rel.iter().all(|&r| !r) {
        Ok(ExecClause::Positioned([
            parse_abs_coord(raw[0], "positioned")?,
            parse_abs_coord(raw[1], "positioned")?,
            parse_abs_coord(raw[2], "positioned")?,
        ]))
    } else {
        Err(err(
            "mixed absolute and relative coordinates in 'positioned'",
        ))
    }
}

fn parse_abs_pos(s: &mut Scanner<'_>, clause: &str) -> Result<[Coord; 3], ExecError> {
    Ok([
        parse_abs_coord(s.req(&format!("{clause} <x>"))?, clause)?,
        parse_abs_coord(s.req(&format!("{clause} <y>"))?, clause)?,
        parse_abs_coord(s.req(&format!("{clause} <z>"))?, clause)?,
    ])
}

fn parse_abs_coord(raw: &str, clause: &str) -> Result<Coord, ExecError> {
    raw.parse::<Coord>()
        .map_err(|_| err(format!("invalid 64-bit coord '{raw}' in '{clause}'")))
}

fn parse_rel_coord(raw: &str, clause: &str) -> Result<Coord, ExecError> {
    let rest = raw.strip_prefix('~').unwrap_or(raw);
    if rest.is_empty() {
        return Ok(0);
    }
    rest.parse::<Coord>()
        .map_err(|_| err(format!("invalid relative coord '{raw}' in '{clause}'")))
}

fn parse_finite_angle(raw: &str, axis: &str) -> Result<f64, ExecError> {
    let v = raw
        .parse::<f64>()
        .map_err(|_| err(format!("invalid {axis} angle '{raw}'")))?;
    if !v.is_finite() {
        return Err(err(format!("non-finite {axis} angle '{raw}'")));
    }
    Ok(v)
}

fn parse_condition(s: &mut Scanner<'_>, clause: &str) -> Result<ExecCondition, ExecError> {
    match s.req(&format!("{clause} <condition>"))? {
        "entity" => Ok(ExecCondition::Entity(
            s.req(&format!("{clause} entity <selector>"))?.to_owned(),
        )),
        "block" => Ok(ExecCondition::Block {
            pos: parse_abs_pos(s, &format!("{clause} block"))?,
            block_id: s
                .req(&format!("{clause} block <x> <y> <z> <id>"))?
                .to_owned(),
        }),
        "score" => {
            let holder = s.req(&format!("{clause} score <holder>"))?;
            let objective = s.req(&format!("{clause} score <objective>"))?;
            let kw = s.req(&format!("{clause} score matches"))?;
            if kw != "matches" {
                return Err(err(format!(
                    "expected 'matches' in '{clause} score', got '{kw}'"
                )));
            }
            let range = parse_score_range(s.req(&format!("{clause} score matches <range>"))?)?;
            Ok(ExecCondition::Score {
                objective: objective.to_owned(),
                holder: holder.to_owned(),
                range,
            })
        }
        "custom" => Ok(ExecCondition::Custom(
            s.req(&format!("{clause} custom <key>"))?.to_owned(),
        )),
        other => Err(err(format!("unknown condition '{other}' in '{clause}'"))),
    }
}

fn parse_store(s: &mut Scanner<'_>) -> Result<ExecClause, ExecError> {
    let mode = match s.req("store <result|success>")? {
        "result" => StoreMode::Result,
        "success" => StoreMode::Success,
        other => {
            return Err(err(format!(
                "invalid store mode '{other}', expected 'result' or 'success'"
            )));
        }
    };
    let target = match s.req("store <mode> <target>")? {
        "score" => StoreTarget::Score {
            holder: s.req("store score <holder>")?.to_owned(),
            objective: s.req("store score <objective>")?.to_owned(),
        },
        "custom" => StoreTarget::Custom(s.req("store custom <key>")?.to_owned()),
        other => return Err(err(format!("unknown store target '{other}'"))),
    };
    Ok(ExecClause::Store { mode, target })
}

fn parse_score_range(raw: &str) -> Result<RangeBound<i64>, ExecError> {
    let one = |v: &str| {
        v.parse::<i64>()
            .map_err(|_| err(format!("invalid score range '{raw}'")))
    };
    let Some((a, b)) = raw.split_once("..") else {
        let v = one(raw)?;
        return Ok(RangeBound {
            min: Some(v),
            max: Some(v),
        });
    };
    let min = (!a.is_empty()).then(|| one(a)).transpose()?;
    let max = (!b.is_empty()).then(|| one(b)).transpose()?;
    if min.is_none() && max.is_none() {
        return Err(err("empty score range '..'"));
    }
    if let (Some(lo), Some(hi)) = (min, max) {
        if lo > hi {
            return Err(err(format!("inverted score range '{raw}'")));
        }
    }
    Ok(RangeBound { min, max })
}
