//! 机器窗口里的阀：汽轮机和池式大堆芯的进汽阀，以及泄压阀的手动开关。
//!
//! 两者共用一条窗口设置（`mw_mod_factory::valve_item`）和一组读数（现值、默认值、上限）。
//! 开关型阀门上限记 1：现值 1 开、0 关；默认值 1 表示正由信号控制，手动按不动。

use crate::{FactoryState, NIGHT_IDLE, NO_SEA_IDLE, NO_SURFACE_IDLE};
use mw_machine::{Factory, WorldInput};
use mw_mod_powerplant::{Kind, PowerPlantSite};
use mw_world::BlockPos;

/// 窗口要显示的阀门读数；那里没有阀为 `None`。
pub(crate) fn range(
    site: &PowerPlantSite,
    factory: &Factory,
    pos: BlockPos,
) -> Option<(u64, u64, u64)> {
    if let Some((open, signalled)) = factory.valve_state(pos) {
        return Some((u64::from(open), u64::from(signalled), 1));
    }
    (site.kind_at(pos) != Some(Kind::Fission))
        .then(|| site.valve_range(pos))
        .flatten()
}

/// 这一格能不能接受设置 `value`，不改状态。
pub(crate) fn fits(site: &PowerPlantSite, factory: &Factory, pos: BlockPos, value: u64) -> bool {
    if let Some((_, signalled)) = factory.valve_state(pos) {
        return !signalled && value <= 1;
    }
    matches!(
        site.kind_at(pos),
        Some(Kind::Turbine | Kind::Pool | Kind::GrandTurbine | Kind::Fission)
    )
}

/// 落实设置；那里没有阀、或泄压阀正由信号控制时返回 `false`。
pub(crate) fn set(site: &PowerPlantSite, factory: &mut Factory, pos: BlockPos, value: u64) -> bool {
    match factory.valve_state(pos) {
        Some((_, true)) => false,
        Some(_) => factory.set_valve_open(pos, value != 0).is_some(),
        None => site.set_valve(pos, value),
    }
}

impl FactoryState {
    /// 停机原因里的“开关件停机”（6）。手动关着的泄压阀不算停机故障，阀门按钮上已经写明。
    /// 缺水面、缺日光在机器里同样算停机，这里分开报。
    pub(crate) fn switched(&self, pos: BlockPos) -> u8 {
        let factory = &self.industry.shop.factory;
        let lacking = factory.machines.machine_at(pos).and_then(|id| {
            let machine = factory.plant.machine(id);
            machine.world_input().filter(|_| machine.is_world_blocked())
        });
        match lacking {
            Some(WorldInput::WaterSurface) => return NO_SURFACE_IDLE,
            Some(WorldInput::Daylight) => return NIGHT_IDLE,
            Some(WorldInput::Sea) => return NO_SEA_IDLE,
            None => {}
        }
        match self.industry.shop.factory.valve_state(pos) {
            Some((_, false)) => 0,
            _ => 6,
        }
    }
}
