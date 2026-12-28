//! 架空线路的规则：塔怎么接成一条线、变电站间隔怎么摆才算数、投运要多久、什么时候成环。
//!
//! 只认坐标和“这一格是什么”，不认识世界和方块编号。规则：
//!
//! - 线从一个间隔出发，[`GANTRY`] 格内正对着一基终端塔，沿坐标轴走到另一基终端塔，再进对面的间隔；
//! - 直线塔不改方向，拐弯只能在转角塔上拐直角；
//! - 塔摞两层是高塔，相邻两塔的档距按矮的那基算（[`LOW_SPAN`] / [`TALL_SPAN`]）；
//! - 间隔背离线路依次是开关柜、变压器，这三格两侧要空出检修通道；
//! - 两条线不能共用塔；两条线两端各自相距 [`SITE`] 格以内就是双回，停一条另一条照送。

mod route;
mod station;

pub use route::{trace, walk, Fault, Line, Walk};
pub use station::{commission_ms, ringed};

pub use mw_coord::Coord;

/// 一格的坐标：东、上、南。
pub type Pos = [Coord; 3];

/// 间隔和终端塔最远隔几格。
pub const GANTRY: Coord = 4;
/// 矮塔的档距。
pub const LOW_SPAN: Coord = 16;
/// 高塔（两层）的档距。
pub const TALL_SPAN: Coord = 32;
/// 相邻两塔底座最多差几格高。
pub const RISE: Coord = 4;
/// 一条线最多几基塔。
pub const MAX_TOWERS: usize = 256;
/// 两个间隔相距这么多格以内算同一座变电站。
pub const SITE: Coord = 16;

/// 一格上和线路有关的东西。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    /// 空的。
    Air,
    /// 出线间隔。
    Bay,
    /// 间隔里的开关柜。
    Switchgear,
    /// 变压器。
    Transformer,
    /// 直线塔。
    Straight,
    /// 转角塔。
    Corner,
    /// 终端塔。
    Terminal,
    /// 别的东西。
    Other,
}

impl Cell {
    /// 是不是某一种塔。
    pub fn is_tower(self) -> bool {
        matches!(self, Cell::Straight | Cell::Corner | Cell::Terminal)
    }
}

/// 读世界里某一格。
pub trait Ground {
    /// `pos` 上是什么。
    fn cell(&self, pos: Pos) -> Cell;
}
