//! 齿轮传动网络：定义传动零件、咬合关系、转速、负载与停因的纯规则契约。
//!
//! 整串相连的零件只在拆装时调用 [`solve`] 解算一次，产出每格的带符号转速（转每分）
//! 与零时刻齿相位；渲染侧按游戏时间调用 [`Turning::angle_turns`] 计算角度，
//! 不做逐帧模拟或物理碰撞。本包不依赖墙钟、线程、方块表、机器或图形库。
//!
//! 咬合规则（节圆半径按格计，小齿轮 8 齿，大齿轮 16 齿）：
//! - 同轴向出轴口相接的零件同速、同相位（转角齿轮按各自出轴口朝外方向反向）；
//! - 两个小齿轮正交并排（轴平行、紧挨）反向同速；
//! - 大小齿轮斜对角咬合（轴平行、偏移 `(±1, ±1)`），小齿轮转速翻倍并反向；
//! - 大齿轮与任何齿轮正交紧挨，或两个大齿轮斜对角重叠，判定为 [`Fault::Crowded`]。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod solve;

pub use solve::solve;

use mw_coord::Coord;
use std::collections::BTreeMap;

/// 世界格子坐标（固定 64 位 [`Coord`]）。
pub type Cell = [Coord; 3];

/// 轮缘允许的最高转速（转每分）。
pub const MAX_RPM: f64 = 256.0;

/// 小齿轮齿数。
pub const SMALL_TEETH: u16 = 8;

/// 大齿轮齿数。
pub const LARGE_TEETH: u16 = 16;

/// 小齿轮节圆半径（格）。
pub const SMALL_PITCH_RADIUS: f64 = 7.6 / 16.0;

/// 大齿轮节圆半径（格）。
pub const LARGE_PITCH_RADIUS: f64 = 15.1 / 16.0;

/// 转速与负载比较的浮点容差。
pub const RPM_EPS: f64 = 1e-6;

/// 零件所沿的世界坐标轴。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Axis {
    /// 世界 X 轴。
    X,
    /// 世界 Y 轴。
    Y,
    /// 世界 Z 轴。
    Z,
}

impl Axis {
    /// 按 X、Y、Z 排列的全部轴向。
    pub const ALL: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

    /// 在 [`Cell`] 数组中的下标（X=0，Y=1，Z=2）。
    pub const fn index(self) -> usize {
        self as usize
    }

    /// 由下标还原轴向；越界返回 `None`。
    pub const fn from_index(index: usize) -> Option<Axis> {
        match index {
            0 => Some(Axis::X),
            1 => Some(Axis::Y),
            2 => Some(Axis::Z),
            _ => None,
        }
    }

    /// 垂直于当前轴的右手正交平面基底 `(u, v)`，满足 `u × v = self`。
    pub const fn plane_axes(self) -> (Axis, Axis) {
        match self {
            Axis::X => (Axis::Y, Axis::Z),
            Axis::Y => (Axis::Z, Axis::X),
            Axis::Z => (Axis::X, Axis::Y),
        }
    }
}

/// 方块的六个朝向面（某根轴的正向或反向）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Side {
    /// 面法线所在轴。
    pub axis: Axis,
    /// `true` 为轴正方向，`false` 为负方向。
    pub positive: bool,
}

impl Side {
    /// 按 `-X, +X, -Y, +Y, -Z, +Z` 排列的六个面。
    pub const ALL: [Side; 6] = [
        Side::new(Axis::X, false),
        Side::new(Axis::X, true),
        Side::new(Axis::Y, false),
        Side::new(Axis::Y, true),
        Side::new(Axis::Z, false),
        Side::new(Axis::Z, true),
    ];

    /// 构造一个面朝向。
    pub const fn new(axis: Axis, positive: bool) -> Self {
        Self { axis, positive }
    }

    /// 方向符号：正向 `1.0`，反向 `-1.0`。
    pub const fn sign(self) -> f64 {
        if self.positive {
            1.0
        } else {
            -1.0
        }
    }

    /// 对立面。
    pub const fn opposite(self) -> Self {
        Self {
            axis: self.axis,
            positive: !self.positive,
        }
    }
}

/// 一格内安装的传动零件。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    /// 沿指定轴的直传动轴。
    Shaft(Axis),
    /// 沿指定轴的小齿轮（[`SMALL_TEETH`] 齿）。
    Small(Axis),
    /// 沿指定轴的大齿轮（[`LARGE_TEETH`] 齿）。
    Large(Axis),
    /// 转角伞齿轮：两个出轴口须互相垂直。
    Corner(Side, Side),
    /// 动力源（如水车）：六个面均可出轴，转速单位为转每分。
    Source {
        /// 动力源额定转速（转每分，带符号）。
        rpm: f64,
        /// 动力源可提供的总负载上限（扭力 × 转速同量纲）。
        capacity: f64,
    },
    /// 受驱机器负载：消耗负载与绝对转速成正比，且只吃动力不往外传。
    Load {
        /// 每转每分的负载系数（非负）。
        impact: f64,
    },
}

impl Part {
    /// 零件参数是否合法（转角口正交、数值有限且负载/容量非负）。
    pub fn is_valid(self) -> bool {
        match self {
            Part::Shaft(_) | Part::Small(_) | Part::Large(_) => true,
            Part::Corner(a, b) => a.axis != b.axis,
            Part::Source { rpm, capacity } => {
                rpm.is_finite() && capacity.is_finite() && capacity >= 0.0
            }
            Part::Load { impact } => impact.is_finite() && impact >= 0.0,
        }
    }

    /// 零件在 `side` 面是否具备出轴口。
    pub fn has_port(self, side: Side) -> bool {
        match self {
            Part::Shaft(axis) | Part::Small(axis) | Part::Large(axis) => axis == side.axis,
            Part::Corner(a, b) => a.axis != b.axis && (side == a || side == b),
            Part::Source { .. } | Part::Load { .. } => true,
        }
    }

    /// 齿轮齿数；非齿轮零件返回 `None`。
    pub const fn teeth(self) -> Option<u16> {
        match self {
            Part::Small(_) => Some(SMALL_TEETH),
            Part::Large(_) => Some(LARGE_TEETH),
            Part::Shaft(_) | Part::Corner(_, _) | Part::Source { .. } | Part::Load { .. } => None,
        }
    }

    /// 齿轮节圆半径（格）；非齿轮零件返回 `None`。
    pub const fn pitch_radius(self) -> Option<f64> {
        match self {
            Part::Small(_) => Some(SMALL_PITCH_RADIUS),
            Part::Large(_) => Some(LARGE_PITCH_RADIUS),
            Part::Shaft(_) | Part::Corner(_, _) | Part::Source { .. } | Part::Load { .. } => None,
        }
    }
}

/// 整串传动停转的原因（数值优先级：`Jam` > `Crowded` > `TooFast` > `Overload`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Fault {
    /// 两条传导路径给出的转速或方向不一致，或零件/参数非法。
    Jam,
    /// 大齿轮与另一齿轮正交紧挨，或两个大齿轮斜对角重叠。
    Crowded,
    /// 某格绝对转速超过 [`MAX_RPM`]。
    TooFast,
    /// 负载需求超过动力源总容量。
    Overload,
}

impl Fault {
    /// 供语言键与联机查询使用的稳定短键。
    pub const fn as_key(self) -> &'static str {
        match self {
            Fault::Overload => "overload",
            Fault::Jam => "jam",
            Fault::Crowded => "crowded",
            Fault::TooFast => "too_fast",
        }
    }
}

/// 单格零件的解算结果。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turning {
    /// 所属传动串在 [`Solved::trains`] 中的下标。
    pub train: usize,
    /// 带符号转速（转每分，绕所在轴正方向；转角齿轮按首个出轴口朝外方向记录）。
    pub rpm: f64,
    /// 零时刻齿中心相对正基底轴的起始相位（圈，`[0, 1/teeth)`）。
    pub phase: f64,
}

impl Turning {
    /// 游戏时间 `game_seconds` 秒时的累计转角（圈，含起始相位）。
    pub fn angle_turns(self, game_seconds: f64) -> f64 {
        self.phase + self.rpm * (game_seconds / 60.0)
    }
}

/// 一串相连的传动网络汇总。
#[derive(Clone, Debug, PartialEq)]
pub struct Train {
    /// 本串全部动力源的容量之和。
    pub capacity: f64,
    /// 本串已计入负载的需求之和（`sum(impact * |rpm|)`）。
    pub demand: f64,
    /// 停转原因；`None` 表示正常运行。
    pub fault: Option<Fault>,
    /// 本串包含的动力源格子（按 BFS 访问序）。
    pub sources: Vec<Cell>,
    /// 本串带动的负载格子（按 BFS 访问序）。
    pub loads: Vec<Cell>,
}

impl Train {
    /// 本串是否处于正常运行状态。
    pub fn is_running(&self) -> bool {
        self.fault.is_none()
    }

    /// 负载率 `demand / capacity`；容量近似为零时返回 `None`。
    pub fn load_ratio(&self) -> Option<f64> {
        (self.capacity > RPM_EPS).then_some(self.demand / self.capacity)
    }
}

/// 全量解算结果；动力源够不到的孤立零件不会出现在 [`Self::cells`] 中。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Solved {
    /// 每一格受驱零件的解算结果。
    pub cells: BTreeMap<Cell, Turning>,
    /// 全部传动串，下标对应 [`Turning::train`]。
    pub trains: Vec<Train>,
}

impl Solved {
    /// 查询 `cell` 所属的传动串；孤立或未登记的格子返回 `None`。
    pub fn train_of(&self, cell: Cell) -> Option<&Train> {
        self.cells.get(&cell).and_then(|t| self.trains.get(t.train))
    }

    /// 查询 `cell` 实际生效的带符号转速；停转或未接入时返回 `0.0`。
    pub fn effective_rpm(&self, cell: Cell) -> f64 {
        let Some(turning) = self.cells.get(&cell) else {
            return 0.0;
        };
        let running = self
            .trains
            .get(turning.train)
            .is_some_and(Train::is_running);
        if running {
            turning.rpm
        } else {
            0.0
        }
    }
}
