//! 玩家走的路被拦下时服务端给的原因。位置一直没被拦过、或被传送改过时为空。
use crate::{
    codec::{put, Input},
    WireError,
    WireError::BadRun,
};

/// 哪条规则拦下了这一步。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullRule {
    /// 这一步走得比额度快。`actual_mm` 是要走的距离，`limit_mm` 是那时最多能走的距离。
    TooFast = 1,
    /// 被方块、结构或没载入的区块挡住。`actual_mm` 是要走的距离。
    Blocked = 2,
    /// 越界、权限或其他不合法的声明。
    Invalid = 3,
}

/// 一次拦下的规则和数值。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pull {
    /// 规则。
    pub rule: PullRule,
    /// 实际值，毫米。
    pub actual_mm: u64,
    /// 上限，毫米；这条规则没有上限时为 0。
    pub limit_mm: u64,
}

pub(crate) fn write(out: &mut Vec<u8>, pull: Option<Pull>) {
    out.push(pull.map_or(0, |p| p.rule as u8));
    if let Some(p) = pull {
        put(out, p.actual_mm);
        put(out, p.limit_mm);
    }
}

pub(crate) fn read(input: &mut Input<'_>) -> Result<Option<Pull>, WireError> {
    let rule = match input.byte()? {
        0 => return Ok(None),
        1 => PullRule::TooFast,
        2 => PullRule::Blocked,
        3 => PullRule::Invalid,
        _ => return Err(BadRun),
    };
    Ok(Some(Pull {
        rule,
        actual_mm: input.num()?,
        limit_mm: input.num()?,
    }))
}
