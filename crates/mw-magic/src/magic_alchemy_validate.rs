//! 自动化注魔/炼金多方块快照与跨体系互促规则的语义校验与消耗规划。
//!
//! 全部使用纯整数与显式不变量校验，确保所有互促规则保持可选增强（`optional = true`），
//! 不强绑主线纯工业底线配方。

use crate::essence::{Spectrum, ESSENCE_COUNT};
use crate::infusion::MAX_SIDE;
use crate::magic_alchemy_stability::{InstabilityRisk, MultiblockStability};
use crate::magic_alchemy_types::{MultiblockPhase, MultiblockView};
use crate::magic_cross_catalyst::{
    effective_duration_ms, effective_power_pct, CatalystRule, CROSS_CATALYST_RULES,
};
use std::fmt;

/// 单条标识字符串允许的最大字节数。
pub const MAX_KEY_BYTES: usize = 128;
/// 单条 `Spectrum` 编码后的固定字节数。
pub const SPECTRUM_BYTES: usize = ESSENCE_COUNT * 4;

/// 编解码与语义校验错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodecError {
    /// 魔数不匹配。
    InvalidMagic,
    /// 不支持的版本号。
    UnsupportedVersion(u8),
    /// 帧类型与预期不符。
    UnexpectedKind {
        /// 预期的帧类型。
        expected: u8,
        /// 实际读到的帧类型。
        found: u8,
    },
    /// 缓冲区提前结束。
    Truncated,
    /// 帧末尾存在多余字节。
    TrailingBytes(usize),
    /// 枚举标签非法。
    InvalidTag {
        /// 字段名。
        field: &'static str,
        /// 非法标签值。
        tag: u8,
    },
    /// 字符串长度超限或非法 UTF-8。
    InvalidString(&'static str),
    /// 字段值违背业务不变量。
    InvalidField {
        /// 字段名。
        field: &'static str,
        /// 不满足的不变量说明。
        reason: &'static str,
    },
}

impl fmt::Display for CodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CodecError::InvalidMagic => write!(f, "invalid alchemy codec magic"),
            CodecError::UnsupportedVersion(v) => write!(f, "unsupported codec version: {v}"),
            CodecError::UnexpectedKind { expected, found } => {
                write!(
                    f,
                    "unexpected frame kind: expected {expected}, found {found}"
                )
            }
            CodecError::Truncated => write!(f, "truncated alchemy codec frame"),
            CodecError::TrailingBytes(n) => write!(f, "trailing bytes in frame: {n}"),
            CodecError::InvalidTag { field, tag } => write!(f, "invalid tag {tag} for {field}"),
            CodecError::InvalidString(field) => write!(f, "invalid utf-8 or oversized {field}"),
            CodecError::InvalidField { field, reason } => write!(f, "invalid {field}: {reason}"),
        }
    }
}

impl std::error::Error for CodecError {}

/// 单次跨体系催化剂应用与消耗记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalystConsumption {
    /// 规则键。
    pub rule_id: String,
    /// 催化剂物品或谐质键。
    pub catalyst_key: String,
    /// 实际消耗数量；回退基础配方时为 0。
    pub consumed: u32,
    /// 生效耗时（游戏毫秒）。
    pub effective_ms: u64,
    /// 生效能耗百分比（0..=100）。
    pub effective_power_pct: u8,
}

pub(crate) fn check_key(s: &str, field: &'static str) -> Result<(), CodecError> {
    if s.is_empty() || s.len() > MAX_KEY_BYTES {
        return Err(CodecError::InvalidString(field));
    }
    Ok(())
}

pub(crate) fn check_unpaired(list: &[usize]) -> Result<(), CodecError> {
    let mut prev = 0usize;
    for &idx in list {
        if idx == 0 || idx > MAX_SIDE || idx <= prev {
            return Err(CodecError::InvalidField {
                field: "unpaired",
                reason: "must be strictly increasing in 1..=MAX_SIDE",
            });
        }
        prev = idx;
    }
    Ok(())
}

/// 校验单个稳定度快照的内部一致性。
pub fn validate_stability(stab: &MultiblockStability) -> Result<(), CodecError> {
    if stab.stabilizer_bonus < 0 {
        return Err(CodecError::InvalidField {
            field: "stabilizer_bonus",
            reason: "must be non-negative",
        });
    }
    if stab.base.required != stab.required {
        return Err(CodecError::InvalidField {
            field: "required",
            reason: "base and outer required must match",
        });
    }
    if stab.effective != stab.base.value.saturating_add(stab.stabilizer_bonus) {
        return Err(CodecError::InvalidField {
            field: "effective",
            reason: "must equal base.value + stabilizer_bonus",
        });
    }
    let expected_deficit = stab.required.saturating_sub(stab.effective).max(0);
    if stab.deficit != expected_deficit {
        return Err(CodecError::InvalidField {
            field: "deficit",
            reason: "must match required - effective clamped at 0",
        });
    }
    if stab.risk != InstabilityRisk::from_deficit(stab.deficit) {
        return Err(CodecError::InvalidField {
            field: "risk",
            reason: "must match InstabilityRisk::from_deficit",
        });
    }
    check_unpaired(&stab.base.unpaired)?;
    check_unpaired(&stab.unpaired)?;
    if stab.base.unpaired != stab.unpaired {
        return Err(CodecError::InvalidField {
            field: "unpaired",
            reason: "base and outer unpaired must match",
        });
    }
    Ok(())
}

/// 校验多方块只读快照的阶段与字段不变量。
pub fn validate_view(view: &MultiblockView) -> Result<(), CodecError> {
    if view.elapsed_ms > view.total_ms {
        return Err(CodecError::InvalidField {
            field: "elapsed_ms",
            reason: "exceeds total_ms",
        });
    }
    if let Some(id) = &view.recipe_id {
        check_key(id, "recipe_id")?;
    }
    if let Some(stab) = &view.stability {
        validate_stability(stab)?;
    }
    match view.phase {
        MultiblockPhase::Idle => {
            if view.recipe_id.is_some() || view.stability.is_some() || view.total_ms != 0 {
                return Err(CodecError::InvalidField {
                    field: "phase",
                    reason: "idle view must not carry active job state",
                });
            }
        }
        MultiblockPhase::Loading => {
            if view.recipe_id.is_none() || view.stability.is_none() || view.elapsed_ms != 0 {
                return Err(CodecError::InvalidField {
                    field: "phase",
                    reason: "loading view needs recipe/stability and zero elapsed_ms",
                });
            }
        }
        MultiblockPhase::Processing { elapsed_ms } => {
            if view.recipe_id.is_none() || view.stability.is_none() || elapsed_ms != view.elapsed_ms
            {
                return Err(CodecError::InvalidField {
                    field: "phase",
                    reason: "processing elapsed_ms must match view",
                });
            }
        }
        MultiblockPhase::Completed => {
            if view.elapsed_ms != view.total_ms {
                return Err(CodecError::InvalidField {
                    field: "elapsed_ms",
                    reason: "completed view must have elapsed_ms == total_ms",
                });
            }
        }
        MultiblockPhase::Aborted { .. } => {}
    }
    Ok(())
}

/// 校验单条跨体系互促规则是否符合独立可选与数值边界约定。
pub fn validate_catalyst_rule(rule: &CatalystRule) -> Result<(), CodecError> {
    check_key(rule.id, "rule.id")?;
    check_key(rule.target_key, "rule.target_key")?;
    check_key(rule.catalyst_key, "rule.catalyst_key")?;
    if !rule.optional {
        return Err(CodecError::InvalidField {
            field: "optional",
            reason: "cross-line catalyst rule must remain optional",
        });
    }
    if rule.catalyst_cost == 0 {
        return Err(CodecError::InvalidField {
            field: "catalyst_cost",
            reason: "must be positive",
        });
    }
    if rule.boosted_ms > rule.base_ms {
        return Err(CodecError::InvalidField {
            field: "boosted_ms",
            reason: "must not exceed base_ms",
        });
    }
    if rule.power_discount_pct > 100 {
        return Err(CodecError::InvalidField {
            field: "power_discount_pct",
            reason: "must be within 0..=100",
        });
    }
    Ok(())
}

/// 校验内置全部互促规则。
pub fn validate_all_catalyst_rules() -> Result<(), CodecError> {
    for rule in CROSS_CATALYST_RULES {
        validate_catalyst_rule(rule)?;
    }
    Ok(())
}

/// 根据当前可用催化剂数量生成一次确定性的消耗记录；不足时回退基础值且消耗为 0。
pub fn plan_catalyst_consumption(
    rule: &CatalystRule,
    catalyst_available: u32,
) -> Result<CatalystConsumption, CodecError> {
    validate_catalyst_rule(rule)?;
    let (effective_ms, consumed) = effective_duration_ms(rule, catalyst_available);
    let effective_power_pct = effective_power_pct(rule, catalyst_available);
    Ok(CatalystConsumption {
        rule_id: rule.id.to_owned(),
        catalyst_key: rule.catalyst_key.to_owned(),
        consumed,
        effective_ms,
        effective_power_pct,
    })
}

/// 将 `Spectrum` 编码为固定小端序字节数组。
pub fn encode_spectrum(spec: &Spectrum) -> [u8; SPECTRUM_BYTES] {
    let mut out = [0u8; SPECTRUM_BYTES];
    for (i, val) in spec.0.iter().enumerate() {
        out[i * 4..(i + 1) * 4].copy_from_slice(&val.to_le_bytes());
    }
    out
}

/// 从固定小端序字节切片解码 `Spectrum`。
pub fn decode_spectrum(bytes: &[u8]) -> Result<Spectrum, CodecError> {
    if bytes.len() != SPECTRUM_BYTES {
        return Err(if bytes.len() < SPECTRUM_BYTES {
            CodecError::Truncated
        } else {
            CodecError::TrailingBytes(bytes.len() - SPECTRUM_BYTES)
        });
    }
    let mut arr = [0u32; ESSENCE_COUNT];
    for (i, slot) in arr.iter_mut().enumerate() {
        let s = &bytes[i * 4..(i + 1) * 4];
        *slot = u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
    }
    Ok(Spectrum(arr))
}
