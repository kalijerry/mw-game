//! 大型发电设备的现状换算成机器窗口的状态与原因码。

use crate::machine_window::WindowState;
use mw_mod_powerplant::{PlantStatus, PowerPlantSite, Stall};
use mw_world::BlockPos;

/// 那里没有成形的发电设备为 `None`。停工原因排在“没有厂房”前面：先让它转起来，再谈限功率。
pub(crate) fn plant_reason(site: &PowerPlantSite, pos: BlockPos) -> Option<(WindowState, u8)> {
    Some(match (site.status(pos)?, site.shelter(pos)) {
        (PlantStatus::Idle(Some(why)), _) => (WindowState::Idle, stall_code(why)),
        (_, Some(false)) => (WindowState::Idle, 7),
        (PlantStatus::Running, _) => (WindowState::Running, 0),
        (PlantStatus::Idle(None), _) => (WindowState::Idle, 21),
    })
}

/// 大型发电设备停着的原因编码，见 `MachineWindow::reason`。
fn stall_code(why: Stall) -> u8 {
    match why {
        Stall::NoFuel => 11,
        Stall::PowerUnused => 12,
        Stall::NoWater => 13,
        Stall::NoSteam => 14,
        Stall::NoRotor => 15,
        Stall::SteamBlocked => 16,
        Stall::CondensateBlocked => 17,
        Stall::OutputBlocked => 18,
        Stall::TurnedOff => 19,
        Stall::NoCoolant => 20,
    }
}
