//! 激光光路：从激光器沿直线追到工位，算每个工位拿到的光强和精度。纯整数运算，只看坐标。
//!
//! 公开接口：[`Layout`] 记下世界里的光学件、振源和隔振地基，[`Layout::solve`] 给出每个工位的
//! [`Verdict`] 和光经过的格子。本包不依赖世界、机器和物品；谁是光学件由调用方决定。
//!
//! 规则：
//! - 光只走水平直线，从激光器正面射出，最远 [`RANGE`] 格，碰到实心方块就断。
//! - 反射镜把光转到自己的朝向，分光镜一半直走、一半转到自己的朝向。两者只对同一波段有效，
//!   波段不对就把光挡住。每过一面都损失一成。
//! - 气体激光功率最大，晶体居中，半导体最弱。每种加工要的最低光强见 [`Job::needs`]。
//! - 激光器和加工对路时精度是满的，不对路扣 [`MISMATCH`]。
//! - 光路上的件（激光器、镜子、工位）周围有振源时每件扣 [`SHAKE`]，正下方垫隔振地基的不扣。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use mw_coord::Coord;
use std::collections::{BTreeMap, BTreeSet};

mod route;
mod trace;

pub use route::{route_profile, OpticalRouteProfile};

/// 一个格子的位置：东西、上下、南北。
pub type Cell = [Coord; 3];

/// 光从激光器出来最远走多少格，各段合计。
pub const RANGE: u32 = 32;
/// 一路上最多经过几面镜子。
pub const MAX_OPTICS: usize = 8;
/// 振源在水平这么多格以内算挨着。
pub const SHAKE_REACH: u64 = 4;
/// 一件受振扣多少精度。
pub const SHAKE: u32 = 15;
/// 激光器和加工不对路扣多少精度。
pub const MISMATCH: u32 = 30;
/// 精度低于这个数不开工。
pub const MIN_QUALITY: u32 = 55;

/// 波段，也是激光器的种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Band {
    /// 气体激光：功率大、体积大。
    Gas,
    /// 晶体激光：能聚焦。
    Crystal,
    /// 半导体激光：省电、光斑差。
    Diode,
}

impl Band {
    /// 出口光强。
    pub const fn strength(self) -> u32 {
        match self {
            Self::Gas => 1200,
            Self::Crystal => 800,
            Self::Diode => 500,
        }
    }

    /// 用这种激光加工时工位耗电是基准的百分之多少。
    pub const fn power_pct(self) -> u64 {
        match self {
            Self::Gas => 200,
            Self::Crystal => 150,
            Self::Diode => 100,
        }
    }
}

/// 工位做什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Job {
    /// 切厚板。
    Cut,
    /// 焊薄件。
    Weld,
    /// 打标。
    Mark,
    /// 干涉测量。
    Inspect,
}

impl Job {
    /// 开工要的最低光强。
    pub const fn needs(self) -> u32 {
        match self {
            Self::Cut => 520,
            Self::Weld => 300,
            Self::Mark => 150,
            Self::Inspect => 100,
        }
    }

    /// 这种加工对路的激光；干涉测量哪种都行。
    pub const fn suits(self, band: Band) -> bool {
        matches!(
            (self, band),
            (Self::Cut, Band::Gas)
                | (Self::Weld, Band::Crystal)
                | (Self::Mark, Band::Diode)
                | (Self::Inspect, _)
        )
    }
}

/// 水平朝向。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Heading {
    /// 北（-z）。
    North,
    /// 东（+x）。
    East,
    /// 南（+z）。
    South,
    /// 西（-x）。
    West,
}

impl Heading {
    /// 按序号取朝向：0 北、1 东、2 南、3 西。
    pub const fn from_turn(turn: u8) -> Self {
        match turn % 4 {
            0 => Self::North,
            1 => Self::East,
            2 => Self::South,
            _ => Self::West,
        }
    }

    fn step(self, [x, y, z]: Cell) -> Cell {
        match self {
            Self::North => [x, y, z.wrapping_sub(1)],
            Self::East => [x.wrapping_add(1), y, z],
            Self::South => [x, y, z.wrapping_add(1)],
            Self::West => [x.wrapping_sub(1), y, z],
        }
    }
}

/// 世界里的一件光学件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Element {
    /// 激光器和它射出的方向。
    Laser(Band, Heading),
    /// 反射镜和反射出去的方向。
    Mirror(Band, Heading),
    /// 分光镜和分出去那一路的方向。
    Splitter(Band, Heading),
    /// 工位。
    Station(Job),
}

/// 一个工位拿到的光。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    /// 哪种激光。
    pub band: Band,
    /// 到工位时的光强。
    pub strength: u32,
    /// 精度，0 到 100。
    pub quality: u32,
}

/// 一个工位能不能开工。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// 没有光照到。
    Dark,
    /// 光太弱：分得太多、镜子太多，或者这种激光功率不够。
    Weak,
    /// 精度太差：激光不对路又受振，或者受振的件太多。
    Scattered,
    /// 可以开工。
    Lit(Reading),
}

impl Verdict {
    fn rank(self) -> (u8, u32, u32) {
        match self {
            Self::Dark => (0, 0, 0),
            Self::Weak => (1, 0, 0),
            Self::Scattered => (2, 0, 0),
            Self::Lit(r) => (3, r.quality, r.strength),
        }
    }
}

/// 解出来的结果。
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Solution {
    /// 每个工位的结论。
    pub stations: BTreeMap<Cell, Verdict>,
    /// 光走过或被挡住的格子；这些格子变了要重新解。
    pub path: BTreeSet<Cell>,
}

/// 世界里全部光学件、振源和隔振地基。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    /// 光学件。
    pub elements: BTreeMap<Cell, Element>,
    /// 压力机、破碎机一类振源占的格子。
    pub shakers: BTreeSet<Cell>,
    /// 隔振地基。
    pub pads: BTreeSet<Cell>,
}
