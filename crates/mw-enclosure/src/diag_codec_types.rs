//! 洁净室自检报告与稳定性快照的二进制编解码类型与校验规则。

use std::fmt;

use mw_world::BlockPos;

use crate::self_check::{CleanroomReport, CleanroomStatus, PollutionKind, RepairAction};
use crate::stability::{StabilitySnapshot, MAX_CLEANLINESS_MILLI};

/// 二进制快照魔数。
pub const DIAG_CODEC_MAGIC: [u8; 4] = *b"MWCD";

/// 当前二进制快照格式版本。
pub const DIAG_CODEC_VERSION: u8 = 1;

/// 单份快照允许的最大编码字节数（64 KiB）。
pub const DIAG_CODEC_MAX_BYTES: usize = 64 * 1024;

/// 单类坐标列表允许的最大条数。
pub const DIAG_MAX_COORDS: usize = 1024;

/// 单份快照允许的最大污染源记录数。
pub const DIAG_MAX_POLLUTION: usize = 256;

/// 单份快照允许的最大修复提示数。
pub const DIAG_MAX_HINTS: usize = 512;

/// 单条文本说明允许的最大 UTF-8 字节数。
pub const DIAG_MAX_TEXT_BYTES: usize = 256;

/// 编解码与校验错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagCodecError {
    /// 魔数不匹配。
    BadMagic,
    /// 不支持的格式版本号。
    UnsupportedVersion(u8),
    /// 保留标志位非零。
    InvalidFlags(u8),
    /// 编码长度超过上限。
    PayloadTooLarge(usize),
    /// 数据意外截断。
    Truncated,
    /// 正文后存在多余字节。
    TrailingBytes(usize),
    /// 枚举标签无效。
    InvalidEnum {
        /// 字段名称。
        field: &'static str,
        /// 非法标签值。
        value: u8,
    },
    /// 数值超出合法范围。
    ValueOutOfRange {
        /// 字段名称。
        field: &'static str,
        /// 非法数值。
        value: u64,
    },
    /// 集合条数超出上限。
    CountLimitExceeded {
        /// 字段名称。
        field: &'static str,
        /// 实际条数。
        count: usize,
        /// 允许上限。
        max: usize,
    },
    /// 列表未按规范顺序排列或存在重复项。
    UnsortedOrDuplicate(&'static str),
    /// 文本字段不是合法 UTF-8 或超长。
    InvalidText,
    /// 校验和不匹配。
    ChecksumMismatch,
}

impl fmt::Display for DiagCodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadMagic => f.write_str("洁净室诊断快照魔数不匹配"),
            Self::UnsupportedVersion(v) => write!(f, "不支持的洁净室诊断快照版本：{v}"),
            Self::InvalidFlags(flags) => write!(f, "洁净室诊断快照存在非法标志位：0x{flags:02x}"),
            Self::PayloadTooLarge(n) => write!(f, "洁净室诊断快照长度超限：{n} 字节"),
            Self::Truncated => f.write_str("洁净室诊断快照数据截断"),
            Self::TrailingBytes(n) => write!(f, "洁净室诊断快照存在 {n} 字节尾部冗余"),
            Self::InvalidEnum { field, value } => {
                write!(f, "字段 {field} 包含无效枚举值：{value}")
            }
            Self::ValueOutOfRange { field, value } => {
                write!(f, "字段 {field} 数值越界：{value}")
            }
            Self::CountLimitExceeded { field, count, max } => {
                write!(f, "字段 {field} 条数超限：{count} > {max}")
            }
            Self::UnsortedOrDuplicate(field) => write!(f, "字段 {field} 未严格排序或包含重复项"),
            Self::InvalidText => f.write_str("洁净室诊断快照文本字段非法"),
            Self::ChecksumMismatch => f.write_str("洁净室诊断快照校验和不匹配"),
        }
    }
}

impl std::error::Error for DiagCodecError {}

/// 可序列化的污染源记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagPollutionRecord {
    /// 污染源世界坐标（64 位）。
    pub pos: BlockPos,
    /// 污染源类别。
    pub kind: PollutionKind,
    /// 持续造成的洁净度扣减百分比（0..=100）。
    pub penalty_pct: u8,
    /// 面向玩家的简短说明。
    pub note: String,
}

/// 可序列化的修复提示记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagHintRecord {
    /// 建议动作。
    pub action: RepairAction,
    /// 相关问题格坐标（64 位）；无单一坐标时为 `None`。
    pub target: Option<BlockPos>,
    /// 简短说明文案。
    pub summary: String,
}

/// 可跨进程或存档传输的洁净室诊断与失稳倒计时快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanroomDiagSnapshot {
    /// 综合状态。
    pub status: CleanroomStatus,
    /// 当前洁净度百分比（0..=100）。
    pub cleanliness_pct: u8,
    /// 目标洁净度百分比（0..=100）。
    pub target_cleanliness_pct: u8,
    /// 预计洁净度扣减百分比（0..=100）。
    pub projected_penalty_pct: u8,
    /// 漏气/缺口外壳坐标（64 位），严格升序。
    pub leak_coords: Vec<BlockPos>,
    /// 当前开启的门坐标（64 位），严格升序。
    pub open_door_coords: Vec<BlockPos>,
    /// 缺失待补的门坐标（64 位），严格升序。
    pub missing_door_coords: Vec<BlockPos>,
    /// 是否已安装滤网。
    pub filter_present: bool,
    /// 滤网剩余寿命百分比（0..=100）。
    pub filter_life_pct: u8,
    /// 供电是否达标。
    pub power_ok: bool,
    /// 当前可用功率（W）。
    pub power_available_w: u64,
    /// 所需功率（W）。
    pub power_required_w: u64,
    /// 污染源列表，按 `(pos, kind)` 严格升序。
    pub pollution_sources: Vec<DiagPollutionRecord>,
    /// 按优先级排列的修复建议列表。
    pub hints: Vec<DiagHintRecord>,
    /// 可选的失稳倒计时状态快照。
    pub stability: Option<StabilitySnapshot>,
}

impl CleanroomDiagSnapshot {
    /// 从运行时 [`CleanroomReport`] 与可选 [`StabilitySnapshot`] 构造可编码快照。
    pub fn from_report(report: &CleanroomReport, stability: Option<StabilitySnapshot>) -> Self {
        Self {
            status: report.status,
            cleanliness_pct: report.cleanliness_pct,
            target_cleanliness_pct: report.target_cleanliness_pct,
            projected_penalty_pct: report.projected_penalty_pct,
            leak_coords: report.leak_coords.clone(),
            open_door_coords: report.open_door_coords.clone(),
            missing_door_coords: report.missing_door_coords.clone(),
            filter_present: report.filter_present,
            filter_life_pct: report.filter_life_pct,
            power_ok: report.power_ok,
            power_available_w: report.power_available_w,
            power_required_w: report.power_required_w,
            pollution_sources: report
                .pollution_sources
                .iter()
                .map(|src| DiagPollutionRecord {
                    pos: src.pos,
                    kind: src.kind,
                    penalty_pct: src.penalty_pct,
                    note: src.note.to_owned(),
                })
                .collect(),
            hints: report
                .hints
                .iter()
                .map(|hint| DiagHintRecord {
                    action: hint.action,
                    target: hint.target,
                    summary: hint.summary.to_owned(),
                })
                .collect(),
            stability,
        }
    }

    /// 校验全部字段范围、文本长度与有序去重约束。
    pub fn validate(&self) -> Result<(), DiagCodecError> {
        check_pct("cleanliness_pct", self.cleanliness_pct)?;
        check_pct("target_cleanliness_pct", self.target_cleanliness_pct)?;
        check_pct("projected_penalty_pct", self.projected_penalty_pct)?;
        check_pct("filter_life_pct", self.filter_life_pct)?;
        check_sorted_coords("leak_coords", &self.leak_coords)?;
        check_sorted_coords("open_door_coords", &self.open_door_coords)?;
        check_sorted_coords("missing_door_coords", &self.missing_door_coords)?;

        if self.pollution_sources.len() > DIAG_MAX_POLLUTION {
            return Err(DiagCodecError::CountLimitExceeded {
                field: "pollution_sources",
                count: self.pollution_sources.len(),
                max: DIAG_MAX_POLLUTION,
            });
        }
        for pair in self.pollution_sources.windows(2) {
            if (pair[0].pos, pair[0].kind) >= (pair[1].pos, pair[1].kind) {
                return Err(DiagCodecError::UnsortedOrDuplicate("pollution_sources"));
            }
        }
        for src in &self.pollution_sources {
            check_pct("pollution.penalty_pct", src.penalty_pct)?;
            check_text(&src.note)?;
        }

        if self.hints.len() > DIAG_MAX_HINTS {
            return Err(DiagCodecError::CountLimitExceeded {
                field: "hints",
                count: self.hints.len(),
                max: DIAG_MAX_HINTS,
            });
        }
        for hint in &self.hints {
            check_text(&hint.summary)?;
        }

        if let Some(stab) = self.stability {
            check_pct("stability.cleanliness_pct", stab.cleanliness_pct)?;
            if stab.cleanliness_milli > MAX_CLEANLINESS_MILLI {
                return Err(DiagCodecError::ValueOutOfRange {
                    field: "stability.cleanliness_milli",
                    value: u64::from(stab.cleanliness_milli),
                });
            }
        }
        Ok(())
    }
}

fn check_pct(field: &'static str, value: u8) -> Result<(), DiagCodecError> {
    if value > 100 {
        return Err(DiagCodecError::ValueOutOfRange {
            field,
            value: u64::from(value),
        });
    }
    Ok(())
}

fn check_sorted_coords(field: &'static str, coords: &[BlockPos]) -> Result<(), DiagCodecError> {
    if coords.len() > DIAG_MAX_COORDS {
        return Err(DiagCodecError::CountLimitExceeded {
            field,
            count: coords.len(),
            max: DIAG_MAX_COORDS,
        });
    }
    for pair in coords.windows(2) {
        if pair[0] >= pair[1] {
            return Err(DiagCodecError::UnsortedOrDuplicate(field));
        }
    }
    Ok(())
}

fn check_text(text: &str) -> Result<(), DiagCodecError> {
    if text.len() > DIAG_MAX_TEXT_BYTES {
        return Err(DiagCodecError::InvalidText);
    }
    Ok(())
}
