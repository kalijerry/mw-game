//! 萃取塔的轮次成分。只有完整勘测的类型参与，介质只加强已有成分。
use crate::{Kind, Part};

/// 参与萃取塔轮次计算的矿床类型及其成分权重。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepKind {
    /// 矿床类型标识。
    pub name: String,
    /// 成分名与权重列表。
    pub comp: Vec<Part>,
}

impl From<&Kind> for DepKind {
    fn from(k: &Kind) -> Self {
        Self {
            name: k.id.clone(),
            comp: k.parts().cloned().collect(),
        }
    }
}

/// 汇总完整勘测类型（`full_comp` 对应项为 `true`）的非零成分权重；若 `boost` 匹配已有成分，则为其权重加 5。
pub fn round(kinds: &[DepKind], full_comp: &[bool], boost: Option<&str>) -> Vec<Part> {
    let mut result: Vec<Part> = vec![];
    for (kind, &full) in kinds.iter().zip(full_comp) {
        if !full {
            continue;
        }
        for (id, w) in &kind.comp {
            if *w == 0 {
                continue;
            }
            if let Some((_, sum)) = result.iter_mut().find(|(name, _)| name == id) {
                *sum = sum.saturating_add(*w);
            } else {
                result.push((id.clone(), *w));
            }
        }
    }
    if let Some((_, sum)) = result
        .iter_mut()
        .find(|(name, _)| Some(name.as_str()) == boost)
    {
        *sum = sum.saturating_add(5);
    }
    result
}

/// 按能级与累计游戏毫秒计算已出块数（6 级每 2000 毫秒 1 块，7 级每 1000 毫秒 1 块，其余返回 0）。
pub fn blocks_by(tier: u8, t_ms: u64) -> u64 {
    match tier {
        6 => t_ms / 2000,
        7 => t_ms / 1000,
        _ => 0,
    }
}

/// 计算产出 `blocks` 块对应的介质消耗量（单位千分之一份，每块 100）。
pub fn medium_milli(blocks: u64) -> u64 {
    blocks.saturating_mul(100)
}
