//! 一台机器此刻在转、停着还是故障。画面和联机查询共用这一条规则，不影响生产。

use crate::FactoryState;
use mw_machine::{Diagnosis as D, Trend};
use mw_power::{TermStatus as T, Wait};
use mw_world::BlockPos;

/// 机器给人看的状态。编号写进联机协议。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Motion {
    /// 停着等料、等电，或者那里没有机器。
    #[default]
    Idle = 0,
    /// 在生产或发电。
    Run = 1,
    /// 产物堵住、等级不够或电压不对。
    Fault = 2,
}

impl Motion {
    /// 从协议编号读回，不认识的编号为 `None`。
    pub fn from_code(code: u8) -> Option<Self> {
        [Self::Idle, Self::Run, Self::Fault]
            .into_iter()
            .find(|m| *m as u8 == code)
    }
}

impl FactoryState {
    /// `pos` 这台机器、发电机或厂内设备的状态。
    pub fn motion(&self, pos: BlockPos) -> Motion {
        // 归厂房统一推进的设备只看厂房；它自己的机器状态那时一直是缺料。
        if self.plant_device_running(pos) == Some(true) {
            return Motion::Run;
        }
        if let Some(lifting) = self.seaport.motion(pos) {
            return if lifting { Motion::Run } else { Motion::Idle };
        }
        if let Some(busy) = self.launch.motion(pos) {
            return if busy { Motion::Run } else { Motion::Idle };
        }
        if let Some(busy) = self.computing_or_capturing(pos) {
            return if busy { Motion::Run } else { Motion::Idle };
        }
        match self.industry.shop.diagnose(pos) {
            Some(D::Running) => Motion::Run,
            Some(D::OutputBlocked(_) | D::FluidBlocked(_) | D::TankOccupied(_) | D::TierTooLow) => {
                Motion::Fault
            }
            Some(D::NoPower(Wait::Status(T::Overvoltage | T::TierTooLow | T::TierConflict))) => {
                Motion::Fault
            }
            // 烧流体的发电机也是一台机器，没有配方可做，要看它发不发电。
            _ if self.drills.drilling(pos)
                || self.rig_module_runs(pos)
                || self.power_moves(pos) =>
            {
                Motion::Run
            }
            _ => Motion::Idle,
        }
    }

    /// 量子柜和反物质的打靶机、转运台不走机器配方，单看它们自己；别的方块为 `None`。
    fn computing_or_capturing(&self, pos: BlockPos) -> Option<bool> {
        if let Some(r) = self.quantum_view(pos) {
            return Some(
                r.wait.is_none() && (r.runner.running.is_some() || r.runner.calibrating > 0),
            );
        }
        if let Some(dock) = self.antimatter.dock(pos) {
            return Some(dock.travel_millis > 0);
        }
        let target = self.antimatter.is_target(pos);
        target.then(|| self.beams.rate(pos).is_some_and(|rate| rate > 0))
    }

    /// 发电机在出力、储能柜在充放，或者变压器两边都接上了。
    fn power_moves(&self, pos: BlockPos) -> bool {
        if let Some(g) = self.industry.generator_status(pos) {
            // 风吹着叶片就转，不管有没有机器在用它的力。
            return g.output > 0 || self.wind_turns(pos);
        }
        match self.industry.storage_status(pos) {
            Some(s) => s.trend != Trend::Idle,
            None => self.industry.shop.factory.cables.is_joined(pos),
        }
    }

    fn wind_turns(&self, pos: BlockPos) -> bool {
        let factory = &self.industry.shop.factory;
        factory.power.is_turning(factory.plant.grid(), pos)
    }
}
