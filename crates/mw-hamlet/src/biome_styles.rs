//! 多群系村庄风格映射与确定性功能槽位规划（独立于既有 `layout`/`stage`）。
//! 全部世界坐标使用 64 位 [`Coord`]，包围盒防重叠与最小净间隔采用 `i128` 精确运算。

mod catalog;
mod planner;

pub use planner::{plan_at_site, plan_hamlet, validate_plan};

/// 世界格子坐标（固定 64 位，与 `mw-coord` 约定一致）。
pub type Coord = i64;

/// 槽位之间的最小净间隔（空格数）。
pub const MIN_SLOT_GAP: Coord = 2;

/// 六套群系特色村庄建筑风格。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BiomeStyle {
    /// 草原。
    Grassland,
    /// 沙漠。
    Desert,
    /// 稀树草原。
    Savanna,
    /// 针叶林。
    Taiga,
    /// 雪原。
    Snowfield,
    /// 斑叶秋林。
    AutumnGrove,
}

/// 一套群系风格的建筑材质方块键表。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaterialTable {
    /// 墙体。
    pub wall: &'static str,
    /// 屋顶。
    pub roof: &'static str,
    /// 地板。
    pub floor: &'static str,
    /// 道路。
    pub path: &'static str,
    /// 围栏或矮墙。
    pub fence: &'static str,
    /// 角落立柱。
    pub pillar: &'static str,
    /// 照明。
    pub light: &'static str,
    /// 特色农作物。
    pub crop: &'static str,
    /// 中心聚会铜钟。
    pub bell: &'static str,
    /// 井沿或广场边石。
    pub well_rim: &'static str,
}

/// 村庄功能建筑槽位类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PlotKind {
    /// 民居。
    Dwelling,
    /// 农田。
    Farmland,
    /// 铁匠铺。
    Smithy,
    /// 图书馆。
    Library,
    /// 牲畜栏。
    LivestockPen,
    /// 中心铜钟广场。
    BellPlaza,
}

impl PlotKind {
    /// 全部六类功能槽位。
    pub const ALL: [Self; 6] = [
        Self::Dwelling,
        Self::Farmland,
        Self::Smithy,
        Self::Library,
        Self::LivestockPen,
        Self::BellPlaza,
    ];
}

/// XZ 平面闭区间包围盒（64 位 [`Coord`]，内部使用 `i128` 防溢出）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    /// 最小 X。
    pub min_x: Coord,
    /// 最大 X（含）。
    pub max_x: Coord,
    /// 最小 Z。
    pub min_z: Coord,
    /// 最大 Z（含）。
    pub max_z: Coord,
}

impl Rect {
    pub(crate) const fn new(min_x: Coord, max_x: Coord, min_z: Coord, max_z: Coord) -> Self {
        Self {
            min_x,
            max_x,
            min_z,
            max_z,
        }
    }

    /// 包围盒是否合法（`min <= max`）。
    pub const fn is_valid(self) -> bool {
        self.min_x <= self.max_x && self.min_z <= self.max_z
    }

    /// 检查世界 XZ 坐标是否落在包围盒内。
    pub const fn contains(self, x: Coord, z: Coord) -> bool {
        x >= self.min_x && x <= self.max_x && z >= self.min_z && z <= self.max_z
    }

    /// 精确 `i128` 重叠检测。
    pub fn overlaps(self, other: Self) -> bool {
        i128::from(self.min_x) <= i128::from(other.max_x)
            && i128::from(other.min_x) <= i128::from(self.max_x)
            && i128::from(self.min_z) <= i128::from(other.max_z)
            && i128::from(other.min_z) <= i128::from(self.max_z)
    }

    /// 两个包围盒在 XZ 平面上的切比雪夫净间隔（严格相隔的空格数；重叠时为负）。
    pub fn chebyshev_gap(self, other: Self) -> i128 {
        let gx = planner::axis_gap(self.min_x, self.max_x, other.min_x, other.max_x);
        let gz = planner::axis_gap(self.min_z, self.max_z, other.min_z, other.max_z);
        gx.max(gz)
    }

    pub(crate) fn union(self, other: Self) -> Self {
        Self::new(
            self.min_x.min(other.min_x),
            self.max_x.max(other.max_x),
            self.min_z.min(other.min_z),
            self.max_z.max(other.max_z),
        )
    }
}

/// 定位到世界坐标的单个功能槽位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlotSlot {
    /// 槽位序号。
    pub index: u8,
    /// 功能类别。
    pub kind: PlotKind,
    /// XZ 占位包围盒。
    pub bounds: Rect,
    /// 地面高度 Y。
    pub floor_y: Coord,
    /// 入口锚点 `[x, z]`。
    pub entrance: [Coord; 2],
    /// 预留床位数。
    pub beds: u8,
}

/// 槽位规划与校验错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanError {
    /// 世界坐标超出 64 位 [`Coord`] 安全范围。
    CoordinateOverflow,
    /// 槽位列表为空。
    EmptyPlan,
    /// 缺少中心铜钟广场。
    MissingBellPlaza,
    /// 某槽位包围盒非法（槽位序号）。
    InvalidBounds(u8),
    /// 两个槽位重叠（序号对）。
    SlotOverlap(u8, u8),
    /// 两个槽位间净间隔不足（序号对、要求的最少空格数）。
    InsufficientGap(u8, u8, Coord),
}

/// 一座多群系风格村庄的确定性槽位规划。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StyledPlan {
    /// 选用的群系建筑风格。
    pub style: BiomeStyle,
    /// 世界种子。
    pub seed: i64,
    /// 中心铜钟广场锚点 `[x, y, z]`。
    pub center: [Coord; 3],
    /// 整体旋转档位（`0..4`，每档 90°）。
    pub rotation: u8,
    /// 全部功能槽位。
    pub slots: Vec<PlotSlot>,
    /// 外接总包围盒。
    pub outer_bounds: Rect,
}
