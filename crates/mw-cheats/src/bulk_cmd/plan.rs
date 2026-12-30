//! `/fill` 与 `/clone` 确定性坐标规划实现。

use super::{check_volume, require_block_id, BlockBox, BlockPos, BulkCmdError};
use mw_coord::Coord;

/// `/fill` 填充模式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FillMode {
    /// 替换区域内全部方块。
    #[default]
    Replace,
    /// 仅填充空气格。
    Keep,
    /// 外壳放置新方块，内部清空为空气。
    Hollow,
    /// 仅在外壳放置新方块，内部保持不变。
    Outline,
    /// 破坏原方块后再放置。
    Destroy,
}

impl FillMode {
    /// 从命令词解析（大小写不敏感）。
    pub fn parse_word(word: &str) -> Result<Self, BulkCmdError> {
        match word.to_ascii_lowercase().as_str() {
            "replace" => Ok(Self::Replace),
            "keep" => Ok(Self::Keep),
            "hollow" => Ok(Self::Hollow),
            "outline" => Ok(Self::Outline),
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
            Self::Hollow => "hollow",
            Self::Outline => "outline",
            Self::Destroy => "destroy",
        }
    }
}

/// `/fill` 单格动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillCellAction {
    /// 直接放置。
    Place,
    /// 仅空气格放置。
    PlaceIfAir,
    /// 破坏后放置。
    BreakAndPlace,
    /// 清空内部格（`hollow`）。
    ClearInterior,
}

/// `/fill` 单格执行项。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FillCellPlan {
    /// 目标世界方块坐标。
    pub pos: BlockPos,
    /// 单格动作。
    pub action: FillCellAction,
}

/// `/fill` 执行计划（按 `y -> z -> x` 升序）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FillPlan {
    /// 规范化包围盒。
    pub area: BlockBox,
    /// 目标方块标识。
    pub block: String,
    /// 填充模式。
    pub mode: FillMode,
    /// 包围盒总体积。
    pub volume: usize,
    /// 格子动作列表（`outline` 跳过内部格）。
    pub cells: Vec<FillCellPlan>,
}

/// 规划 `/fill` 命令并在分配前校验体积上限。
pub fn plan_fill(
    a: BlockPos,
    b: BlockPos,
    block: &str,
    mode: FillMode,
    limit: usize,
) -> Result<FillPlan, BulkCmdError> {
    let block = require_block_id(block)?;
    let area = BlockBox::from_corners(a, b);
    let volume = check_volume(&area, limit)?;
    let mut cells = Vec::with_capacity(volume);
    for y in area.min[1]..=area.max[1] {
        for z in area.min[2]..=area.max[2] {
            for x in area.min[0]..=area.max[0] {
                let pos = [x, y, z];
                let action = match mode {
                    FillMode::Replace => Some(FillCellAction::Place),
                    FillMode::Keep => Some(FillCellAction::PlaceIfAir),
                    FillMode::Destroy => Some(FillCellAction::BreakAndPlace),
                    FillMode::Hollow if area.is_on_boundary(pos) => Some(FillCellAction::Place),
                    FillMode::Hollow => Some(FillCellAction::ClearInterior),
                    FillMode::Outline => area.is_on_boundary(pos).then_some(FillCellAction::Place),
                };
                if let Some(action) = action {
                    cells.push(FillCellPlan { pos, action });
                }
            }
        }
    }
    Ok(FillPlan {
        area,
        block,
        mode,
        volume,
        cells,
    })
}

/// `/clone` 拷贝模式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CloneMode {
    /// 拷贝全部方块（含空气），禁止重叠。
    #[default]
    Replace,
    /// 跳过空气方块，禁止重叠。
    Masked,
    /// 允许重叠，按轴反向遍历防自覆盖。
    Force,
}

impl CloneMode {
    /// 从命令词解析（大小写不敏感）。
    pub fn parse_word(word: &str) -> Result<Self, BulkCmdError> {
        match word.to_ascii_lowercase().as_str() {
            "replace" => Ok(Self::Replace),
            "masked" => Ok(Self::Masked),
            "force" => Ok(Self::Force),
            _ => Err(BulkCmdError::InvalidMode(word.to_owned())),
        }
    }

    /// 返回规范命令词。
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Replace => "replace",
            Self::Masked => "masked",
            Self::Force => "force",
        }
    }
}

/// `/clone` 单步拷贝项。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloneStep {
    /// 源坐标。
    pub src: BlockPos,
    /// 目标坐标。
    pub dst: BlockPos,
    /// 是否跳过空气源格。
    pub skip_air: bool,
}

/// `/clone` 执行计划。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClonePlan {
    /// 源包围盒。
    pub src_box: BlockBox,
    /// 目标包围盒。
    pub dst_box: BlockBox,
    /// 拷贝模式。
    pub mode: CloneMode,
    /// 是否重叠。
    pub overlapped: bool,
    /// 各轴是否反向遍历。
    pub reverse_axes: [bool; 3],
    /// 按安全顺序排列的拷贝步骤。
    pub steps: Vec<CloneStep>,
}

/// 规划 `/clone`；重叠且为 `Force` 时按轴自动反向拷贝防自覆盖。
pub fn plan_clone(
    src_a: BlockPos,
    src_b: BlockPos,
    dst_min: BlockPos,
    mode: CloneMode,
    limit: usize,
) -> Result<ClonePlan, BulkCmdError> {
    let src_box = BlockBox::from_corners(src_a, src_b);
    let volume = check_volume(&src_box, limit)?;
    let dst_max = [
        checked_dst_max(src_box.min[0], src_box.max[0], dst_min[0])?,
        checked_dst_max(src_box.min[1], src_box.max[1], dst_min[1])?,
        checked_dst_max(src_box.min[2], src_box.max[2], dst_min[2])?,
    ];
    let dst_box = BlockBox {
        min: dst_min,
        max: dst_max,
    };
    let overlapped = src_box.overlaps(&dst_box);
    if overlapped && mode != CloneMode::Force {
        return Err(BulkCmdError::OverlapForbidden);
    }
    let reverse_axes = [
        dst_box.min[0] > src_box.min[0],
        dst_box.min[1] > src_box.min[1],
        dst_box.min[2] > src_box.min[2],
    ];
    let skip_air = mode == CloneMode::Masked;
    let [nx, ny, nz] = src_box.size();
    let mut steps = Vec::with_capacity(volume);
    for iy in 0..ny as usize {
        let oy = axis_offset(iy, ny as usize, reverse_axes[1]) as Coord;
        for iz in 0..nz as usize {
            let oz = axis_offset(iz, nz as usize, reverse_axes[2]) as Coord;
            for ix in 0..nx as usize {
                let ox = axis_offset(ix, nx as usize, reverse_axes[0]) as Coord;
                steps.push(CloneStep {
                    src: [
                        src_box.min[0] + ox,
                        src_box.min[1] + oy,
                        src_box.min[2] + oz,
                    ],
                    dst: [
                        dst_box.min[0] + ox,
                        dst_box.min[1] + oy,
                        dst_box.min[2] + oz,
                    ],
                    skip_air,
                });
            }
        }
    }
    Ok(ClonePlan {
        src_box,
        dst_box,
        mode,
        overlapped,
        reverse_axes,
        steps,
    })
}

fn checked_dst_max(src_min: Coord, src_max: Coord, dst_min: Coord) -> Result<Coord, BulkCmdError> {
    let span = i128::from(src_max) - i128::from(src_min);
    Coord::try_from(i128::from(dst_min) + span).map_err(|_| BulkCmdError::DestOutOfBounds)
}

fn axis_offset(idx: usize, len: usize, reverse: bool) -> usize {
    if reverse {
        len - 1 - idx
    } else {
        idx
    }
}
