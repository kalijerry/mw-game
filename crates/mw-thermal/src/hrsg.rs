//! 分压余热锅炉：级数越多回收的热越多，冷态爬到满出力也越久。
//!
//! 公开接口是 [`Hrsg`] 和 [`Pressure`]。按整秒推进，只用整数。

/// 余热锅炉的压力级。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressure {
    /// 单压。
    Single,
    /// 双压：适合常启停。
    Double,
    /// 三压：适合长期满发。
    Triple,
}

impl Pressure {
    /// 热透以后，汽轮机发电占燃机出力的千分数。
    pub fn yield_permille(self) -> u64 {
        match self {
            Pressure::Single => 300,
            Pressure::Double => 400,
            Pressure::Triple => 460,
        }
    }

    /// 从全冷到热透要燃机连续运行的秒数。
    pub fn warm_s(self) -> u64 {
        match self {
            Pressure::Single => 30,
            Pressure::Double => 90,
            Pressure::Triple => 240,
        }
    }
}

/// 少发一份电、抽出多少毫升蒸汽（待平衡）。
pub const STEAM_ML_PER_POWER: u64 = 20;

/// 一台余热锅炉。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hrsg {
    /// 压力级。
    pub pressure: Pressure,
    /// 热度，单位是“连续运行秒数”，上限是 [`Pressure::warm_s`]。
    pub warmth_s: u64,
}

impl Hrsg {
    /// 一台冷炉。
    pub fn cold(pressure: Pressure) -> Self {
        Hrsg {
            pressure,
            warmth_s: 0,
        }
    }

    /// 结算一秒。`exhaust` 是这一秒燃机的出力，`heat_wanted` 是热网要抽走的电量当量；
    /// 返回（汽轮机发电，抽走供热的量）。抽汽最多取一半，抽多少少发多少。
    /// 燃机停着时锅炉每两秒凉掉一秒的热度。
    pub fn step(&mut self, second: u64, exhaust: u64, heat_wanted: u64) -> (u64, u64) {
        let full = self.pressure.warm_s();
        if exhaust == 0 {
            if second % 2 == 0 {
                self.warmth_s = self.warmth_s.saturating_sub(1);
            }
            return (0, 0);
        }
        self.warmth_s = (self.warmth_s + 1).min(full);
        let steam = exhaust.saturating_mul(self.pressure.yield_permille()) / 1000;
        let steam = steam.saturating_mul(self.warmth_s) / full;
        let heat = heat_wanted.min(steam / 2);
        (steam - heat, heat)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(p: Pressure, on: u64, cycles: u64) -> u64 {
        let mut h = Hrsg::cold(p);
        let mut t = 0;
        let mut sum = 0;
        for _ in 0..cycles {
            for s in 0..on * 3 {
                sum += h.step(t, if s < on { 100 } else { 0 }, 0).0;
                t += 1;
            }
        }
        sum
    }

    #[test]
    fn triple_wins_long_runs_and_double_wins_short_cycles() {
        assert!(run(Pressure::Triple, 2000, 1) > run(Pressure::Double, 2000, 1));
        assert!(run(Pressure::Double, 40, 10) > run(Pressure::Triple, 40, 10));
    }

    #[test]
    fn extraction_costs_power_and_is_capped() {
        let mut h = Hrsg {
            pressure: Pressure::Double,
            warmth_s: 90,
        };
        assert_eq!(h.step(1, 100, 10), (30, 10));
        assert_eq!(h.step(2, 100, 999), (20, 20));
    }
}
