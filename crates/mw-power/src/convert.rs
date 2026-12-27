//! 变流与长距离输电的规则：纯整数，不依赖世界、物品和机器。
//!
//! 三件事：变流柜让贴着它的用电设备少耗电；没配滤波组的变流柜产生谐波，
//! 压低所在电网的电缆容量；交流母线越长可用容量越低，直流线不受长度影响，
//! 但两端要换流站。

use crate::Power;

/// 变流柜的种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Converter {
    /// 硅整流柜：便宜，发热大所以省得少。
    RectifierSilicon,
    /// 碳化硅整流柜。
    RectifierCarbide,
    /// 变频器，只对带电机的设备有用。
    Drive,
}

/// 用电设备吃什么电。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoadClass {
    /// 电解：吃直流。
    Electrolysis,
    /// 水泵、离心机、搅拌机这类电机负载。
    Motor,
}

/// 贴着 `converters` 时，这类设备实际耗电占标称的千分比。只取最省的一台，不叠加。
pub fn demand_permille(class: LoadClass, converters: impl IntoIterator<Item = Converter>) -> u32 {
    converters
        .into_iter()
        .filter_map(|c| match (class, c) {
            (LoadClass::Electrolysis, Converter::RectifierSilicon) => Some(900),
            (LoadClass::Electrolysis, Converter::RectifierCarbide) => Some(800),
            (LoadClass::Motor, Converter::Drive) => Some(750),
            _ => None,
        })
        .min()
        .unwrap_or(1000)
}

/// 每台没滤波的变流柜让电缆容量下降的千分比，以及封顶值。
const HARMONIC_STEP: u64 = 100;
const HARMONIC_MAX: u64 = 500;

/// 一张网里有 `unfiltered` 台没滤波的变流柜时，容量 `capacity` 的电缆还能用多少。
pub fn harmonic_capacity(capacity: Power, unfiltered: usize) -> Power {
    let lost = (unfiltered as u64)
        .saturating_mul(HARMONIC_STEP)
        .min(HARMONIC_MAX);
    capacity - capacity / 1000 * lost - capacity % 1000 * lost / 1000
}

/// 交流母线长度降容的参数，调手感只改这里的默认值。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AcRule {
    /// 不降容的最长连通节数。
    pub free_length: usize,
    /// 再长也保得住的容量，占额定的千分比。
    pub floor_permille: u64,
}

impl Default for AcRule {
    fn default() -> Self {
        Self {
            free_length: 512,
            floor_permille: 125,
        }
    }
}

impl AcRule {
    /// 一段连通的交流母线共 `length` 节时的可用容量：超过 `free_length` 后按长度反比
    /// 平缓下降，到 `floor_permille` 为止。
    pub fn capacity(&self, rated: Power, length: usize) -> Power {
        if length <= self.free_length {
            return rated;
        }
        let scaled = u128::from(rated) * self.free_length as u128 / length as u128;
        let floor = u128::from(rated) * u128::from(self.floor_permille) / 1000;
        scaled.max(floor) as Power
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_converter_only_helps_its_own_kind_of_load() {
        use Converter::*;
        assert_eq!(demand_permille(LoadClass::Electrolysis, []), 1000);
        assert_eq!(demand_permille(LoadClass::Electrolysis, [Drive]), 1000);
        assert_eq!(demand_permille(LoadClass::Motor, [RectifierCarbide]), 1000);
        let both = [RectifierSilicon, RectifierCarbide];
        assert_eq!(demand_permille(LoadClass::Electrolysis, both), 800);
        assert_eq!(demand_permille(LoadClass::Motor, [Drive]), 750);
    }

    #[test]
    fn harmonics_cost_a_tenth_each_up_to_half() {
        assert_eq!(harmonic_capacity(900, 0), 900);
        assert_eq!(harmonic_capacity(900, 1), 810);
        assert_eq!(harmonic_capacity(900, 9), 450);
    }

    #[test]
    fn a_long_ac_run_loses_capacity() {
        let rule = AcRule::default();
        assert_eq!(rule.capacity(3000, 512), 3000);
        assert_eq!(rule.capacity(3000, 513), 2994);
        assert_eq!(rule.capacity(3000, 1024), 1500);
        assert_eq!(rule.capacity(3000, 100_000), 375);
    }
}
