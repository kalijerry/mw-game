//! 铁砧耐久修补与自定义改名事务的权威执行与回执辅助。
//!
//! 规则校验与历练估算委托给 [`mw_actions::enchant::preview_anvil_tx`]，
//! 本模块补充材料余额核对、稳定错误码与待扣历练/耐久/名称回执，供权威命令层调用。

use mw_actions::enchant::{preview_anvil_tx, AnvilPreview, AnvilRequest, AnvilTxError};
use std::fmt;

/// 铁砧事务执行成功后的权威回执。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnvilReceipt {
    /// 执行后的目标耐久度。
    pub new_durability: u32,
    /// 实际恢复的耐久度点数（纯改名为 0）。
    pub restored: u32,
    /// 执行后的累计加工惩罚次数。
    pub new_prior_work: u32,
    /// 本次操作导致的惩罚历练递增量（纯改名为 0）。
    pub penalty_delta: u64,
    /// 规范化后的可选新名称（未改名时为 `None`）。
    pub new_name: Option<String>,
    /// 本次事务待扣除的历练等级。
    pub xp_levels_cost: u64,
    /// 执行后剩余的历练等级。
    pub remaining_xp_levels: u64,
    /// 本次事务待消耗的修补材料数量（非材料修补为 0）。
    pub material_consumed: u32,
}

/// 铁砧事务权威执行失败原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnvilExecError {
    /// 底层修补、改名或历练余额校验失败。
    Tx(AnvilTxError),
    /// 修补材料不足以支付本次材料修补。
    InsufficientMaterial {
        /// 所需材料份数。
        required: u32,
        /// 当前可用材料份数。
        available: u32,
    },
}

impl AnvilExecError {
    /// 稳定错误码（供回执、日志与协议映射）。
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Tx(err) => err.code(),
            Self::InsufficientMaterial { .. } => "insufficient_material",
        }
    }
}

impl From<AnvilTxError> for AnvilExecError {
    fn from(err: AnvilTxError) -> Self {
        Self::Tx(err)
    }
}

impl fmt::Display for AnvilExecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tx(err) => err.fmt(f),
            Self::InsufficientMaterial {
                required,
                available,
            } => write!(f, "修补材料不足：需要 {required}，当前仅有 {available}"),
        }
    }
}

impl std::error::Error for AnvilExecError {}

/// 将已通过校验的铁砧预览结果封装为权威回执。
pub fn anvil_receipt(
    req: &AnvilRequest,
    preview: &AnvilPreview,
    player_xp_levels: u64,
) -> AnvilReceipt {
    let material_consumed = match req {
        AnvilRequest::MaterialRepair { material_count, .. } => *material_count,
        AnvilRequest::CombineRepair { .. } | AnvilRequest::Rename { .. } => 0,
    };
    AnvilReceipt {
        new_durability: preview.new_durability,
        restored: preview.restored,
        new_prior_work: preview.new_prior_work,
        penalty_delta: preview.penalty_delta,
        new_name: preview.new_name.clone(),
        xp_levels_cost: preview.required_xp,
        remaining_xp_levels: player_xp_levels.saturating_sub(preview.required_xp),
        material_consumed,
    }
}

/// 执行铁砧修补或改名事务的权威校验并生成回执（纯函数、确定性、无副作用）。
///
/// 先校验材料是否充足，再委托 [`preview_anvil_tx`] 校验耐久、改名合法性与历练余额。
pub fn execute_anvil_tx(
    req: &AnvilRequest,
    available_materials: u32,
    player_xp_levels: u64,
) -> Result<AnvilReceipt, AnvilExecError> {
    if let AnvilRequest::MaterialRepair { material_count, .. } = req {
        if available_materials < *material_count {
            return Err(AnvilExecError::InsufficientMaterial {
                required: *material_count,
                available: available_materials,
            });
        }
    }
    let preview = preview_anvil_tx(req, player_xp_levels)?;
    Ok(anvil_receipt(req, &preview, player_xp_levels))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_actions::enchant::RENAME_BASE_XP;

    const COMBINE_BASE_XP: u64 = 2;
    const MAX_CUSTOM_NAME_CHARS: usize = 32;

    #[test]
    fn combine_repair_receipt_matches_preview() {
        let req = AnvilRequest::CombineRepair {
            max_durability: 200,
            primary_durability: 50,
            secondary_durability: 60,
            primary_prior_work: 0,
            secondary_prior_work: 0,
            new_name: Some("  星铁重镐  ".to_owned()),
        };
        let expected_cost = COMBINE_BASE_XP + RENAME_BASE_XP;
        let receipt = execute_anvil_tx(&req, 0, 10).unwrap();
        assert_eq!(receipt.new_durability, 134);
        assert_eq!(receipt.restored, 84);
        assert_eq!(receipt.new_prior_work, 1);
        assert_eq!(receipt.penalty_delta, 1);
        assert_eq!(receipt.new_name.as_deref(), Some("星铁重镐"));
        assert_eq!(receipt.xp_levels_cost, expected_cost);
        assert_eq!(receipt.remaining_xp_levels, 10 - expected_cost);
        assert_eq!(receipt.material_consumed, 0);
    }

    #[test]
    fn material_repair_consumes_material_and_checks_shortage() {
        let req = AnvilRequest::MaterialRepair {
            max_durability: 100,
            current_durability: 60,
            material_count: 10,
            prior_work: 2,
            new_name: None,
        };
        let receipt = execute_anvil_tx(&req, 12, 8).unwrap();
        assert_eq!(receipt.new_durability, 100);
        assert_eq!(receipt.restored, 40);
        assert_eq!(receipt.xp_levels_cost, 5);
        assert_eq!(receipt.remaining_xp_levels, 3);
        assert_eq!(receipt.material_consumed, 10);

        let err = execute_anvil_tx(&req, 9, 8).unwrap_err();
        assert_eq!(err.code(), "insufficient_material");
        assert_eq!(
            err,
            AnvilExecError::InsufficientMaterial {
                required: 10,
                available: 9,
            }
        );

        let zero_mat = AnvilRequest::MaterialRepair {
            max_durability: 100,
            current_durability: 60,
            material_count: 0,
            prior_work: 0,
            new_name: None,
        };
        let err_zero = execute_anvil_tx(&zero_mat, 0, 10).unwrap_err();
        assert_eq!(err_zero.code(), "nothing_to_repair");
    }

    #[test]
    fn rename_only_succeeds_and_preserves_durability_and_penalty() {
        let req = AnvilRequest::Rename {
            current_durability: 77,
            prior_work: 2,
            new_name: "  开山刃 ".to_owned(),
        };
        let receipt = execute_anvil_tx(&req, 0, 6).unwrap();
        assert_eq!(receipt.new_durability, 77);
        assert_eq!(receipt.restored, 0);
        assert_eq!(receipt.new_prior_work, 2);
        assert_eq!(receipt.penalty_delta, 0);
        assert_eq!(receipt.new_name.as_deref(), Some("开山刃"));
        assert_eq!(receipt.xp_levels_cost, RENAME_BASE_XP + 3);
        assert_eq!(receipt.remaining_xp_levels, 2);
        assert_eq!(receipt.material_consumed, 0);
    }

    #[test]
    fn rejects_insufficient_xp() {
        let req = AnvilRequest::MaterialRepair {
            max_durability: 100,
            current_durability: 60,
            material_count: 10,
            prior_work: 2,
            new_name: None,
        };
        let err = execute_anvil_tx(&req, 10, 4).unwrap_err();
        assert_eq!(err.code(), "insufficient_xp");
        assert_eq!(
            err,
            AnvilExecError::Tx(AnvilTxError::InsufficientXp {
                required: 5,
                available: 4,
            })
        );
    }

    #[test]
    fn rejects_control_chars_and_overlong_names() {
        let cases = [
            ("   ".to_owned(), "empty_name"),
            ("坏\n名".to_owned(), "control_char_in_name"),
            ("坏\0名".to_owned(), "control_char_in_name"),
            ("刃".repeat(MAX_CUSTOM_NAME_CHARS + 1), "name_too_long"),
        ];
        for (raw, expected_code) in cases {
            let req = AnvilRequest::Rename {
                current_durability: 50,
                prior_work: 0,
                new_name: raw,
            };
            let err = execute_anvil_tx(&req, 0, 10).unwrap_err();
            assert_eq!(err.code(), expected_code);
        }
    }
}
