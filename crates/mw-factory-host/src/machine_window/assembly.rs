//! 分段装配线的缺料与交接原因：机器窗口原因码和附带读数。

use super::{MissingRow, WindowState};
use mw_mod_machine::AssemblyWait;

/// 装配段缺料，`reason_item` 为实际段号，`missing` 记录入口现量和一批用量。
pub const ASSEMBLY_MISSING: u8 = 75;
/// 下游装配段被占用，`reason_item` 为该段实际段号。
pub const ASSEMBLY_OCCUPIED: u8 = 76;
/// 首段开工前无法为产物预留一批输出空间。
pub const ASSEMBLY_OUTPUT_SPACE: u8 = 77;
/// 选定配方的段数和线长不符，`reason_item` 为配方需要的段数。
pub const ASSEMBLY_LENGTH: u8 = 78;

pub(super) struct AssemblyReason {
    pub(super) code: u8,
    pub(super) stage: Option<usize>,
    pub(super) missing: Option<MissingRow>,
}

pub(super) fn assembly_reason(
    wait: AssemblyWait,
    name: impl Fn(u32) -> Option<String>,
) -> Option<AssemblyReason> {
    let (code, stage, missing) = match wait {
        AssemblyWait::Missing {
            stage,
            item,
            have,
            need,
        } => (
            ASSEMBLY_MISSING,
            Some(stage),
            Some(MissingRow {
                key: name(item)?,
                fluid: false,
                have,
                need,
            }),
        ),
        AssemblyWait::Occupied { stage } => (ASSEMBLY_OCCUPIED, Some(stage), None),
        AssemblyWait::OutputSpace => (ASSEMBLY_OUTPUT_SPACE, None, None),
        AssemblyWait::Length { need } => (ASSEMBLY_LENGTH, Some(need), None),
    };
    Some(AssemblyReason {
        code,
        stage,
        missing,
    })
}

/// 装配等待原因盖过通用停工原因；暂停时保留原读数。
pub(super) fn assembly_override(
    assembly: Option<AssemblyReason>,
    state: WindowState,
    base: (u8, Option<String>, Vec<MissingRow>),
) -> (u8, Option<String>, Vec<MissingRow>) {
    match assembly {
        Some(wait) if state != WindowState::Paused => (
            wait.code,
            wait.stage.map(|stage| stage.to_string()),
            wait.missing.into_iter().collect(),
        ),
        _ => base,
    }
}
