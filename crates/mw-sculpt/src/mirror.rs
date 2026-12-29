//! 水平镜像对称轴与镜像批量填充/替换规则（无头确定性逻辑）。
//!
//! 客户端预览与权威服务端共用本模块的坐标映射与编辑规划，确保零偏差并支持单步撤销。

use mw_world::{BlockPos, Coord};

use crate::ops;
use crate::pattern::{Mask, Pattern};
use crate::region::Region;
use crate::session::SculptSession;
use crate::world_ops::{
    check_bounds, check_region_size, commit_edits, EditSummary, SculptError, SculptWorld,
};

/// 水平镜像对称平面：`x = axis` 或 `z = axis`（按格坐标整格镜像）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MirrorAxis {
    /// 沿东西方向翻转（固定 `x = coord` 平面）。
    X(Coord),
    /// 沿南北方向翻转（固定 `z = coord` 平面）。
    Z(Coord),
}

impl MirrorAxis {
    /// 解析轴名与整数格坐标（接受 `x`/`z` 大小写不敏感）。
    pub fn parse(axis: &str, coord_str: &str) -> Result<Self, SculptError> {
        let value: Coord = coord_str.trim().parse().map_err(|_| {
            SculptError::InvalidParam(format!("invalid mirror coord '{coord_str}'"))
        })?;
        match axis.trim().to_ascii_lowercase().as_str() {
            "x" => Ok(Self::X(value)),
            "z" => Ok(Self::Z(value)),
            other => Err(SculptError::InvalidParam(format!(
                "invalid mirror axis '{other}', expected x or z"
            ))),
        }
    }

    /// 轴标识字符串（`"x"` 或 `"z"`）。
    pub const fn label(self) -> &'static str {
        match self {
            Self::X(_) => "x",
            Self::Z(_) => "z",
        }
    }

    /// 对称平面所在的格坐标。
    pub const fn coord(self) -> Coord {
        match self {
            Self::X(v) | Self::Z(v) => v,
        }
    }
}

/// 将单格坐标沿 `axis` 整格反射，使用 checked 64 位算术防止极端坐标溢出。
pub fn mirror_pos(pos: BlockPos, axis: MirrorAxis) -> Result<BlockPos, SculptError> {
    let reflect = |v: Coord, plane: Coord| -> Result<Coord, SculptError> {
        plane
            .checked_mul(2)
            .and_then(|two| two.checked_sub(v))
            .ok_or(SculptError::OutOfBounds)
    };
    let out = match axis {
        MirrorAxis::X(x) => BlockPos::new(reflect(pos.x, x)?, pos.y, pos.z),
        MirrorAxis::Z(z) => BlockPos::new(pos.x, pos.y, reflect(pos.z, z)?),
    };
    check_bounds(out)?;
    Ok(out)
}

/// 返回选区 `region` 沿 `axis` 镜像后的规范化选区，同时校验世界边界。
pub fn mirror_region(region: Region, axis: MirrorAxis) -> Result<Region, SculptError> {
    let a = mirror_pos(region.min, axis)?;
    let b = mirror_pos(region.max, axis)?;
    Ok(Region::from_corners(a, b))
}

/// 规划源选区及其镜像选区的联合填充编辑（单次提交去重，自动支持单步撤销）。
pub fn plan_set_mirrored(
    region: Region,
    axis: MirrorAxis,
    pattern: &Pattern,
    max_cells: usize,
) -> Result<Vec<(BlockPos, mw_world::BlockId)>, SculptError> {
    check_region_size(region, max_cells)?;
    let mirrored = mirror_region(region, axis)?;
    check_region_size(mirrored, max_cells)?;
    let combined = region.volume().saturating_add(mirrored.volume());
    if combined > max_cells as u64 {
        return Err(SculptError::TooLarge {
            cells: combined,
            max: max_cells,
        });
    }
    let mut edits = ops::plan_set(region, pattern);
    edits.extend(ops::plan_set(mirrored, pattern));
    Ok(edits)
}

/// 规划源选区及其镜像选区的联合替换编辑（单次提交去重，自动支持单步撤销）。
pub fn plan_replace_mirrored<W: SculptWorld + ?Sized>(
    world: &W,
    region: Region,
    axis: MirrorAxis,
    from: &Mask,
    to: &Pattern,
    max_cells: usize,
) -> Result<Vec<(BlockPos, mw_world::BlockId)>, SculptError> {
    check_region_size(region, max_cells)?;
    let mirrored = mirror_region(region, axis)?;
    check_region_size(mirrored, max_cells)?;
    let combined = region.volume().saturating_add(mirrored.volume());
    if combined > max_cells as u64 {
        return Err(SculptError::TooLarge {
            cells: combined,
            max: max_cells,
        });
    }
    let mut edits = ops::plan_replace(world, region, from, to)?;
    edits.extend(ops::plan_replace(world, mirrored, from, to)?);
    Ok(edits)
}

impl SculptSession {
    /// 沿水平镜像轴联合填充选区及其对称区域，记为单步撤销记录。
    pub fn exec_set_mirrored<W: SculptWorld + ?Sized>(
        &mut self,
        world: &mut W,
        axis: MirrorAxis,
        pattern: &Pattern,
    ) -> Result<EditSummary, SculptError> {
        let r = self.require_region()?;
        let edits = plan_set_mirrored(r, axis, pattern, self.max_cells)?;
        commit_edits(world, &edits, "mset", &mut self.history, self.max_cells)
    }

    /// 沿水平镜像轴联合替换选区及其对称区域，记为单步撤销记录。
    pub fn exec_replace_mirrored<W: SculptWorld + ?Sized>(
        &mut self,
        world: &mut W,
        axis: MirrorAxis,
        from: &Mask,
        to: &Pattern,
    ) -> Result<EditSummary, SculptError> {
        let r = self.require_region()?;
        let edits = plan_replace_mirrored(world, r, axis, from, to, self.max_cells)?;
        commit_edits(world, &edits, "mreplace", &mut self.history, self.max_cells)
    }
}
