//! 齿轮传动网络：哪些零件连在一起、各转多快、带不带得动。
//!
//! 只在拆装时算一次，结果是每格的转速（带正负号，绕轴的正方向）和齿的起始角。
//! 画面按游戏时间乘转速得到角度，不逐个模拟，不做物理碰撞。
//! 这里不认识方块和机器：宿主把世界里的东西翻成 [`Part`]，再读 [`Train`]。
//!
//! 咬合规则（节圆半径按格计，小齿轮 8 齿，大齿轮 16 齿）：
//! 同轴向相接的零件同速；两个小齿轮并排（轴平行、紧挨）反向同速；
//! 大小齿轮斜对角咬合，小的快一倍。大齿轮紧挨着另一个齿轮会卡死。

mod solve;

pub use solve::solve;

use mw_coord::Coord;

/// 世界格子。
pub type Cell = [Coord; 3];

/// 轴向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    pub const ALL: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];

    /// 在坐标数组里的下标。
    pub fn index(self) -> usize {
        self as usize
    }
}

/// 一个方向：哪根轴，正向还是反向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Side {
    pub axis: Axis,
    pub positive: bool,
}

impl Side {
    pub fn sign(self) -> f64 {
        if self.positive {
            1.0
        } else {
            -1.0
        }
    }
}

/// 一格里装的传动零件。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Shaft(Axis),
    Small(Axis),
    Large(Axis),
    /// 转角齿轮：一对伞齿轮，两个出轴口互相垂直。
    Corner(Side, Side),
    /// 动力源（水车）：每个面都能出轴，转速按转每分。
    Source { rpm: f64, capacity: f64 },
    /// 要带动的机器：需要的扭力随转速成正比。
    Load { impact: f64 },
}

/// 整串停下的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// 带的东西超过动力源的能力。
    Overload,
    /// 两条路给同一个零件的转速或方向对不上。
    Jam,
    /// 大齿轮和别的齿轮挤在一起。
    Crowded,
    /// 转速超过上限。
    TooFast,
}

/// 一格的结果。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turning {
    /// 属于第几串。
    pub train: usize,
    /// 转每分，带号（绕所在轴的正方向；转角齿轮记第一个口朝外看进来的方向）。
    pub rpm: f64,
    /// 零时刻齿转过的圈数，保证相邻齿对得上。
    pub phase: f64,
}

/// 一串连在一起的零件。
#[derive(Clone, Debug, PartialEq)]
pub struct Train {
    pub capacity: f64,
    pub demand: f64,
    pub fault: Option<Fault>,
    pub sources: Vec<Cell>,
    pub loads: Vec<Cell>,
}

/// 整个世界的传动结果。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Solved {
    pub cells: std::collections::BTreeMap<Cell, Turning>,
    pub trains: Vec<Train>,
}

/// 轮缘允许的最高转速。
pub const MAX_RPM: f64 = 256.0;
