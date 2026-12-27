//! 发射场的接线模块：在世界里认出发射台、塔架、转运坞和发射控制台，配成一套。
//!
//! - 发射规则（转运、加注、倒计时、升空、回收）归 `mw-launch`，这里只管哪座台有哪些配套；
//! - 塔架、转运坞、控制台各归最近的发射台管，太远的不算；一座台要三样都有、控制台有电才开工；
//! - 火箭从转运坞进，推进剂从发射台进，回来的东西从转运坞出，都经 [`LaunchIo`]；
//! - 电由宿主按 [`LaunchSite::demands`] 结算后用 [`LaunchSite::set_power`] 告知；
//! - 见过的方块写进存档，区块没载入时照样飞。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod events;
mod save;
mod site;
mod view;

pub use mw_launch::{
    Cargo, Flight, Model, PadView, Phase, Stock, CLIMB_MS, COUNT_MS, LAND_MS, TICK_MS,
};
pub use site::{
    Blocks, LaunchIo, LaunchSite, DESK_REACH, DOCK_REACH, IDLE_POWER, LAUNCH_POWER, TOWER_REACH,
};
pub use view::{SiteStall, SiteView};

/// 玩法包静态清单。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "launch",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["launch"],
    domains: &["workshop_launch"],
};
