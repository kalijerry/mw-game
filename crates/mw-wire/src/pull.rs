//! 玩家走的路被拦下时服务端给的原因。以可选尾随扩展段（`0xA3`）随在场回执下发；
//! 位置没被拦过、或被传送改过时不写任何字节。
use crate::{
    codec::{put, Input},
    WireError,
    WireError::BadRun,
};

/// 原因扩展段的前导标记。
const PULL_EXT_TAG: u8 = 0xA3;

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
    let Some(p) = pull else { return };
    out.push(PULL_EXT_TAG);
    out.push(p.rule as u8);
    put(out, p.actual_mm);
    put(out, p.limit_mm);
}

pub(crate) fn read_optional(input: &mut Input<'_>) -> Result<Option<Pull>, WireError> {
    if input.0.first().copied() != Some(PULL_EXT_TAG) {
        return Ok(None);
    }
    let _ = input.byte()?;
    let rule = match input.byte()? {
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
