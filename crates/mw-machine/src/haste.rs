//! 外来加速、冷量降负荷和变流省电：开工时换算这一批的工时与功率。在制批次保持开工时的值，
//! 所以比例变化不用改进度，也不会让各台机器的完工时刻凑到一起。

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

    /// 单机电机带来的提速百分比，由接线结果决定。
    pub(crate) fn set_motor_boost(&mut self, pct: u32) {
        self.motor_pct = pct;
    }

    /// 当前单机电机提速百分比，0 表示没有电机在带它。
    pub fn motor_boost(&self) -> u32 {
        self.motor_pct
    }

    /// 调节回路给的（速度千分比，耗电千分比），(1000, 1000) 是不调节。速度 0 是联锁停机：
    /// 整台停住，在制批次保留进度。由宿主按调节器设定，不入档。
    pub fn set_regulation(&mut self, speed: u32, power: u32) {
        self.regulation = (speed, power);
    }

    /// 当前的调节系数。
    pub fn regulation(&self) -> (u32, u32) {
        self.regulation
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

    /// 按加速、冷量、行车和变流换算新批次的工时与功率，都向上取整。
    pub(crate) fn hastened(&self, mut mode: Mode) -> Mode {
        if self.saved_permille > 0 {
            let kept = u128::from(1000 - self.saved_permille);
            mode.power = (u128::from(mode.power) * kept).div_ceil(1000) as u64;
        }
        let (speed, power) = self.regulation;
        if power != 1000 {
            mode.power = (u128::from(mode.power) * u128::from(power)).div_ceil(1000) as u64;
        }
        // 联锁停机的机器开不了工，同样按原速算。
        if speed != 0 && speed != 1000 {
            let time = u128::from(mode.duration_ms) * 1000;
            mode.duration_ms = u64::try_from(time.div_ceil(u128::from(speed))).unwrap_or(u64::MAX);
        }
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
