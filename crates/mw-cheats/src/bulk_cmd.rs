//! 批改命令 `/setblock`、`/fill`、`/clone` 的确定性规划器与体积上限保护。
//!
//! 所有世界坐标统一使用 64 位 [`Coord`]；体积以 `i128`/`u128` 运算防溢出。
//! 本模块仅产出确定性执行计划，不依赖世界存储、墙钟或线程。

mod plan;

pub use plan::{
    plan_clone, plan_fill, CloneMode, ClonePlan, CloneStep, FillCellAction, FillCellPlan, FillMode,
    FillPlan,
};

use mw_coord::Coord;
use std::fmt;

/// 单次批改命令默认允许的最大方块数。
pub const DEFAULT_BULK_LIMIT: usize = 32_768;

/// 三维 64 位世界方块坐标 `[x, y, z]`。
pub type BlockPos = [Coord; 3];

/// 批改命令规划错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BulkCmdError {
    /// 包围盒体积超出 128 位整数表示范围。
    VolumeOverflow,
    /// 包围盒体积超出配置上限。
    VolumeExceeded {
        /// 请求的方块总数。
        requested: u128,
        /// 当前允许的上限。
        limit: usize,
    },
    /// `/clone` 源区域与目标区域重叠且未指定 `force`。
    OverlapForbidden,
    /// `/clone` 目标包围盒超出 64 位 [`Coord`] 表示范围。
    DestOutOfBounds,
    /// 不认识的子命令模式词。
    InvalidMode(String),
    /// 目标方块标识为空或仅含空白。
    EmptyBlockId,
}

impl fmt::Display for BulkCmdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::VolumeOverflow => f.write_str("volume overflows 128-bit counter"),
            Self::VolumeExceeded { requested, limit } => {
                write!(f, "too many blocks in area: {requested} > {limit}")
            }
            Self::OverlapForbidden => f.write_str("source and destination overlap without force"),
            Self::DestOutOfBounds => f.write_str("clone destination overflows 64-bit coordinates"),
            Self::InvalidMode(raw) => write!(f, "invalid bulk command mode: {raw}"),
            Self::EmptyBlockId => f.write_str("block id must not be empty"),
        }
    }
}

impl std::error::Error for BulkCmdError {}

/// 规范化后的轴对齐包围盒（保证每轴 `min <= max`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockBox {
    /// 包围盒最小角 `[min_x, min_y, min_z]`。
    pub min: BlockPos,
    /// 包围盒最大角 `[max_x, max_y, max_z]`。
    pub max: BlockPos,
}

impl BlockBox {
    /// 由任意两个对角点规范化构造包围盒。
    #[must_use]
    pub fn from_corners(a: BlockPos, b: BlockPos) -> Self {
        Self {
            min: [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])],
            max: [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])],
        }
    }

    /// 返回三轴边长 `[dx, dy, dz]`（以 `i128` 差值防溢出）。
    #[must_use]
    pub fn size(&self) -> [u128; 3] {
        [
            axis_span(self.min[0], self.max[0]),
            axis_span(self.min[1], self.max[1]),
            axis_span(self.min[2], self.max[2]),
        ]
    }

    /// 计算包围盒包含的方块总数；超出 `u128` 时返回 `None`。
    #[must_use]
    pub fn volume(&self) -> Option<u128> {
        let [dx, dy, dz] = self.size();
        dx.checked_mul(dy)?.checked_mul(dz)
    }

    /// 判断给定坐标是否落在包围盒内（含边界）。
    #[must_use]
    pub fn contains(&self, p: BlockPos) -> bool {
        (0..3).all(|i| p[i] >= self.min[i] && p[i] <= self.max[i])
    }

    /// 判断两个包围盒是否存在交集（含面/边/角接触）。
    #[must_use]
    pub fn overlaps(&self, other: &Self) -> bool {
        (0..3).all(|i| self.min[i] <= other.max[i] && self.max[i] >= other.min[i])
    }

    /// 判断坐标是否位于包围盒任意外表面上。
    #[must_use]
    pub fn is_on_boundary(&self, p: BlockPos) -> bool {
        self.contains(p) && (0..3).any(|i| p[i] == self.min[i] || p[i] == self.max[i])
    }
}

fn axis_span(min: Coord, max: Coord) -> u128 {
    (i128::from(max) - i128::from(min) + 1) as u128
}

/// 校验包围盒体积不超过 `limit`，并在安全范围内返回方块总数。
pub fn check_volume(area: &BlockBox, limit: usize) -> Result<usize, BulkCmdError> {
    let requested = area.volume().ok_or(BulkCmdError::VolumeOverflow)?;
    if requested > limit as u128 {
        return Err(BulkCmdError::VolumeExceeded { requested, limit });
    }
    usize::try_from(requested).map_err(|_| BulkCmdError::VolumeExceeded { requested, limit })
}

pub(crate) fn require_block_id(raw: &str) -> Result<String, BulkCmdError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(BulkCmdError::EmptyBlockId);
    }
    Ok(trimmed.to_owned())
}

/// `/setblock` 替换策略。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SetblockMode {
    /// 直接替换目标格。
    #[default]
    Replace,
    /// 仅当目标格为空气时放置。
    Keep,
    /// 破坏原方块后再放置。
    Destroy,
}

impl SetblockMode {
    /// 从命令词解析（大小写不敏感）。
    pub fn parse_word(word: &str) -> Result<Self, BulkCmdError> {
        match word.to_ascii_lowercase().as_str() {
            "replace" => Ok(Self::Replace),
            "keep" => Ok(Self::Keep),
            "destroy" => Ok(Self::Destroy),
            _ => Err(BulkCmdError::InvalidMode(word.to_owned())),
        }
    }

    /// 返回规范命令词。
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Replace => "replace",
            Self::Keep => "keep",
            Self::Destroy => "destroy",
        }
    }
}

/// `/setblock` 规划后的单格动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetblockAction {
    /// 直接写入。
    Place,
    /// 仅空气格写入。
    PlaceIfAir,
    /// 破坏后写入。
    BreakAndPlace,
}

/// `/setblock` 执行计划。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetblockPlan {
    /// 目标世界方块坐标。
    pub pos: BlockPos,
    /// 目标方块标识（已去首尾空白）。
    pub block: String,
    /// 替换策略。
    pub mode: SetblockMode,
    /// 单格动作。
    pub action: SetblockAction,
}

/// 规划单格 `/setblock` 命令。
pub fn plan_setblock(
    pos: BlockPos,
    block: &str,
    mode: SetblockMode,
) -> Result<SetblockPlan, BulkCmdError> {
    let block = require_block_id(block)?;
    let action = match mode {
        SetblockMode::Replace => SetblockAction::Place,
        SetblockMode::Keep => SetblockAction::PlaceIfAir,
        SetblockMode::Destroy => SetblockAction::BreakAndPlace,
    };
    Ok(SetblockPlan {
        pos,
        block,
        mode,
        action,
    })
}
