//! 4×5 竖直裂隙门几何校验：支持沿 X-Y 或 Z-Y 平面、四角可选及 64 位正负世界坐标。

use crate::ids::{
    PORTAL_HEIGHT, PORTAL_INTERIOR_HEIGHT, PORTAL_INTERIOR_WIDTH, PORTAL_MIN_FRAME_BLOCKS,
    PORTAL_WIDTH,
};
use mw_coord::{coord, Coord};
use serde::{Deserialize, Serialize};

/// 裂隙门所在的竖直平面朝向。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PortalAxis {
    /// 门宽沿 X 轴展开（位于 X-Y 平面）。
    X,
    /// 门宽沿 Z 轴展开（位于 Z-Y 平面）。
    Z,
}

/// 门框校验所需的最小方块分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PortalCell {
    /// 空气，可用于未激活门内开口。
    Air,
    /// `base:rift_stone` 门框岩块。
    RiftStone,
    /// `base:cinder_portal` 已激活门面。
    PortalFace,
    /// 其余任意方块（阻挡开口或不能充当门框）。
    Other,
}

/// 一个候选 4×5 裂隙门框。`origin` 为最小角点（宽 `0..4`、高 `0..5`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortalFrame {
    /// 门框最小角点世界坐标。
    pub origin: [Coord; 3],
    /// 门框水平展开轴向。
    pub axis: PortalAxis,
}

/// 裂隙门校验成功后的摘要。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortalValidation {
    /// 通过校验的门框定位。
    pub frame: PortalFrame,
    /// 外框实际存在的裂隙岩总块数（`10..=14`）。
    pub frame_blocks: usize,
    /// 四个可选角点中已放置裂隙岩的数量（`0..=4`）。
    pub corners_filled: usize,
    /// 内部 `2×3` 开口是否已经全部为激活门面。
    pub already_lit: bool,
}

/// 裂隙门校验失败原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PortalError {
    /// 坐标加偏移时发生 64 位溢出。
    CoordinateOverflow,
    /// 必填外框位置缺少 `base:rift_stone`。
    MissingFrameBlock([Coord; 3]),
    /// 内部 `2×3` 开口被非空气、非门面方块阻挡。
    BlockedInterior([Coord; 3]),
    /// 外框裂隙岩总数少于 [`PORTAL_MIN_FRAME_BLOCKS`]。
    InsufficientFrameBlocks(usize),
}

impl std::fmt::Display for PortalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CoordinateOverflow => f.write_str("裂隙门坐标发生 64 位溢出"),
            Self::MissingFrameBlock(pos) => write!(f, "裂隙门必填边框缺失：{pos:?}"),
            Self::BlockedInterior(pos) => write!(f, "裂隙门内部开口被阻挡：{pos:?}"),
            Self::InsufficientFrameBlocks(n) => {
                write!(
                    f,
                    "裂隙门岩块不足：需要至少 {PORTAL_MIN_FRAME_BLOCKS} 块，当前 {n} 块"
                )
            }
        }
    }
}

impl std::error::Error for PortalError {}

impl PortalFrame {
    /// 计算局部偏移 `(u, v)` 对应的世界坐标；溢出时返回 `None`。
    pub fn cell_at(&self, u: i32, v: i32) -> Option<[Coord; 3]> {
        let y = self.origin[1].checked_add(coord(v))?;
        match self.axis {
            PortalAxis::X => Some([self.origin[0].checked_add(coord(u))?, y, self.origin[2]]),
            PortalAxis::Z => Some([self.origin[0], y, self.origin[2].checked_add(coord(u))?]),
        }
    }

    /// 返回 10 个必填边框坐标（底 2、顶 2、左 3、右 3，不含四角）。
    pub fn required_edge_cells(&self) -> Option<[[Coord; 3]; 10]> {
        const EDGES: [(i32, i32); 10] = [
            (1, 0),
            (2, 0),
            (1, 4),
            (2, 4),
            (0, 1),
            (0, 2),
            (0, 3),
            (3, 1),
            (3, 2),
            (3, 3),
        ];
        let mut out = [[0; 3]; 10];
        for (slot, &(u, v)) in out.iter_mut().zip(EDGES.iter()) {
            *slot = self.cell_at(u, v)?;
        }
        Some(out)
    }

    /// 返回 4 个可选角点坐标。
    pub fn corner_cells(&self) -> Option<[[Coord; 3]; 4]> {
        const CORNERS: [(i32, i32); 4] = [(0, 0), (3, 0), (0, 4), (3, 4)];
        let mut out = [[0; 3]; 4];
        for (slot, &(u, v)) in out.iter_mut().zip(CORNERS.iter()) {
            *slot = self.cell_at(u, v)?;
        }
        Some(out)
    }

    /// 返回内部 `2×3` 门面开口坐标（`u` 在 `1..=2`，`v` 在 `1..=3`）。
    pub fn interior_cells(&self) -> Option<[[Coord; 3]; 6]> {
        let mut out = [[0; 3]; 6];
        let mut idx = 0;
        for v in 1..=PORTAL_INTERIOR_HEIGHT {
            for u in 1..=PORTAL_INTERIOR_WIDTH {
                out[idx] = self.cell_at(u, v)?;
                idx += 1;
            }
        }
        Some(out)
    }

    /// 校验当前门框是否满足 4×5 裂隙门几何条件（四角可选、内 `2×3` 为空气或门面）。
    pub fn validate(
        &self,
        mut read: impl FnMut([Coord; 3]) -> PortalCell,
    ) -> Result<PortalValidation, PortalError> {
        let _ = self
            .cell_at(PORTAL_WIDTH - 1, PORTAL_HEIGHT - 1)
            .ok_or(PortalError::CoordinateOverflow)?;
        let edges = self
            .required_edge_cells()
            .ok_or(PortalError::CoordinateOverflow)?;
        let corners = self.corner_cells().ok_or(PortalError::CoordinateOverflow)?;
        let interior = self
            .interior_cells()
            .ok_or(PortalError::CoordinateOverflow)?;

        for pos in edges {
            if read(pos) != PortalCell::RiftStone {
                return Err(PortalError::MissingFrameBlock(pos));
            }
        }
        let mut corners_filled = 0;
        for pos in corners {
            if read(pos) == PortalCell::RiftStone {
                corners_filled += 1;
            }
        }
        let frame_blocks = edges.len() + corners_filled;
        if frame_blocks < PORTAL_MIN_FRAME_BLOCKS {
            return Err(PortalError::InsufficientFrameBlocks(frame_blocks));
        }

        let mut lit_count = 0;
        for pos in interior {
            match read(pos) {
                PortalCell::Air => {}
                PortalCell::PortalFace => lit_count += 1,
                PortalCell::RiftStone | PortalCell::Other => {
                    return Err(PortalError::BlockedInterior(pos));
                }
            }
        }
        Ok(PortalValidation {
            frame: *self,
            frame_blocks,
            corners_filled,
            already_lit: lit_count == interior.len(),
        })
    }
}

/// 围绕目标内部格 `target` 搜索首个合法的 4×5 裂隙门（先沿 X 轴再沿 Z 轴）。
pub fn find_portal_around(
    target: [Coord; 3],
    mut read: impl FnMut([Coord; 3]) -> PortalCell,
) -> Option<PortalValidation> {
    for axis in [PortalAxis::X, PortalAxis::Z] {
        for v in 1..=PORTAL_INTERIOR_HEIGHT {
            for u in 1..=PORTAL_INTERIOR_WIDTH {
                let Some(origin) = origin_for_cell(target, axis, u, v) else {
                    continue;
                };
                let frame = PortalFrame { origin, axis };
                if let Ok(valid) = frame.validate(&mut read) {
                    return Some(valid);
                }
            }
        }
    }
    None
}

fn origin_for_cell(target: [Coord; 3], axis: PortalAxis, u: i32, v: i32) -> Option<[Coord; 3]> {
    let y = target[1].checked_sub(coord(v))?;
    match axis {
        PortalAxis::X => Some([target[0].checked_sub(coord(u))?, y, target[2]]),
        PortalAxis::Z => Some([target[0], y, target[2].checked_sub(coord(u))?]),
    }
}
