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

    /// 这台镀槽的行车排程；`None` 表示它不是挂具线上的机器。
    pub fn rack(&self) -> Option<Result<mw_plating::Rack, mw_plating::Fault>> {
        self.rack
    }

    /// 按漂洗级数换算新批次用的水和排的废水。
    pub(crate) fn racked_fluids(&self, fluids: &crate::FluidIo) -> crate::FluidIo {
        let mut out = fluids.clone();
        if let Some(Ok(rack)) = self.rack {
            for (_, amount) in out.inputs.iter_mut().chain(out.outputs.iter_mut()) {
                *amount = rack.water(*amount);
            }
        }
        out
    }

    /// 按加速、冷量和行车换算新批次的工时，向上取整。
    pub(crate) fn hastened(&self, mode: Mode) -> Mode {
        // 冷量为 0 的机器开不了工，这里按满冷算，免得除零。
        let cold = match self.cold_permille {
            0 => 1000,
            permille => u128::from(permille),
        };
        let pct = self.haste_pct + self.motor_pct;
        let travel = match self.rack {
            Some(Ok(rack)) => rack.travel_ms,
            _ => 0,
        };
        if pct == 0 && cold == 1000 && travel == 0 {
            return mode;
        }
        let duration_ms =
            (u128::from(mode.duration_ms) * 100 * 1000).div_ceil((100 + u128::from(pct)) * cold);
        // 行车没走完，镀槽只能空等。
        let duration_ms = duration_ms.max(u128::from(travel));
        Mode {
            duration_ms: u64::try_from(duration_ms).unwrap_or(u64::MAX),
            ..mode
        }
    }
}
