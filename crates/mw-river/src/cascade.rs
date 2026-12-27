//! 梯级：上游到下游依次结算，上游的下泄和泄洪是下游的来水。

use crate::{inflow_per_s, Reservoir, Step};

/// 结算第 `second` 秒。`dams` 要按上游在前排好；`down[i]` 是第 `i` 座的下游（必须排在它后面）。
/// 没有上游的库吃天然来水（全年平均每秒 `mean[i]`），有上游的只接上游放下来的水。
/// `demand[i]` 是第 `i` 座这一秒要出的电。长度不齐的部分按没有下游、没有来水、没有需求算。
pub fn step_cascade(
    dams: &mut [Reservoir],
    down: &[Option<usize>],
    mean: &[u64],
    second: u64,
    demand: &[u64],
) -> Vec<Step> {
    let next = |i: usize| {
        down.get(i)
            .copied()
            .flatten()
            .filter(|&d| d > i && d < dams.len())
    };
    let next: Vec<Option<usize>> = (0..dams.len()).map(next).collect();
    let mut water = vec![0u64; dams.len()];
    for (i, w) in water.iter_mut().enumerate() {
        if !next.contains(&Some(i)) {
            *w = inflow_per_s(mean.get(i).copied().unwrap_or(0), second);
        }
    }
    let mut out = Vec::with_capacity(dams.len());
    for (i, dam) in dams.iter_mut().enumerate() {
        let s = dam.step(water[i], demand.get(i).copied().unwrap_or(0));
        if let Some(d) = next[i] {
            water[d] = water[d].saturating_add(s.released + s.spilled);
        }
        out.push(s);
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
        let mut two = [dam(500), dam(500)];
        let s = step_cascade(&mut two, &[Some(1), None], &[0, 0], 0, &[80, 80]);
        assert_eq!(two[1].water, 500 + s[0].released - s[1].released);
    }

    #[test]
    fn seasons_change_inflow() {
        let (mut wet, mut dry) = ([dam(0)], [dam(0)]);
        step_cascade(&mut wet, &[None], &[20], 0, &[0]);
        step_cascade(&mut dry, &[None], &[20], crate::SEASON_S, &[0]);
        assert_eq!((wet[0].water, dry[0].water), (30, 10));
    }
}
