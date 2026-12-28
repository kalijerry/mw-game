//! 铁路的接线模块：在世界里认出轨道、车站、装卸设备和变电所，交给 `mw-railway`。
//!
//! - 线路、闭塞、编组、装卸和燃料的规则归 `mw-railway`，这里只把方块换成登记；
//! - 轨道底下垫着沙砾算铺了道砟，拆掉沙砾只能慢行；
//! - 货经 [`StationIo`] 进出，变电所的电由宿主按 [`RailSite::substations`] 结算后用
//!   [`RailSite::set_powered`] 告知；
//! - 见过的轨道和车站写进存档，区块没载入时车照样跑。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod events;
mod site;

pub use mw_railway::{
    Car, Cargo, Equipment, Loco, Rules, Stall, StationIo, StationView, TrainMark, Wagon, MAX_LINE,
    MAX_NEED, MAX_SLOT,
};
pub use site::{wagon_for, RailSite, Shed, KEYS, LOCOS, SUBSTATION_POWER, WAGONS};

/// 玩法包静态清单。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "rail",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["rail"],
    domains: &["workshop_rail"],
};
