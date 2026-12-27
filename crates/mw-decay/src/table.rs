//! 衰变表和一批热料。
//!
//! 三种会衰变的核素排成一条链，链外有两种不再变的终点：长寿重核和核碎片。
//! 量用毫份记，每秒按千分比减少、向上取整，所以再少也会走完。

/// 一份等于多少毫份。
pub const UNIT: u64 = 1_000;

/// 会衰变的核素，按链上的先后。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Nuclide {
    /// 新生重核：刚打出来，半衰期约 6 秒。
    Fresh,
    /// 过渡重核：半衰期约 20 秒。
    Passing,
    /// 近岛重核：半衰期约 90 秒。
    Near,
}

impl Nuclide {
    /// 全部，按链上的先后。
    pub const ALL: [Self; 3] = [Self::Fresh, Self::Passing, Self::Near];

    /// 每秒衰变掉千分之几。
    pub const fn loss_permille(self) -> u64 {
        match self {
            Self::Fresh => 109,
            Self::Passing => 34,
            Self::Near => 8,
        }
    }

    /// 衰变掉的料里有百分之几裂成核碎片，其余往下一级走。
    pub const fn shard_percent(self) -> u64 {
        match self {
            Self::Fresh => 10,
            Self::Passing => 20,
            Self::Near => 40,
        }
    }

    /// 稳定化时每四份能留住几份：越早抓到留得越多。
    pub const fn kept_quarters(self) -> u64 {
        match self {
            Self::Fresh => 4,
            Self::Passing => 3,
            Self::Near => 2,
        }
    }
}

/// 一批热料，单位都是毫份。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Batch {
    /// 三种核素各有多少，与 [`Nuclide::ALL`] 同序。
    pub live: [u64; 3],
    /// 长寿重核：可以出库存放。
    pub long: u64,
    /// 核碎片：回收铂族和铅。
    pub shards: u64,
}

impl Batch {
    /// 只有新生重核的一批。
    pub fn fresh(amount: u64) -> Self {
        Self {
            live: [amount, 0, 0],
            ..Self::default()
        }
    }

    /// 还会衰变的总量。
    pub fn hot(&self) -> u64 {
        self.live.iter().sum()
    }

    /// 总量；衰变前后不变。
    pub fn total(&self) -> u64 {
        self.hot() + self.long + self.shards
    }

    /// 什么都没有。
    pub fn is_empty(&self) -> bool {
        self.total() == 0
    }

    /// 走一秒。各核素按这一秒开始时的量算，同一秒里不会连跳两级。
    pub fn decay(&mut self) {
        let mut gain = [0; 4];
        for (i, nuclide) in Nuclide::ALL.into_iter().enumerate() {
            let lost = (self.live[i] * nuclide.loss_permille()).div_ceil(1_000);
            let shards = lost * nuclide.shard_percent() / 100;
            self.live[i] -= lost;
            self.shards += shards;
            gain[i + 1] = lost - shards;
        }
        self.live[1] += gain[1];
        self.live[2] += gain[2];
        self.long += gain[3];
    }

    /// 并入另一批。
    pub fn add(&mut self, other: Self) {
        for (a, b) in self.live.iter_mut().zip(other.live) {
            *a += b;
        }
        self.long += other.long;
        self.shards += other.shards;
    }

    /// 只取走一种核素，单独成一批。
    pub fn pick(&mut self, nuclide: Nuclide) -> Self {
        let mut out = Self::default();
        out.live[nuclide as usize] = std::mem::take(&mut self.live[nuclide as usize]);
        out
    }

    /// 全部稳定化：返回留住的稳定岛核素，其余当场变成长寿重核。
    pub fn stabilize(&mut self) -> u64 {
        let mut kept = 0;
        for (i, nuclide) in Nuclide::ALL.into_iter().enumerate() {
            let had = std::mem::take(&mut self.live[i]);
            let held = had * nuclide.kept_quarters() / 4;
            kept += held;
            self.long += had - held;
        }
        kept
    }
}
