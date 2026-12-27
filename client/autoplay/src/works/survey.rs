//! 选厂址：水泵只有装在地下水脉上才抽得出水。
//!
//! 水脉按世界种子分布，玩家靠勘探找；代玩直接按种子算出最近的一处，再走过去开工。

use super::outside::pumps;
use crate::bot::{Bot, Stuck};
use mw_fluidfield::FieldMap;
use mw_play::HallPrint;
use mw_worldgen::LatticeFields;

/// 往外找多远，格。
const REACH: i64 = 960;
/// 找的时候一步跨几格。水脉有几十格宽。
const STEP: usize = 4;

impl Bot {
    /// 走到一个地方，使在面前开工后图纸的水泵都落在水脉上。
    pub(super) fn go_to_wells(&mut self, print: &HallPrint, seed: i64) -> Result<(), Stuck> {
        let fields = LatticeFields::new(seed);
        let here = self.cell();
        // 终端开在站位的 [2, 0, 8] 处，水泵相对终端的位置由图纸定。
        let wells: Vec<[i64; 2]> = pumps(print.id)
            .map(|c| [c[0] - print.terminal[0] + 2, c[2] - print.terminal[2] + 8])
            .map(|[x, z]| [i64::from(x), i64::from(z)])
            .collect();
        let wet = |x: i64, z: i64| {
            let f = fields.field_at(x, z);
            f.is_some_and(|f| f.fluid == "water")
        };
        let fits = |dx: i64, dz: i64| {
            let (x, z) = (i64::from(here.x) + dx, i64::from(here.z) + dz);
            wells.iter().all(|w| wet(x + w[0], z + w[1]))
        };
        let steps = || (-REACH..=REACH).step_by(STEP);
        let spots = steps().flat_map(|x| steps().map(move |z| (x, z)));
        let best = spots
            .filter(|&(x, z)| fits(x, z))
            .min_by_key(|&(x, z)| x * x + z * z);
        let (dx, dz) = best.ok_or("附近没有水脉")?;
        let target = here.offset([dx as _, 0, dz as _]);
        let aim = glam::Vec3::new(dx as f32, 0.0, dz as f32);
        self.go(self.feet() + aim, &|_, c| {
            (c.x, c.z) == (target.x, target.z)
        })
    }
}
