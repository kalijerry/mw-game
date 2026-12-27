//! 外来加速和冷量降负荷：开工时按比例缩短或拉长这一批的工时，功率不变。在制批次保持开工时的
//! 工时，所以比例变化不用改进度，也不会让各台机器的完工时刻凑到一起。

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

    /// 单机电机带来的提速百分比，由接线结果决定。
    pub(crate) fn set_motor_boost(&mut self, pct: u32) {
        self.motor_pct = pct;
    }

    /// 当前单机电机提速百分比，0 表示没有电机在带它。
    pub fn motor_boost(&self) -> u32 {
        self.motor_pct
    }

    /// 分到的冷量占需求的千分比，不要冷量的机器是 1000。只影响之后开工的批次；0 时整台停住，
    /// 在制批次保留进度。由宿主按冷量网络设定，不入档。
    pub fn set_cold(&mut self, permille: u16) {
        self.cold_permille = permille.min(1000);
    }

    /// 当前冷量千分比。
    pub fn cold(&self) -> u16 {
        self.cold_permille
    }

    /// 按加速和冷量换算新批次的工时，向上取整。
    pub(crate) fn hastened(&self, mode: Mode) -> Mode {
        // 冷量为 0 的机器开不了工，这里按满冷算，免得除零。
        let cold = match self.cold_permille {
            0 => 1000,
            permille => u128::from(permille),
        };
        let pct = self.haste_pct + self.motor_pct;
        if pct == 0 && cold == 1000 {
            return mode;
        }
        let duration_ms =
            (u128::from(mode.duration_ms) * 100 * 1000).div_ceil((100 + u128::from(pct)) * cold);
        Mode {
            duration_ms: u64::try_from(duration_ms).unwrap_or(u64::MAX),
            ..mode
        }
    }
}
