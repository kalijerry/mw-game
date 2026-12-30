//! 洁净室诊断快照枚举与字节标签的双向映射。

use crate::diag_codec_types::DiagCodecError;
use crate::self_check::{CleanroomStatus, PollutionKind, RepairAction};
use crate::stability::StabilityPhase;

pub(crate) fn status_to_u8(status: CleanroomStatus) -> u8 {
    match status {
        CleanroomStatus::Ready => 0,
        CleanroomStatus::Degraded => 1,
        CleanroomStatus::Failed => 2,
    }
}

pub(crate) fn status_from_u8(value: u8) -> Result<CleanroomStatus, DiagCodecError> {
    match value {
        0 => Ok(CleanroomStatus::Ready),
        1 => Ok(CleanroomStatus::Degraded),
        2 => Ok(CleanroomStatus::Failed),
        _ => Err(DiagCodecError::InvalidEnum {
            field: "status",
            value,
        }),
    }
}

pub(crate) fn pollution_kind_to_u8(kind: PollutionKind) -> u8 {
    match kind {
        PollutionKind::ExhaustLeak => 0,
        PollutionKind::ForeignBlock => 1,
        PollutionKind::UnsealedDoor => 2,
        PollutionKind::DustSource => 3,
    }
}

pub(crate) fn pollution_kind_from_u8(value: u8) -> Result<PollutionKind, DiagCodecError> {
    match value {
        0 => Ok(PollutionKind::ExhaustLeak),
        1 => Ok(PollutionKind::ForeignBlock),
        2 => Ok(PollutionKind::UnsealedDoor),
        3 => Ok(PollutionKind::DustSource),
        _ => Err(DiagCodecError::InvalidEnum {
            field: "pollution_kind",
            value,
        }),
    }
}

pub(crate) fn action_to_u8(action: RepairAction) -> u8 {
    match action {
        RepairAction::SealLeak => 0,
        RepairAction::InstallDoor => 1,
        RepairAction::CloseDoor => 2,
        RepairAction::InstallFilter => 3,
        RepairAction::ReplaceFilter => 4,
        RepairAction::RestorePower => 5,
        RepairAction::RemovePollution => 6,
        RepairAction::PartitionRoom => 7,
        RepairAction::LoadChunks => 8,
        RepairAction::FixSeed => 9,
        RepairAction::None => 10,
    }
}

pub(crate) fn action_from_u8(value: u8) -> Result<RepairAction, DiagCodecError> {
    match value {
        0 => Ok(RepairAction::SealLeak),
        1 => Ok(RepairAction::InstallDoor),
        2 => Ok(RepairAction::CloseDoor),
        3 => Ok(RepairAction::InstallFilter),
        4 => Ok(RepairAction::ReplaceFilter),
        5 => Ok(RepairAction::RestorePower),
        6 => Ok(RepairAction::RemovePollution),
        7 => Ok(RepairAction::PartitionRoom),
        8 => Ok(RepairAction::LoadChunks),
        9 => Ok(RepairAction::FixSeed),
        10 => Ok(RepairAction::None),
        _ => Err(DiagCodecError::InvalidEnum {
            field: "repair_action",
            value,
        }),
    }
}

pub(crate) fn phase_to_u8(phase: StabilityPhase) -> u8 {
    match phase {
        StabilityPhase::Stable => 0,
        StabilityPhase::Buffering => 1,
        StabilityPhase::Destabilized => 2,
    }
}

pub(crate) fn phase_from_u8(value: u8) -> Result<StabilityPhase, DiagCodecError> {
    match value {
        0 => Ok(StabilityPhase::Stable),
        1 => Ok(StabilityPhase::Buffering),
        2 => Ok(StabilityPhase::Destabilized),
        _ => Err(DiagCodecError::InvalidEnum {
            field: "stability_phase",
            value,
        }),
    }
}
