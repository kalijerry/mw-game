//! 整城竣工通关判定：两张基础工程单 + 货梯工程单 + 持续服务稳定周期达成后仅触发一次。

use crate::service::STABLE_SERVICE_CYCLES;

/// 判定通关所需的全部输入条件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VictoryInputs {
    /// 基础工程单 1（主路复明）已完成并确认亮灯。
    pub lighting_done: bool,
    /// 基础工程单 2（排水复通）已完成且检修道开通。
    pub drainage_done: bool,
    /// 第二基地中转/货梯工程单已完成。
    pub lift_done: bool,
    /// 持续服务达成的连续稳定周期数。
    pub stable_service_cycles: u32,
}

/// 整城竣工通关状态（永久保留，读档不丢失，只触发一次）。
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct VictoryState {
    achieved: bool,
    achieved_at_ms: Option<u64>,
    stable_cycles: u32,
}

impl VictoryState {
    /// 创建未通关状态。
    pub fn new() -> Self {
        Self::default()
    }

    /// 检查是否达成竣工通关；仅在首次达成时返回 `true`。
    pub fn check(&mut self, inputs: VictoryInputs, now_ms: u64) -> bool {
        self.stable_cycles = inputs.stable_service_cycles;
        if self.achieved {
            return false;
        }
        if inputs.lighting_done
            && inputs.drainage_done
            && inputs.lift_done
            && inputs.stable_service_cycles >= STABLE_SERVICE_CYCLES
        {
            self.achieved = true;
            self.achieved_at_ms = Some(now_ms);
            return true;
        }
        false
    }

    /// 是否已达成整城竣工通关。
    pub fn achieved(&self) -> bool {
        self.achieved
    }

    /// 首次达成通关的游戏毫秒时刻。
    pub fn achieved_at_ms(&self) -> Option<u64> {
        self.achieved_at_ms
    }

    /// 最近记录的连续稳定服务周期数。
    pub fn stable_cycles(&self) -> u32 {
        self.stable_cycles
    }

    /// 读档还原并校验不变量。
    pub fn restore(
        achieved: bool,
        achieved_at_ms: Option<u64>,
        stable_cycles: u32,
    ) -> Result<Self, &'static str> {
        if achieved != achieved_at_ms.is_some() {
            return Err("竣工通关时刻与状态不一致");
        }
        Ok(Self {
            achieved,
            achieved_at_ms,
            stable_cycles,
        })
    }
}
