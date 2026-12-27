//! 外来加速：开工时按百分比缩短这一批的工时，功率不变。在制批次保持开工时的工时，
//! 所以开始和结束加速都不用改进度，也不会让各台机器的完工时刻凑到一起。

use crate::{Machine, Mode};

impl Machine {
    /// 加速百分比，0 表示不加速。只影响之后开工的批次；由宿主按自己的状态设定，不入档。
    pub fn set_haste(&mut self, pct: u32) {
        self.haste_pct = pct;
    }

    /// 当前加速百分比。
    pub fn haste(&self) -> u32 {
        self.haste_pct
    }

    /// 耗电千分比，1000 是标称。由变流柜的摆放决定，不入档，只影响之后开工的批次。
    pub fn set_demand_permille(&mut self, permille: u32) {
        self.saved_permille = 1000 - permille.min(1000);
    }

    /// 当前耗电千分比。
    pub fn demand_permille(&self) -> u32 {
        1000 - self.saved_permille
    }

    /// 按加速和变流换算新批次的工时与功率，都向上取整。
    pub(crate) fn hastened(&self, mut mode: Mode) -> Mode {
        if self.saved_permille > 0 {
            let kept = u128::from(1000 - self.saved_permille);
            mode.power = (u128::from(mode.power) * kept).div_ceil(1000) as u64;
        }
        if self.haste_pct == 0 {
            return mode;
        }
        let duration_ms =
            (u128::from(mode.duration_ms) * 100).div_ceil(100 + u128::from(self.haste_pct)) as u64;
        Mode {
            duration_ms,
            ..mode
        }
    }
}
