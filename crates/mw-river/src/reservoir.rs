//! 单座水库。

/// 每进这么多水沉下一份泥沙。
const WATER_PER_SILT: u64 = 500;

/// 一座水库。水量、库容、泥沙用同一种单位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reservoir {
    /// 设计库容（泥沙没占任何空间时）。
    pub capacity: u64,
    /// 现有水量。
    pub water: u64,
    /// 库底泥沙，占掉同样多的库容，最多占一半。
    pub silt: u64,
    /// 还不够沉出一份泥沙的进水余数。
    pub silt_rem: u64,
    /// 下游要求的最低下泄量，每秒。
    pub eco_per_s: u64,
    /// 水轮机每秒最多过多少水。
    pub turbine_per_s: u64,
    /// 满水位时每份水发多少电；空库时是它的一半。
    pub power_full: u64,
}

/// 一秒的结果。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Step {
    /// 发出的电量。
    pub power: u64,
    /// 经水轮机放出的水。
    pub released: u64,
    /// 满库后直接泄掉的水（不发电）。
    pub spilled: u64,
}

impl Reservoir {
    /// 去掉泥沙后的可用库容。
    pub fn usable(&self) -> u64 {
        self.capacity.saturating_sub(self.silt)
    }

    /// 水位，千分数。
    pub fn level_permille(&self) -> u64 {
        match self.usable() {
            0 => 0,
            u => self.water.min(u).saturating_mul(1000) / u,
        }
    }

    /// 当前水位下每份水发的电量。
    fn power_per_water_permille(&self) -> u64 {
        self.power_full
            .saturating_mul(500 + self.level_permille() / 2)
    }

    /// 结算一秒：先进水，再按需求发电（不低于生态流量），最后超出库容的泄掉。
    pub fn step(&mut self, inflow: u64, demand: u64) -> Step {
        self.water = self.water.saturating_add(inflow);
        let rem = self.silt_rem.saturating_add(inflow);
        self.silt_rem = rem % WATER_PER_SILT;
        self.silt = self
            .silt
            .saturating_add(rem / WATER_PER_SILT)
            .min(self.capacity / 2);
        let each = self.power_per_water_permille();
        let wanted = match each {
            0 => 0,
            e => demand.saturating_mul(1000).div_ceil(e),
        };
        let released = wanted
            .max(self.eco_per_s)
            .min(self.turbine_per_s)
            .min(self.water);
        self.water -= released;
        let spilled = self.water.saturating_sub(self.usable());
        self.water -= spilled;
        Step {
            power: released.saturating_mul(each) / 1000,
            released,
            spilled,
        }
    }

    /// 清淤：最多挖出 `most` 份泥沙，返回挖出的份数。
    pub fn dredge(&mut self, most: u64) -> u64 {
        let out = self.silt.min(most);
        self.silt -= out;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dam(water: u64) -> Reservoir {
        Reservoir {
            capacity: 1000,
            water,
            silt: 0,
            silt_rem: 0,
            eco_per_s: 2,
            turbine_per_s: 50,
            power_full: 4,
        }
    }

    #[test]
    fn high_water_gives_more_power_but_less_room() {
        let (mut high, mut low) = (dam(950), dam(200));
        let a = high.step(100, 80);
        let b = low.step(100, 80);
        assert!(a.released < b.released, "高水位发同样的电用水更少");
        assert!(a.spilled > 0 && b.spilled == 0, "高水位接不住来水");
    }

    #[test]
    fn eco_flow_runs_without_demand_and_dry_dam_gives_nothing() {
        let mut d = dam(500);
        assert_eq!(d.step(0, 0).released, 2);
        assert_eq!(dam(0).step(0, 80), Step::default());
    }

    #[test]
    fn silt_takes_room_until_dredged() {
        let mut d = dam(0);
        for _ in 0..100 {
            d.step(50, 0);
        }
        assert_eq!(d.silt, 10);
        assert_eq!(d.usable(), 990);
        assert_eq!(d.dredge(64), 10);
        assert_eq!(d.usable(), 1000);
    }
}
