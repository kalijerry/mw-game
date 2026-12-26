//! 铁砧式耐久修补与自定义改名事务预览与校验辅助（纯函数、确定性、无副作用）。
//!
//! 规则计算统一委托给 [`mw_enchant::anvil`]；本模块负责组装请求、校验历练余额
//! 与改名合法性，并返回稳定错误码供单机与服务端共用。

use mw_enchant::anvil::{
    combine_repair, material_repair, prior_work_penalty, validate_custom_name, AnvilError,
    RepairPlan,
};
use std::fmt;

/// 自定义改名的基础历练消耗。
pub const RENAME_BASE_XP: u64 = 1;

/// 铁砧事务请求。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnvilRequest {
    /// 双件合修（可选同步改名）。
    CombineRepair {
        /// 装备最大耐久度。
        max_durability: u32,
        /// 主件当前耐久度。
        primary_durability: u32,
        /// 副件当前耐久度。
        secondary_durability: u32,
        /// 主件历史加工惩罚次数。
        primary_prior_work: u32,
        /// 副件历史加工惩罚次数。
        secondary_prior_work: u32,
        /// 可选新自定义名称。
        new_name: Option<String>,
    },
    /// 材料修补（可选同步改名）。
    MaterialRepair {
        /// 装备最大耐久度。
        max_durability: u32,
        /// 当前耐久度。
        current_durability: u32,
        /// 提供的修补材料份数。
        material_count: u32,
        /// 历史加工惩罚次数。
        prior_work: u32,
        /// 可选新自定义名称。
        new_name: Option<String>,
    },
    /// 纯改名（保留当前耐久度与历史加工惩罚次数）。
    Rename {
        /// 当前耐久度。
        current_durability: u32,
        /// 历史加工惩罚次数。
        prior_work: u32,
        /// 新自定义名称。
        new_name: String,
    },
}

/// 铁砧事务预览结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnvilPreview {
    /// 执行后的耐久度。
    pub new_durability: u32,
    /// 实际恢复的耐久度点数（纯改名为 0）。
    pub restored: u32,
    /// 执行后的累计加工惩罚次数。
    pub new_prior_work: u32,
    /// 本次操作导致的惩罚历练递增量（纯改名为 0）。
    pub penalty_delta: u64,
    /// 规范化后的可选新名称（未改名时为 `None`）。
    pub new_name: Option<String>,
    /// 本次事务所需历练等级/点数。
    pub required_xp: u64,
}

/// 铁砧事务校验失败原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnvilTxError {
    /// 底层修补或改名规则校验失败。
    Rule(AnvilError),
    /// 玩家历练不足以支付本次事务消耗。
    InsufficientXp {
        /// 所需历练等级/点数。
        required: u64,
        /// 当前可用历练等级/点数。
        available: u64,
    },
}

impl AnvilTxError {
    /// 稳定错误码（供协议、日志与界面映射）。
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Rule(AnvilError::ZeroMaxDurability) => "zero_max_durability",
            Self::Rule(AnvilError::DurabilityOverflow { .. }) => "durability_overflow",
            Self::Rule(AnvilError::NothingToRepair) => "nothing_to_repair",
            Self::Rule(AnvilError::EmptyName) => "empty_name",
            Self::Rule(AnvilError::NameTooLong { .. }) => "name_too_long",
            Self::Rule(AnvilError::ControlCharInName) => "control_char_in_name",
            Self::InsufficientXp { .. } => "insufficient_xp",
        }
    }
}

impl From<AnvilError> for AnvilTxError {
    fn from(err: AnvilError) -> Self {
        Self::Rule(err)
    }
}

impl fmt::Display for AnvilTxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rule(err) => err.fmt(f),
            Self::InsufficientXp {
                required,
                available,
            } => write!(f, "历练不足：需要 {required}，当前仅有 {available}"),
        }
    }
}

impl std::error::Error for AnvilTxError {}

fn repair_preview(plan: RepairPlan, new_name: Option<&str>) -> Result<AnvilPreview, AnvilTxError> {
    let normalized = new_name.map(validate_custom_name).transpose()?;
    let required_xp = if normalized.is_some() {
        plan.xp_cost.saturating_add(RENAME_BASE_XP)
    } else {
        plan.xp_cost
    };
    Ok(AnvilPreview {
        new_durability: plan.new_durability,
        restored: plan.restored,
        new_prior_work: plan.new_prior_work,
        penalty_delta: plan.penalty_delta,
        new_name: normalized,
        required_xp,
    })
}

/// 预览并校验一次铁砧事务（纯函数，无副作用）。
///
/// 先校验耐久/材料与改名规则，再核对 `player_xp_levels` 是否足以支付所需历练。
pub fn preview_anvil_tx(
    req: &AnvilRequest,
    player_xp_levels: u64,
) -> Result<AnvilPreview, AnvilTxError> {
    let preview = match req {
        AnvilRequest::CombineRepair {
            max_durability,
            primary_durability,
            secondary_durability,
            primary_prior_work,
            secondary_prior_work,
            new_name,
        } => {
            let plan = combine_repair(
                *max_durability,
                *primary_durability,
                *secondary_durability,
                *primary_prior_work,
                *secondary_prior_work,
            )?;
            repair_preview(plan, new_name.as_deref())?
        }
        AnvilRequest::MaterialRepair {
            max_durability,
            current_durability,
            material_count,
            prior_work,
            new_name,
        } => {
            let plan = material_repair(
                *max_durability,
                *current_durability,
                *material_count,
                *prior_work,
            )?;
            repair_preview(plan, new_name.as_deref())?
        }
        AnvilRequest::Rename {
            current_durability,
            prior_work,
            new_name,
        } => {
            let normalized = validate_custom_name(new_name)?;
            let required_xp = RENAME_BASE_XP.saturating_add(prior_work_penalty(*prior_work));
            AnvilPreview {
                new_durability: *current_durability,
                restored: 0,
                new_prior_work: *prior_work,
                penalty_delta: 0,
                new_name: Some(normalized),
                required_xp,
            }
        }
    };
    if player_xp_levels < preview.required_xp {
        return Err(AnvilTxError::InsufficientXp {
            required: preview.required_xp,
            available: player_xp_levels,
        });
    }
    Ok(preview)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_enchant::anvil::{COMBINE_BASE_XP, MAX_CUSTOM_NAME_CHARS};

    #[test]
    fn combine_repair_without_and_with_rename() {
        let req = AnvilRequest::CombineRepair {
            max_durability: 200,
            primary_durability: 50,
            secondary_durability: 60,
            primary_prior_work: 0,
            secondary_prior_work: 0,
            new_name: None,
        };
        let p = preview_anvil_tx(&req, COMBINE_BASE_XP).unwrap();
        assert_eq!(p.new_durability, 134);
        assert_eq!(p.restored, 84);
        assert_eq!(p.new_prior_work, 1);
        assert_eq!(p.penalty_delta, 1);
        assert_eq!(p.new_name, None);
        assert_eq!(p.required_xp, COMBINE_BASE_XP);

        let renamed = AnvilRequest::CombineRepair {
            max_durability: 100,
            primary_durability: 60,
            secondary_durability: 50,
            primary_prior_work: 2,
            secondary_prior_work: 1,
            new_name: Some("  星铁重镐  ".to_owned()),
        };
        let p2 = preview_anvil_tx(&renamed, 10).unwrap();
        assert_eq!(p2.new_durability, 100);
        assert_eq!(p2.new_name.as_deref(), Some("星铁重镐"));
        assert_eq!(p2.required_xp, COMBINE_BASE_XP + 3 + 1 + RENAME_BASE_XP);
    }

    #[test]
    fn material_repair_and_insufficient_xp() {
        let req = AnvilRequest::MaterialRepair {
            max_durability: 100,
            current_durability: 60,
            material_count: 10,
            prior_work: 2,
            new_name: None,
        };
        let ok = preview_anvil_tx(&req, 5).unwrap();
        assert_eq!(ok.new_durability, 100);
        assert_eq!(ok.restored, 40);
        assert_eq!(ok.required_xp, 5);
        let err = preview_anvil_tx(&req, 4).unwrap_err();
        assert_eq!(err.code(), "insufficient_xp");

        let zero_mat = AnvilRequest::MaterialRepair {
            max_durability: 100,
            current_durability: 60,
            material_count: 0,
            prior_work: 0,
            new_name: None,
        };
        let err_zero = preview_anvil_tx(&zero_mat, 10).unwrap_err();
        assert_eq!(err_zero, AnvilTxError::Rule(AnvilError::NothingToRepair));
        assert_eq!(err_zero.code(), "nothing_to_repair");
    }

    #[test]
    fn rename_only_and_invalid_names() {
        let ok_req = AnvilRequest::Rename {
            current_durability: 77,
            prior_work: 2,
            new_name: "  开山刃 ".to_owned(),
        };
        let ok = preview_anvil_tx(&ok_req, 4).unwrap();
        assert_eq!(ok.new_durability, 77);
        assert_eq!(ok.restored, 0);
        assert_eq!(ok.new_prior_work, 2);
        assert_eq!(ok.penalty_delta, 0);
        assert_eq!(ok.new_name.as_deref(), Some("开山刃"));
        assert_eq!(ok.required_xp, RENAME_BASE_XP + 3);

        for (raw, code) in [
            ("   ".to_owned(), "empty_name"),
            ("坏\n名".to_owned(), "control_char_in_name"),
            ("刃".repeat(MAX_CUSTOM_NAME_CHARS + 1), "name_too_long"),
        ] {
            let req = AnvilRequest::Rename {
                current_durability: 10,
                prior_work: 0,
                new_name: raw,
            };
            assert_eq!(preview_anvil_tx(&req, 10).unwrap_err().code(), code);
        }
    }
}
