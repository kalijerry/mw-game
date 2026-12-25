//! `authority-mainline` 账本的版本化 JSON 编解码与严格完整性校验。

use crate::ids::MAINLINE_SAVE_VERSION;
use crate::progress::{MainlineError, MainlineLedger, ALL_MILESTONES_MASK};
use crate::sanctum::ALL_PEDESTALS_MASK;

/// 将主线账本编码为版本化 UTF-8 JSON 字节。
pub fn encode_ledger(ledger: &MainlineLedger) -> Result<Vec<u8>, MainlineError> {
    validate_ledger(ledger)?;
    serde_json::to_vec(ledger).map_err(|err| MainlineError::CorruptData(err.to_string()))
}

/// 解码并严格校验版本化主线账本字节；截断、损坏、未知版本或脏掩码一律报错。
pub fn decode_ledger(bytes: &[u8]) -> Result<MainlineLedger, MainlineError> {
    if bytes.is_empty() {
        return Err(MainlineError::CorruptData("存档字节为空".to_string()));
    }
    let header: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|err| MainlineError::CorruptData(err.to_string()))?;
    let version = header
        .get("version")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| MainlineError::CorruptData("缺少整数 version 字段".to_string()))?;
    let version_u32 = u32::try_from(version)
        .map_err(|_| MainlineError::CorruptData("version 字段超出 u32 范围".to_string()))?;
    if version_u32 != MAINLINE_SAVE_VERSION {
        return Err(MainlineError::UnsupportedVersion(version_u32));
    }

    let ledger: MainlineLedger =
        serde_json::from_slice(bytes).map_err(|err| MainlineError::CorruptData(err.to_string()))?;
    validate_ledger(&ledger)?;
    Ok(ledger)
}

fn validate_ledger(ledger: &MainlineLedger) -> Result<(), MainlineError> {
    if ledger.version != MAINLINE_SAVE_VERSION {
        return Err(MainlineError::UnsupportedVersion(ledger.version));
    }
    if ledger.milestones_mask & !ALL_MILESTONES_MASK != 0 {
        return Err(MainlineError::InvalidMilestone(
            ledger.milestones_mask & !ALL_MILESTONES_MASK,
        ));
    }
    if ledger.pedestals.lit_mask & !ALL_PEDESTALS_MASK != 0 {
        return Err(MainlineError::CorruptData(format!(
            "门座掩码超出低 4 位：{:#x}",
            ledger.pedestals.lit_mask
        )));
    }
    if ledger.cleared && (ledger.clear_ms.is_none() || ledger.clear_count == 0) {
        return Err(MainlineError::CorruptData(
            "cleared=true 时必须同时具备 clear_ms 与正数 clear_count".to_string(),
        ));
    }
    if let Some(warden) = ledger.warden {
        if !warden.is_valid() {
            return Err(MainlineError::CorruptData(
                "首领状态不变量被破坏（生命/晶柱/阶段不一致）".to_string(),
            ));
        }
    }
    Ok(())
}
