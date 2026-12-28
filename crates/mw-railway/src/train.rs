//! 一列车：车在哪、有多重、跑多快。

use crate::stock::{Car, Loco};
use crate::Pos;

/// 一格分成多少份记位置。
pub(crate) const UNIT: u64 = 1000;
/// 没有道砟的格限速，格/秒。
pub(crate) const ROUGH_SPEED: u64 = 4;

/// 列车在做什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    /// 停在某一头装卸、等发车。
    Dwell,
    /// 在路上。
    Running,
}

/// 一列车。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Train {
    pub loco: Loco,
    pub cars: Vec<Car>,
    pub phase: Phase,
    /// 在对方站（去程终点、回程起点）。
    pub away: bool,
    /// 走过和要走的格；停着时只有脚下一格。
    pub path: Vec<Pos>,
    /// 车头在 `path` 上的位置，千分之一格。
    pub head: u64,
    /// 已经占下分区的最远下标。
    pub reserved: usize,
    /// 这一趟的目的地轨格。
    pub goal: Pos,
    /// 这一趟的牵引定数，装货不超过它。
    pub limit: u64,
    /// 在站里连续几秒没装上东西。
    pub waited: u64,
    /// 蒸汽机车攒着、到站卸下的灰渣。
    pub ash: u64,
    /// 刚到站，还没卸空。
    pub unloading: bool,
    /// 有运行图时，起点站上一次发车是第几秒；0 是还没发过。
    pub last_departure: u64,
    /// 连续正点的班数。
    pub streak: u64,
    /// 在路上被别的车挡住了。
    pub halted: bool,
    /// 这一趟往返的目的地车站。
    pub dest: Pos,
}

impl Train {
    pub(crate) fn weight(&self) -> u64 {
        self.cars.iter().map(Car::weight).sum()
    }

    pub(crate) fn loaded(&self) -> u64 {
        self.cars.iter().map(Car::loaded).sum()
    }

    /// 重车跑得慢：拉满定数时只有最高速度的一半。千分之一格每刻。
    pub(crate) fn pace(&self, bedded: bool, turning: bool) -> u64 {
        let top = self.loco.top_speed() * UNIT / 20;
        let limit = self.limit.max(1);
        let mut v = top * (2 * limit - self.weight().min(limit)) / (2 * limit);
        if turning {
            v /= 2;
        }
        if !bedded {
            v = v.min(ROUGH_SPEED * UNIT / 20);
        }
        v.max(1)
    }

    /// 车尾所在的下标。
    pub(crate) fn tail(&self) -> usize {
        let length = (self.cars.len() as u64 + 1) * UNIT;
        (self.head.saturating_sub(length) / UNIT) as usize
    }
}
