//! 梯级：上游到下游依次结算，上游的下泄和泄洪是下游的来水。

use crate::{inflow_per_s, Reservoir, Step};

/// 整条梯级一秒的结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CascadeStep {
    /// 每座库的结果，顺序同传入的水库。
    pub dams: Vec<Step>,
    /// 合计电量。
    pub power: u64,
}

/// 结算第 `second` 秒。`dams` 从上游到下游排列；天然来水（平均每秒 `mean`）只进第一座；
/// 需求按下游优先分：下游用的是上游刚放下来的水。
pub fn step_cascade(dams: &mut [Reservoir], mean: u64, second: u64, demand: u64) -> CascadeStep {
    let mut out = CascadeStep::default();
    let mut water = inflow_per_s(mean, second);
    let mut left = demand;
    for dam in dams {
        let s = dam.step(water, left);
        water = s.released + s.spilled;
        left = left.saturating_sub(s.power);
        out.power += s.power;
        out.dams.push(s);
    }
    out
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
            eco_per_s: 0,
            turbine_per_s: 50,
            power_full: 4,
        }
    }

    #[test]
    fn downstream_reuses_water_released_upstream() {
        let mut one = [dam(500)];
        let mut two = [dam(500), dam(500)];
        let a = step_cascade(&mut one, 0, 0, 1000);
        let b = step_cascade(&mut two, 0, 0, 1000);
        assert!(b.power > a.power);
        assert_eq!(
            two[1].water,
            500 + two_released(&b, 0) - two_released(&b, 1)
        );
    }

    fn two_released(s: &CascadeStep, i: usize) -> u64 {
        s.dams[i].released
    }

    #[test]
    fn seasons_change_inflow() {
        let (mut wet, mut dry) = ([dam(0)], [dam(0)]);
        step_cascade(&mut wet, 20, 0, 0);
        step_cascade(&mut dry, 20, crate::SEASON_S, 0);
        assert_eq!((wet[0].water, dry[0].water), (30, 10));
    }
}
