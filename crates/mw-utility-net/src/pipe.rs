//! 介质、管径、保温。

/// 流体归哪类，决定沿途损失多少。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    /// 高压蒸汽。
    HighSteam,
    /// 蒸汽。
    Steam,
    /// 热水和凝水。
    HotWater,
    /// 煤气、氢气、氮气这类气体。
    Gas,
    /// 压缩空气，接头漏得多一些。
    Air,
}

impl Class {
    /// 每十格细管每秒损失多少毫升。
    pub const fn leak_per_ten(self, wrap: Wrap) -> u64 {
        let [bare, lagged] = match self {
            Self::HighSteam => [40, 8],
            Self::Steam => [20, 4],
            Self::HotWater => [10, 2],
            Self::Gas => [1, 1],
            Self::Air => [5, 5],
        };
        match wrap {
            Wrap::Bare => bare,
            Wrap::Lagged => lagged,
        }
    }
}

/// 管径。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Bore {
    /// 支管。
    Small,
    /// 干管。
    Large,
}

/// 外面包没包保温层。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Wrap {
    /// 裸管。
    Bare,
    /// 保温管。
    Lagged,
}

/// 一格管廊。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pipe {
    /// 管径。
    pub bore: Bore,
    /// 外包层。
    pub wrap: Wrap,
}

impl Pipe {
    /// 每秒最多过多少毫升。
    pub const fn flow(self) -> u64 {
        match self.bore {
            Bore::Small => 1_000,
            Bore::Large => 4_000,
        }
    }

    /// 这格走 `class` 时每秒损失的十分之一毫升数。
    pub const fn leak(self, class: Class) -> u64 {
        let small = class.leak_per_ten(self.wrap);
        match self.bore {
            Bore::Small => small,
            Bore::Large => small * 2,
        }
    }
}
