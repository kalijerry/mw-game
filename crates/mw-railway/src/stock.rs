//! 机车、货车和货物：容量、重量、牵引力和车速（数值暂定）。

use std::collections::BTreeMap;

/// 一列车最多挂几节。
pub const MAX_CARS: usize = 16;

/// 机车。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Loco {
    /// 蒸汽机车：烧煤、喝水、出灰渣。
    Steam,
    /// 内燃机车：烧柴油。
    Diesel,
    /// 电力机车：全程接触网，沿线变电所供电。
    Electric,
}

impl Loco {
    /// 全部种类，存档和登记按这个顺序编号。
    pub const ALL: [Self; 3] = [Self::Steam, Self::Diesel, Self::Electric];

    /// 平直线路上能拉的重量（一节空车算 1，满载算 4）。
    pub fn pull(self) -> u64 {
        match self {
            Self::Steam => 16,
            Self::Diesel => 32,
            Self::Electric => 48,
        }
    }

    /// 空载的最高速度，格/秒。
    pub fn top_speed(self) -> u64 {
        match self {
            Self::Steam => 10,
            Self::Diesel => 14,
            Self::Electric => 20,
        }
    }
}

/// 货车。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Wagon {
    /// 敞车，装散货。
    Bulk,
    /// 罐车，装液体。
    Tank,
    /// 冷藏车。
    Cold,
    /// 集装箱平车。
    Container,
    /// 长大货物平车。
    Long,
}

impl Wagon {
    /// 全部种类，存档和登记按这个顺序编号。
    pub const ALL: [Self; 5] = [
        Self::Bulk,
        Self::Tank,
        Self::Cold,
        Self::Container,
        Self::Long,
    ];

    /// 一节装多少：件数，罐车是毫升。
    pub fn capacity(self) -> u64 {
        match self {
            Self::Bulk => 512,
            Self::Tank => 16_000,
            Self::Cold | Self::Long => 256,
            Self::Container => 384,
        }
    }
}

/// 一种货：物品或流体编号。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cargo {
    /// 物品。
    Item(u32),
    /// 流体，按毫升计。
    Fluid(u32),
}

/// 一节车和车上的货。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Car {
    /// 车型。
    pub wagon: Wagon,
    /// 车上的货。
    pub load: BTreeMap<Cargo, u64>,
}

impl Car {
    /// 一节空车。
    pub fn new(wagon: Wagon) -> Self {
        Self {
            wagon,
            load: BTreeMap::new(),
        }
    }

    /// 装了多少。
    pub fn loaded(&self) -> u64 {
        self.load.values().sum()
    }

    /// 重量，单位千分之一辆空车。
    pub(crate) fn weight(&self) -> u64 {
        1000 + self.loaded() * 3000 / self.wagon.capacity()
    }

    /// 还能装多少，同时不超过 `spare`（千分之一重量）。
    pub(crate) fn room(&self, spare: u64) -> u64 {
        let by_space = self.wagon.capacity().saturating_sub(self.loaded());
        by_space.min(spare * self.wagon.capacity() / 3000)
    }
}
