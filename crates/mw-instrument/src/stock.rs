//! 库存读数和阈值开关的规则。
//!
//! 读数是 0 到 15 的信号强度；开关有上下两条线，读数在两线之间时保持原状，
//! 所以存量在线上抖动时下游不会跟着开开停停。

/// 读数的满强度。
pub const FULL: u8 = 15;

/// 存量占容量的百分数；没有容量时是 0。
pub fn percent(held: u64, capacity: u64) -> u8 {
    if capacity == 0 {
        return 0;
    }
    (u128::from(held.min(capacity)) * 100 / u128::from(capacity)) as u8
}

/// 传感器送出的强度：空是 0，有一点就至少 1，满是 [`FULL`]。
pub fn strength(held: u64, capacity: u64) -> u8 {
    if capacity == 0 {
        return 0;
    }
    (u128::from(held.min(capacity)) * u128::from(FULL)).div_ceil(u128::from(capacity)) as u8
}

/// 开关盯着存量做什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// 补货：盯成品仓，低到下线开工，堆到上线停工。
    Refill,
    /// 让路：盯原料、燃料仓，高到上线才开工，跌到下线让给别人。
    Spare,
}

/// 一档设置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Band {
    pub purpose: Purpose,
    /// 下线，百分数。
    pub low: u8,
    /// 上线，百分数。
    pub high: u8,
}

const fn band(purpose: Purpose, low: u8, high: u8) -> Band {
    Band { purpose, low, high }
}

/// 可选的档位，右键依次换。两个补货档差在启停次数和压仓多少；
/// 两个让路档的线越高越早让路，接在不要紧的产线上。
pub const BANDS: [Band; 4] = [
    band(Purpose::Refill, 50, 90),
    band(Purpose::Refill, 10, 90),
    band(Purpose::Spare, 20, 50),
    band(Purpose::Spare, 50, 80),
];

impl Band {
    /// 读到 `percent` 之后开关是否接通；`on` 是原来的状态。
    pub fn next(&self, on: bool, percent: u8) -> bool {
        let (full, empty) = (percent >= self.high, percent <= self.low);
        match self.purpose {
            Purpose::Refill => empty || (on && !full),
            Purpose::Spare => full || (on && !empty),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 存量在上线附近抖动时，开关只翻一次。
    #[test]
    fn hysteresis_does_not_chatter() {
        let band = BANDS[0];
        let mut on = true;
        let mut flips = 0;
        for level in [60, 89, 90, 89, 91, 88, 70, 51, 50, 52] {
            let next = band.next(on, level);
            flips += u32::from(next != on);
            on = next;
        }
        assert_eq!(flips, 2);
        assert!(on);
    }

    /// 存量下跌时，线高的那一档先让路。
    #[test]
    fn higher_band_sheds_first() {
        assert!(!BANDS[3].next(true, 40));
        assert!(BANDS[2].next(true, 40));
        assert!(!BANDS[2].next(true, 20));
    }

    #[test]
    fn strength_covers_both_ends() {
        assert_eq!(
            [strength(0, 64), strength(1, 64), strength(64, 64)],
            [0, 1, 15]
        );
        assert_eq!(percent(45, 90), 50);
    }
}
