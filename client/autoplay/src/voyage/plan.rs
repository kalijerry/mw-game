//! 远外域航行与采矿任务状态机。

use super::{FAR_ORE_TUNGSTEN, FAR_ORE_URANIUM, FAR_ROUND_TRIP_FUEL};
use mw_world::BlockPos;

/// 远外域航行与采矿流程阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoyagePhase {
    /// 准备远行舱全部部件。
    PrepareParts,
    /// 摆放发射坪、控制台、燃料罐、舱体与舱鼻。
    BuildCapsule,
    /// 按焦炭优先规则装载往返燃料。
    LoadFuel,
    /// 交互控制台起航至 `base:far`。
    LaunchToFar,
    /// 在远外域采集钨矿（`ore_tungsten`）与铀矿（`ore_uranium`）。
    MineFarOres,
    /// 在远外域搭建钻机与货运发射台。
    BuildCargoPort,
    /// 带着矿石返回主世界。
    ReturnHome,
    /// 已核对玩家在主世界持有足够矿石。
    Done,
}

/// 远外域往返与采矿任务计划。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoyagePlan {
    /// 当前阶段。
    pub phase: VoyagePhase,
    /// 主世界远行舱控制台坐标。
    pub console: BlockPos,
    /// 所需钨矿数量。
    pub need_tungsten: u32,
    /// 已获得钨矿数量。
    pub got_tungsten: u32,
    /// 所需铀矿数量。
    pub need_uranium: u32,
    /// 已获得铀矿数量。
    pub got_uranium: u32,
    /// 本次从主世界起航时备下的燃料份数。远外域续跑时为零。
    pub loaded_fuel: u64,
}

impl VoyagePlan {
    /// 创建前往 `base:far` 的默认采钨/铀计划。
    pub const fn new(console: BlockPos, need_tungsten: u32, need_uranium: u32) -> Self {
        Self {
            phase: VoyagePhase::PrepareParts,
            console,
            need_tungsten,
            got_tungsten: 0,
            need_uranium,
            got_uranium: 0,
            loaded_fuel: 0,
        }
    }

    /// 标记远行舱部件备齐。
    pub fn mark_parts_ready(&mut self) {
        if self.phase == VoyagePhase::PrepareParts {
            self.phase = VoyagePhase::BuildCapsule;
        }
    }

    /// 标记远行舱搭建完毕。
    pub fn mark_capsule_built(&mut self) {
        if self.phase == VoyagePhase::BuildCapsule {
            self.phase = VoyagePhase::LoadFuel;
        }
    }

    /// 装入燃料，达到往返门槛后进入待起航阶段。
    pub fn load_fuel(&mut self, units: u64) -> bool {
        self.loaded_fuel = self.loaded_fuel.saturating_add(units);
        if self.phase == VoyagePhase::LoadFuel && self.loaded_fuel >= FAR_ROUND_TRIP_FUEL {
            self.phase = VoyagePhase::LaunchToFar;
            return true;
        }
        false
    }

    /// 确认抵达远外域。
    pub fn mark_arrived_far(&mut self) {
        if self.phase == VoyagePhase::LaunchToFar {
            self.phase = VoyagePhase::MineFarOres;
        }
    }

    /// 记录在远外域采集到的钨矿与铀矿数量；达标后推进至货运发射台搭建阶段。
    pub fn record_ores(&mut self, tungsten: u32, uranium: u32) -> bool {
        self.got_tungsten = self.got_tungsten.saturating_add(tungsten);
        self.got_uranium = self.got_uranium.saturating_add(uranium);
        if self.phase == VoyagePhase::MineFarOres
            && self.got_tungsten >= self.need_tungsten
            && self.got_uranium >= self.need_uranium
        {
            self.phase = VoyagePhase::BuildCargoPort;
            return true;
        }
        false
    }

    /// 标记货运发射台搭建完毕，进入返航阶段。
    pub fn mark_cargo_port_built(&mut self) {
        if self.phase == VoyagePhase::BuildCargoPort {
            self.phase = VoyagePhase::ReturnHome;
        }
    }

    /// 矿石已采足，选择随身携带返航。
    pub(super) fn prepare_backpack_return(&mut self) {
        if self.phase == VoyagePhase::BuildCargoPort {
            self.phase = VoyagePhase::ReturnHome;
        }
    }

    /// 确认已经回到主世界并核对矿量。
    pub fn mark_returned_home(&mut self) {
        if self.phase == VoyagePhase::ReturnHome {
            self.phase = VoyagePhase::Done;
        }
    }

    /// 返回当前仍缺的钨矿/铀矿清单。
    pub fn missing_ores(&self) -> Vec<(&'static str, u32)> {
        let mut out = Vec::new();
        if self.got_tungsten < self.need_tungsten {
            out.push((FAR_ORE_TUNGSTEN, self.need_tungsten - self.got_tungsten));
        }
        if self.got_uranium < self.need_uranium {
            out.push((FAR_ORE_URANIUM, self.need_uranium - self.got_uranium));
        }
        out
    }
}
