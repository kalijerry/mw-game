//! 丰水期和枯水期按游戏时间轮换。

/// 一个水季的长度，游戏秒。
pub const SEASON_S: u64 = 1200;

/// 当前水季。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Season {
    /// 丰水期：来水是平均的一倍半。
    Wet,
    /// 枯水期：来水是平均的一半。
    Dry,
}

impl Season {
    /// 游戏时间（秒）所在的水季，从丰水期开始。
    pub fn at(second: u64) -> Season {
        if (second / SEASON_S) % 2 == 0 {
            Season::Wet
        } else {
            Season::Dry
        }
    }
}

/// 天然来水：`mean` 是全年平均的每秒水量。
pub fn inflow_per_s(mean: u64, second: u64) -> u64 {
    match Season::at(second) {
        Season::Wet => mean.saturating_mul(3) / 2,
        Season::Dry => mean / 2,
    }
}
