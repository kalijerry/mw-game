//! 6 群系村庄确定性建筑排布模板。
//! 以 64 位 [`Coord`] 铜钟广场为中心生成地块、主干道路、朝向与床位/工位配额，
//! 并使用 `i128` 精确包围盒执行防重叠与最小间隔校验。

mod geom;
mod templates;

pub use geom::{Facing, PlotBounds};
pub use templates::{style_templates, PlotTemplate};

use crate::village_styles::{BuildingKind, VillageStyle, WorkstationKind};
use geom::{entrance_for, rotate_rect};
use mw_coord::Coord;
use serde::{Deserialize, Serialize};

/// 建筑地块之间的默认最小净间隔（格子数）。
pub const DEFAULT_MIN_GAP: Coord = 2;
/// 中心主干道路默认宽度（格子数，奇数以便与广场中心对齐）。
pub const DEFAULT_ROAD_WIDTH: Coord = 3;
/// 中心铜钟广场边长（格子数）。
pub const PLAZA_SIZE: Coord = 7;

/// 村庄主干道路轴线片段。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoadAxis {
    /// 道路从广场向外延伸的方向。
    pub facing: Facing,
    /// 道路覆盖的 XZ 包围盒。
    pub bounds: PlotBounds,
    /// 道路宽度（格子数）。
    pub width: Coord,
}

/// 已定位到世界坐标的单个建筑地块。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildingPlot {
    /// 地块序号（0 起递增）。
    pub index: u8,
    /// 建筑类别。
    pub kind: BuildingKind,
    /// 世界 XZ 包围盒。
    pub bounds: PlotBounds,
    /// 门面朝向。
    pub facing: Facing,
    /// 入口锚点 XZ 坐标。
    pub entrance: [Coord; 2],
    /// 地块所在基准 Y 高度。
    pub floor_y: Coord,
    /// 床位配额。
    pub beds: u16,
    /// 关联工位方块。
    pub workstation: Option<WorkstationKind>,
}

/// 村庄布局生成或校验错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutError {
    /// 世界坐标超出 64 位 [`Coord`] 安全范围。
    CoordinateOverflow,
    /// 布局没有任何地块。
    EmptyLayout,
    /// 缺少中心铜钟广场。
    MissingPlaza,
    /// 某地块尺寸非法。
    InvalidPlotSize {
        /// 出错地块序号。
        index: u8,
    },
    /// 两个地块重叠。
    PlotOverlap {
        /// 第一个地块序号。
        first: u8,
        /// 第二个地块序号。
        second: u8,
    },
    /// 两个地块净间隔不足。
    GapTooSmall {
        /// 第一个地块序号。
        first: u8,
        /// 第二个地块序号。
        second: u8,
        /// 要求的最小净间隔。
        required: Coord,
    },
    /// 建筑地块侵入主干道路。
    RoadOverlap {
        /// 出错地块序号。
        index: u8,
        /// 冲突道路方向。
        facing: Facing,
    },
}

/// 完整的确定性村庄布局。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VillageLayout {
    /// 建筑风格。
    pub style: VillageStyle,
    /// 确定性种子。
    pub seed: u64,
    /// 铜钟广场中心世界坐标 `[x, y, z]`。
    pub center: [Coord; 3],
    /// 整体旋转朝向。
    pub rotation: Facing,
    /// 地块间最小净间隔。
    pub min_gap: Coord,
    /// 主干道路宽度。
    pub road_width: Coord,
    /// 主干道路片段列表。
    pub roads: Vec<RoadAxis>,
    /// 全部建筑地块。
    pub plots: Vec<BuildingPlot>,
    /// 总床位配额。
    pub total_beds: u32,
    /// 外接总包围盒。
    pub bounds: PlotBounds,
}

impl VillageLayout {
    /// 统计某种工位方块的总配额。
    pub fn workstation_count(&self, kind: WorkstationKind) -> u16 {
        self.plots
            .iter()
            .filter(|p| p.workstation == Some(kind))
            .count() as u16
    }

    /// 统计全部工位总数。
    pub fn total_workstations(&self) -> u32 {
        self.plots
            .iter()
            .filter(|p| p.workstation.is_some())
            .count() as u32
    }

    /// 返回中心铜钟广场地块。
    pub fn plaza(&self) -> Option<&BuildingPlot> {
        self.plots
            .iter()
            .find(|p| p.kind == BuildingKind::BellPlaza)
    }
}

fn build_road(c: [Coord; 3], facing: Facing, arm: Coord) -> Result<RoadAxis, LayoutError> {
    let (hp, hr, len) = (PLAZA_SIZE / 2, DEFAULT_ROAD_WIDTH / 2, arm - PLAZA_SIZE / 2);
    let err = LayoutError::CoordinateOverflow;
    let b = match facing {
        Facing::North => PlotBounds::from_origin_size(
            c[0] - hr,
            c[2].checked_sub(arm).ok_or(err)?,
            DEFAULT_ROAD_WIDTH,
            len,
        ),
        Facing::South => PlotBounds::from_origin_size(
            c[0] - hr,
            c[2].checked_add(hp + 1).ok_or(err)?,
            DEFAULT_ROAD_WIDTH,
            len,
        ),
        Facing::West => PlotBounds::from_origin_size(
            c[0].checked_sub(arm).ok_or(err)?,
            c[2] - hr,
            len,
            DEFAULT_ROAD_WIDTH,
        ),
        Facing::East => PlotBounds::from_origin_size(
            c[0].checked_add(hp + 1).ok_or(err)?,
            c[2] - hr,
            len,
            DEFAULT_ROAD_WIDTH,
        ),
    };
    Ok(RoadAxis {
        facing,
        bounds: b.ok_or(err)?,
        width: DEFAULT_ROAD_WIDTH,
    })
}

/// 根据群系风格、铜钟广场中心坐标与确定性种子生成村庄布局。
pub fn generate_layout(
    style: VillageStyle,
    center: [Coord; 3],
    seed: u64,
) -> Result<VillageLayout, LayoutError> {
    let rot_steps = (seed % 4) as u8;
    let rotation = Facing::ALL[rot_steps as usize];
    let templates = style_templates(style);
    let mut plots = Vec::with_capacity(templates.len());
    let mut total_beds = 0u32;
    let mut max_arm = PLAZA_SIZE / 2;
    let mut overall: Option<PlotBounds> = None;

    for (i, t) in templates.iter().enumerate() {
        let (rx, rz, rw, rd) = rotate_rect(t.x, t.z, t.width, t.depth, rotation);
        let min_x = center[0]
            .checked_add(rx)
            .ok_or(LayoutError::CoordinateOverflow)?;
        let min_z = center[2]
            .checked_add(rz)
            .ok_or(LayoutError::CoordinateOverflow)?;
        let bounds = PlotBounds::from_origin_size(min_x, min_z, rw, rd)
            .ok_or(LayoutError::CoordinateOverflow)?;
        let facing = t.facing.rotate_steps(rot_steps);
        let reach = rx
            .abs()
            .max((rx + rw - 1).abs())
            .max(rz.abs().max((rz + rd - 1).abs()));
        max_arm = max_arm.max(reach);
        total_beds += u32::from(t.beds);
        overall = Some(overall.map_or(bounds, |acc| acc.union(&bounds)));
        plots.push(BuildingPlot {
            index: i as u8,
            kind: t.kind,
            bounds,
            facing,
            entrance: entrance_for(bounds, facing),
            floor_y: center[1],
            beds: t.beds,
            workstation: t.workstation,
        });
    }

    let mut roads = Vec::with_capacity(4);
    for facing in Facing::ALL {
        let road = build_road(center, facing, max_arm)?;
        overall = Some(overall.map_or(road.bounds, |acc| acc.union(&road.bounds)));
        roads.push(road);
    }

    let layout = VillageLayout {
        style,
        seed,
        center,
        rotation,
        min_gap: DEFAULT_MIN_GAP,
        road_width: DEFAULT_ROAD_WIDTH,
        roads,
        plots,
        total_beds,
        bounds: overall.ok_or(LayoutError::EmptyLayout)?,
    };
    validate_layout(&layout)?;
    Ok(layout)
}

/// 校验村庄布局的广场存在性、尺寸合法性、防重叠与最小净间隔。
pub fn validate_layout(layout: &VillageLayout) -> Result<(), LayoutError> {
    if layout.plots.is_empty() {
        return Err(LayoutError::EmptyLayout);
    }
    if !layout
        .plots
        .iter()
        .any(|p| p.kind == BuildingKind::BellPlaza)
    {
        return Err(LayoutError::MissingPlaza);
    }
    for a in &layout.plots {
        if !a.bounds.is_valid() {
            return Err(LayoutError::InvalidPlotSize { index: a.index });
        }
        if a.kind != BuildingKind::BellPlaza {
            if let Some(r) = layout.roads.iter().find(|r| a.bounds.intersects(&r.bounds)) {
                return Err(LayoutError::RoadOverlap {
                    index: a.index,
                    facing: r.facing,
                });
            }
        }
    }
    for (i, a) in layout.plots.iter().enumerate() {
        for b in layout.plots.iter().skip(i + 1) {
            if a.bounds.intersects(&b.bounds) {
                return Err(LayoutError::PlotOverlap {
                    first: a.index,
                    second: b.index,
                });
            }
            if a.bounds.intersects_with_gap(&b.bounds, layout.min_gap) {
                return Err(LayoutError::GapTooSmall {
                    first: a.index,
                    second: b.index,
                    required: layout.min_gap,
                });
            }
        }
    }
    Ok(())
}
