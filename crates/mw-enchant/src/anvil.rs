//! 铁砧式耐久修补与自定义改名纯规则。
//!
//! 约束：零外部依赖、纯整数运算（无浮点、无墙钟、确定性）。

use std::fmt;

/// 双件合修时额外奖励的最大耐久度百分比（12%）。
pub const COMBINE_BONUS_PERCENT: u32 = 12;

/// 单份材料修补恢复的最大耐久度百分比（25%）。
pub const MATERIAL_REPAIR_PERCENT: u32 = 25;

/// 自定义物品名称最大字符数（按 Unicode 标量值计）。
pub const MAX_CUSTOM_NAME_CHARS: usize = 32;

/// 双件合修基础历练消耗。
pub const COMBINE_BASE_XP: u64 = 2;

/// 每份材料修补的基础历练消耗。
pub const MATERIAL_REPAIR_BASE_XP: u64 = 1;

/// 铁砧式修补或改名校验失败原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnvilError {
    /// 最大耐久度必须大于 0。
    ZeroMaxDurability,
    /// 当前耐久度超过上限。
    DurabilityOverflow {
        /// 当前耐久度。
        current: u32,
        /// 最大耐久度。
        max: u32,
    },
    /// 无需修补或材料数量为 0。
    NothingToRepair,
    /// 自定义名称去首尾空白后为空。
    EmptyName,
    /// 自定义名称超出字符数上限。
    NameTooLong {
        /// 实际字符数。
        len: usize,
        /// 允许的最大字符数。
        max: usize,
    },
    /// 自定义名称包含控制字符。
    ControlCharInName,
}

impl fmt::Display for AnvilError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroMaxDurability => f.write_str("最大耐久度必须大于 0"),
            Self::DurabilityOverflow { current, max } => {
                write!(f, "当前耐久度 {current} 超过上限 {max}")
            }
            Self::NothingToRepair => f.write_str("当前装备无需修补或未提供修补材料"),
            Self::EmptyName => f.write_str("自定义名称不能为空"),
            Self::NameTooLong { len, max } => {
                write!(f, "自定义名称长度为 {len}，超过上限 {max} 个字符")
            }
            Self::ControlCharInName => f.write_str("自定义名称不能包含控制字符"),
        }
    }
}

impl std::error::Error for AnvilError {}

/// 铁砧式修补结果计划。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RepairPlan {
    /// 修补后的耐久度（封顶于 `max_durability`）。
    pub new_durability: u32,
    /// 实际恢复的耐久度点数。
    pub restored: u32,
    /// 本次操作消耗的历练值（基础消耗 + 历史惩罚）。
    pub xp_cost: u64,
    /// 操作后的累计加工惩罚次数。
    pub new_prior_work: u32,
    /// 本次操作导致的惩罚历练递增量。
    pub penalty_delta: u64,
}

/// 根据历史加工次数计算附加历练惩罚：`2^prior_work - 1`（防溢出封顶）。
pub const fn prior_work_penalty(prior_work: u32) -> u64 {
    if prior_work == 0 {
        0
    } else if prior_work >= 63 {
        u64::MAX
    } else {
        (1u64 << prior_work) - 1
    }
}

/// 双件合修：保留主件耐久 + 副件耐久 + 12% 上限奖励（向下取整，封顶上限）。
///
/// 历练消耗 = `COMBINE_BASE_XP + prior_work_penalty(primary) + prior_work_penalty(secondary)`；
/// 惩罚计数更新为 `max(primary_prior_work, secondary_prior_work).saturating_add(1)`。
pub fn combine_repair(
    max_durability: u32,
    primary_durability: u32,
    secondary_durability: u32,
    primary_prior_work: u32,
    secondary_prior_work: u32,
) -> Result<RepairPlan, AnvilError> {
    if max_durability == 0 {
        return Err(AnvilError::ZeroMaxDurability);
    }
    if primary_durability > max_durability {
        return Err(AnvilError::DurabilityOverflow {
            current: primary_durability,
            max: max_durability,
        });
    }
    if secondary_durability > max_durability {
        return Err(AnvilError::DurabilityOverflow {
            current: secondary_durability,
            max: max_durability,
        });
    }
    if primary_durability == max_durability {
        return Err(AnvilError::NothingToRepair);
    }

    let bonus = ((max_durability as u64) * (COMBINE_BONUS_PERCENT as u64) / 100) as u32;
    let new_durability = (primary_durability as u64)
        .saturating_add(secondary_durability as u64)
        .saturating_add(bonus as u64)
        .min(max_durability as u64) as u32;
    let restored = new_durability.saturating_sub(primary_durability);

    let primary_pen = prior_work_penalty(primary_prior_work);
    let secondary_pen = prior_work_penalty(secondary_prior_work);
    let xp_cost = COMBINE_BASE_XP
        .saturating_add(primary_pen)
        .saturating_add(secondary_pen);
    let new_prior_work = primary_prior_work
        .max(secondary_prior_work)
        .saturating_add(1);
    let penalty_delta = prior_work_penalty(new_prior_work).saturating_sub(primary_pen);

    Ok(RepairPlan {
        new_durability,
        restored,
        xp_cost,
        new_prior_work,
        penalty_delta,
    })
}

/// 材料修补：每份材料恢复 25% 最大耐久（向下取整，至少 1 点，封顶上限）。
///
/// 实际计费份数不超过补满所需份数。
pub fn material_repair(
    max_durability: u32,
    current_durability: u32,
    material_count: u32,
    prior_work: u32,
) -> Result<RepairPlan, AnvilError> {
    if max_durability == 0 {
        return Err(AnvilError::ZeroMaxDurability);
    }
    if current_durability > max_durability {
        return Err(AnvilError::DurabilityOverflow {
            current: current_durability,
            max: max_durability,
        });
    }
    if current_durability == max_durability || material_count == 0 {
        return Err(AnvilError::NothingToRepair);
    }

    let per_unit = ((max_durability as u64) * (MATERIAL_REPAIR_PERCENT as u64) / 100).max(1);
    let missing = (max_durability - current_durability) as u64;
    let needed_units = missing.div_ceil(per_unit);
    let used_units = (material_count as u64).min(needed_units);
    let restored = per_unit.saturating_mul(used_units).min(missing) as u32;
    let new_durability = current_durability.saturating_add(restored);

    let pen = prior_work_penalty(prior_work);
    let xp_cost = MATERIAL_REPAIR_BASE_XP
        .saturating_mul(used_units)
        .saturating_add(pen);
    let new_prior_work = prior_work.saturating_add(1);
    let penalty_delta = prior_work_penalty(new_prior_work).saturating_sub(pen);

    Ok(RepairPlan {
        new_durability,
        restored,
        xp_cost,
        new_prior_work,
        penalty_delta,
    })
}

/// 校验并规范化自定义物品名称。
///
/// 去除首尾空白后须非空、长度不超过 [`MAX_CUSTOM_NAME_CHARS`] 个 Unicode 字符，
/// 且不包含任何控制字符（`char::is_control`）。
pub fn validate_custom_name(raw: &str) -> Result<String, AnvilError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AnvilError::EmptyName);
    }
    if trimmed.chars().any(char::is_control) {
        return Err(AnvilError::ControlCharInName);
    }
    let len = trimmed.chars().count();
    if len > MAX_CUSTOM_NAME_CHARS {
        return Err(AnvilError::NameTooLong {
            len,
            max: MAX_CUSTOM_NAME_CHARS,
        });
    }
    Ok(trimmed.to_owned())
}

#[cfg(test)]
mod tests;
