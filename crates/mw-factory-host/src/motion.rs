//! 一台机器此刻在转、停着还是停工，停工是为什么。画面和联机查询共用这一条规则，不影响生产。

use crate::FactoryState;
use mw_machine::{Diagnosis as D, SourceStall, Trend};
use mw_power::{TermStatus as T, Wait};
use mw_world::BlockPos;

/// 机器给人看的状态。编号写进联机协议。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Motion {
    /// 停着，没有什么要提醒的；或者那里没有机器。
    #[default]
    Idle = 0,
    /// 在生产或发电。
    Run = 1,
    /// 缺料或缺燃料。
    Starved = 2,
    /// 电或传动没给够。
    Unpowered = 3,
    /// 产物放不下，或罐里装着别的流体。
    Blocked = 4,
    /// 机器等级不够，或电压不对。
    WrongPower = 5,
    /// 被开关停机、缺配套、旁边太挤或冷热不稳。
    Halted = 6,
}

impl Motion {
    /// 全部状态，按协议编号排。
    pub const ALL: [Self; 7] = [
        Self::Idle,
        Self::Run,
        Self::Starved,
        Self::Unpowered,
        Self::Blocked,
        Self::WrongPower,
        Self::Halted,
    ];

    /// 从协议编号读回，不认识的编号为 `None`。
    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|m| *m as u8 == code)
    }
}

/// 正在做的这一批走到哪了，画面按它对动作节拍。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Beat {
    /// 做完的份额，0 到 65535。
    pub done: u16,
    /// 这一批要多久，单位 0.1 秒；0 表示手上没有在做的批。
    pub tenths: u16,
}

impl Beat {
    /// 由已走和全长的毫秒数算出。
    pub fn of(progress_ms: u64, duration_ms: u64) -> Self {
        if duration_ms == 0 {
            return Self::default();
        }
        let done = u128::from(progress_ms.min(duration_ms)) * u128::from(u16::MAX);
        Self {
            done: (done / u128::from(duration_ms)) as u16,
            tenths: (duration_ms / 100).clamp(1, u64::from(u16::MAX)) as u16,
        }
    }
}

/// 画面看到的一台机器。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sight {
    /// 在转、停着还是停工。
    pub motion: Motion,
    /// 手上那批走到哪了。
    pub beat: Beat,
    /// 手上在做的料的颜色（0xRRGGBB，和带上的货同一套）；0 表示没有。
    pub holds: u32,
}

impl FactoryState {
    /// `pos` 这台机器的状态和节拍。
    pub fn sight(&self, pos: BlockPos) -> Sight {
        Sight {
            motion: self.motion(pos),
            beat: self.beat(pos),
            holds: self.working_color(pos),
        }
    }

    /// 手上第一批的头一种料的颜色；没有为 0。
    pub fn working_color(&self, pos: BlockPos) -> u32 {
        let read = self.industry.shop.read_machine(pos, |m| m.working_input());
        let Some(item) = read.flatten() else {
            return 0;
        };
        crate::cargo_mark::item_color(&self.industry.items().get(mw_items::ItemId(item)).key)
    }

    /// 手上第一批的节拍；不是机器或没在做时全为 0。
    pub fn beat(&self, pos: BlockPos) -> Beat {
        let first = |m: &mw_machine::Machine| {
            use mw_machine::MachineView as _;
            let batches = m.batches();
            let batch = batches.first()?;
            Some(Beat::of(batch.progress_ms, batch.duration_ms))
        };
        let read = self.industry.shop.read_machine(pos, first);
        read.flatten().unwrap_or_default()
    }

    /// `pos` 这台机器、发电机或厂内设备的状态。
    pub fn motion(&self, pos: BlockPos) -> Motion {
        // 归厂房统一推进的设备只看厂房；它自己的机器状态那时一直是缺料，停工原因在厂房终端里看。
        if let Some(running) = self.plant_device_running(pos) {
            return if running { Motion::Run } else { Motion::Idle };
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
        let why = self.industry.shop.diagnose(pos);
        match why {
            Some(D::Running) => Motion::Run,
            Some(D::OutputBlocked(_) | D::FluidBlocked(_)) if self.only_extracts(pos) => {
                Motion::Idle
            }
            Some(D::OutputBlocked(_) | D::FluidBlocked(_) | D::TankOccupied(_)) => Motion::Blocked,
            Some(D::TierTooLow) => Motion::WrongPower,
            Some(D::NoPower(Wait::Status(T::Overvoltage | T::TierTooLow | T::TierConflict))) => {
                Motion::WrongPower
            }
            // 烧流体的发电机也是一台机器，没有配方可做，要看它发不发电。
            _ if self.drills.drilling(pos)
                || self.rig_module_runs(pos)
                || self.power_moves(pos) =>
            {
                Motion::Run
            }
            _ if self.out_of_fuel(pos) => Motion::Starved,
            _ if self.industry.generator_status(pos).is_some() => Motion::Idle,
            Some(D::NoPower(_)) => Motion::Unpowered,
            Some(D::Missing(_)) => Motion::Starved,
            // 没放料也没指定配方；没有配方可做的方块（管件、部件）不算。
            Some(D::NoRecipe) if !self.industry.shop.recipes_at(pos).is_empty() => Motion::Starved,
            Some(D::Switched | D::Unserved | D::Crowded | D::Unsteady) => Motion::Halted,
            _ => Motion::Idle,
        }
    }

    /// 只从世界里取东西、不吃料的机器（取水机一类）：装满了停下是常态，不提醒。
    fn only_extracts(&self, pos: BlockPos) -> bool {
        let recipes = self.industry.shop.recipes_at(pos);
        !recipes.is_empty()
            && recipes
                .iter()
                .all(|r| r.inputs.is_empty() && r.fluids.inputs.is_empty())
    }

    fn out_of_fuel(&self, pos: BlockPos) -> bool {
        let status = self.industry.generator_status(pos);
        status.is_some_and(|g| g.stall == Some(SourceStall::NoFuel))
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
