//! 设备种类和每秒的进出。数值是暂定值。

use serde::{Deserialize, Serialize};

/// 每种储量的上限（单位）。
pub const CAPACITY: u64 = 3600;
/// 温度偏离舒适点超过这个值就住不了人。
pub const COMFORT_LIMIT: i64 = 200;
/// 应急储备能顶的秒数。
pub const RESERVE_SECONDS: u32 = 300;

/// 一种生保设备。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Device {
    /// 供氧：氧快见底时电解净水出氧。
    Electrolyzer,
    /// 除碳：把二氧化碳拆成碳和水。
    Scrubber,
    /// 水回收：灰水变净水，剩下浓盐水。
    Recycler,
    /// 种植舱：吃二氧化碳和水，出氧和口粮，蒸腾的水进灰水。
    GrowBay,
    /// 蒸干浓盐水，把水要回来。
    BrineDryer,
    /// 就地化冰取水；只有建在有冰的地方才装得上，由宿主把关。
    IceMelter,
    /// 温控：把温度往舒适点拉。
    Thermal,
}

impl Device {
    /// 结算顺序：电不够时排在前面的先开。
    pub const ORDER: [Self; 7] = [
        Self::Thermal,
        Self::Scrubber,
        Self::Electrolyzer,
        Self::Recycler,
        Self::GrowBay,
        Self::BrineDryer,
        Self::IceMelter,
    ];

    /// 开一台要占的电力。
    pub const fn power(self) -> u64 {
        match self {
            Self::Thermal => 16,
            Self::Scrubber => 24,
            Self::Electrolyzer => 32,
            Self::Recycler => 12,
            Self::GrowBay => 20,
            Self::BrineDryer => 8,
            Self::IceMelter => 16,
        }
    }
}

/// 站里装了几台什么设备。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fitting {
    /// 按 [`Device::ORDER`] 的台数。
    pub counts: [u32; 7],
}

impl Fitting {
    /// 加上 `n` 台 `device`。
    pub fn with(mut self, device: Device, n: u32) -> Self {
        for (i, d) in Device::ORDER.into_iter().enumerate() {
            if d == device {
                self.counts[i] = self.counts[i].saturating_add(n);
            }
        }
        self
    }

    /// 在 `power` 电力下各开几台。
    pub(crate) fn running(&self, mut power: u64) -> [u64; 7] {
        let mut on = [0; 7];
        for (i, d) in Device::ORDER.into_iter().enumerate() {
            let n = (power / d.power()).min(u64::from(self.counts[i]));
            power -= n * d.power();
            on[i] = n;
        }
        on
    }
}
