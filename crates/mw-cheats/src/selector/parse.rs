//! 目标选择器参数（`[k=v,...]`）与数值区间解析。

use super::{RangeBound, ScoreFilter, SelectorArgs, SelectorError, SelectorSort, StringFilter};
use crate::GameMode;

pub(super) fn parse_args(bracket: &str) -> Result<SelectorArgs, SelectorError> {
    let mut args = SelectorArgs::default();
    let inner = bracket
        .strip_prefix('[')
        .and_then(|b| b.strip_suffix(']'))
        .ok_or_else(|| SelectorError("unclosed selector bracket".to_owned()))?;
    if inner.trim().is_empty() {
        return Ok(args);
    }
    for pair in split_top_level(inner, ',')? {
        let pair = pair.trim();
        if pair.is_empty() {
            continue;
        }
        let (k, v) = pair
            .split_once('=')
            .ok_or_else(|| SelectorError(format!("expected key=value, got '{pair}'")))?;
        apply_kv(&mut args, k.trim(), v.trim())?;
    }
    Ok(args)
}

fn split_top_level(input: &str, sep: char) -> Result<Vec<&str>, SelectorError> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (idx, ch) in input.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| SelectorError("unexpected '}' in selector".to_owned()))?;
            }
            c if c == sep && depth == 0 => {
                parts.push(&input[start..idx]);
                start = idx + ch.len_utf8();
            }
            _ => {}
        }
    }
    if depth != 0 {
        return Err(SelectorError("unclosed '{' in selector".to_owned()));
    }
    parts.push(&input[start..]);
    Ok(parts)
}

fn apply_kv(args: &mut SelectorArgs, key: &str, val: &str) -> Result<(), SelectorError> {
    match key {
        "type" => args.entity_type = Some(StringFilter::parse(val)),
        "distance" => {
            let r = parse_f64_range(val)?;
            if r.min.is_some_and(|v| v < 0.0) || r.max.is_some_and(|v| v < 0.0) {
                return Err(SelectorError("distance cannot be negative".to_owned()));
            }
            args.distance = Some(r);
        }
        "x" => args.origin[0] = Some(parse_finite_f64(val, "x")?),
        "y" => args.origin[1] = Some(parse_finite_f64(val, "y")?),
        "z" => args.origin[2] = Some(parse_finite_f64(val, "z")?),
        "dx" => args.volume[0] = Some(parse_finite_f64(val, "dx")?),
        "dy" => args.volume[1] = Some(parse_finite_f64(val, "dy")?),
        "dz" => args.volume[2] = Some(parse_finite_f64(val, "dz")?),
        "tag" => args.tags.push(StringFilter::parse(val)),
        "team" => args.team = Some(StringFilter::parse(val)),
        "gamemode" => {
            let (raw, neg) = match val.strip_prefix('!') {
                Some(r) => (r, true),
                None => (val, false),
            };
            let mode = GameMode::from_word(raw)
                .ok_or_else(|| SelectorError(format!("unknown gamemode '{raw}'")))?;
            args.gamemode = Some((mode, neg));
        }
        "scores" => parse_scores(&mut args.scores, val)?,
        "limit" => {
            let n = val
                .parse::<usize>()
                .ok()
                .filter(|n| *n > 0)
                .ok_or_else(|| SelectorError(format!("invalid limit '{val}'")))?;
            args.limit = Some(n);
        }
        "sort" => {
            let sort = match val {
                "nearest" => SelectorSort::Nearest,
                "furthest" => SelectorSort::Furthest,
                "random" => SelectorSort::Random,
                "arbitrary" => SelectorSort::Arbitrary,
                _ => return Err(SelectorError(format!("unknown sort '{val}'"))),
            };
            args.sort = Some(sort);
        }
        _ => return Err(SelectorError(format!("unknown selector key '{key}'"))),
    }
    Ok(())
}

fn parse_scores(out: &mut Vec<ScoreFilter>, raw: &str) -> Result<(), SelectorError> {
    let inner = raw
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .ok_or_else(|| SelectorError("scores must be wrapped in {...}".to_owned()))?;
    for entry in inner.split(',') {
        let entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        let (obj, range_str) = entry
            .split_once('=')
            .ok_or_else(|| SelectorError(format!("bad score filter '{entry}'")))?;
        let objective = obj.trim();
        if objective.is_empty() {
            return Err(SelectorError("empty score objective".to_owned()));
        }
        out.push(ScoreFilter {
            objective: objective.to_owned(),
            range: parse_i64_range(range_str.trim())?,
        });
    }
    Ok(())
}

fn parse_finite_f64(raw: &str, key: &str) -> Result<f64, SelectorError> {
    let v = raw
        .parse::<f64>()
        .map_err(|_| SelectorError(format!("invalid {key} value '{raw}'")))?;
    if !v.is_finite() {
        return Err(SelectorError(format!("non-finite {key} value '{raw}'")));
    }
    Ok(v)
}

fn parse_f64_range(raw: &str) -> Result<RangeBound<f64>, SelectorError> {
    if let Some((a, b)) = raw.split_once("..") {
        let min = if a.is_empty() {
            None
        } else {
            Some(parse_finite_f64(a, "range")?)
        };
        let max = if b.is_empty() {
            None
        } else {
            Some(parse_finite_f64(b, "range")?)
        };
        if min.is_none() && max.is_none() {
            return Err(SelectorError("empty range '..'".to_owned()));
        }
        Ok(RangeBound { min, max })
    } else {
        let v = parse_finite_f64(raw, "range")?;
        Ok(RangeBound {
            min: Some(v),
            max: Some(v),
        })
    }
}

fn parse_i64_range(raw: &str) -> Result<RangeBound<i64>, SelectorError> {
    let parse_one = |s: &str| {
        s.parse::<i64>()
            .map_err(|_| SelectorError(format!("invalid integer range '{raw}'")))
    };
    if let Some((a, b)) = raw.split_once("..") {
        let min = if a.is_empty() {
            None
        } else {
            Some(parse_one(a)?)
        };
        let max = if b.is_empty() {
            None
        } else {
            Some(parse_one(b)?)
        };
        if min.is_none() && max.is_none() {
            return Err(SelectorError("empty range '..'".to_owned()));
        }
        Ok(RangeBound { min, max })
    } else {
        let v = parse_one(raw)?;
        Ok(RangeBound {
            min: Some(v),
            max: Some(v),
        })
    }
}
