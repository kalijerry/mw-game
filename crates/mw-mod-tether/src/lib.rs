//! 轨道升降机的接线模块：在世界里认出缆绳锚点，按游戏时间把缆段一段段放下来。
//!
//! - 缆段够不够结实、接没接到地面归 `mw-tether`，这里只管哪里有锚点、放到第几段；
//! - 锚点的类型在放下时按地点定好：挨着水是海上平台，够高是山顶，其余是平原货场；
//! - 缆段经 [`AnchorIo`] 从锚点的进货格里取，电由宿主按 [`TetherSite::demands`] 结算后
//!   用 [`TetherSite::set_power`] 告知；
//! - 通缆后装上爬升器（[`AnchorIo::take_climber`]），每取到一个货舱（[`Pod`]）跑一班：
//!   上行耗电，到顶经 [`AnchorIo::deliver`] 交给轨道站，再空车下来。轨道站归宿主；
//! - 装一座会车站（[`AnchorIo::take_station`]）多跑一台爬升器，最多 [`MAX_CLIMBERS`] 台，
//!   按固定班表发车，只在会车站交错；
//! - 加工舱到站做一批微重力加工，下行车把成品带回锚点出货格（[`AnchorIo::unload`]）；
//! - 舱段舱接成轨道船坞的转运仓（[`DOCK_SECTIONS`] 段）；接齐后能放探测器带星尘回来，
//!   再穿了导电芯就能把失重装配的整体大件吊下来；
//! - 穿上导电芯（[`AnchorIo::take_core`]）后爬升比激光照射省电，下行车制动的电抵掉上行车的一部分。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod climb;
mod events;
mod save;
mod site;
mod view;

pub use climb::{Down, Pod, MAX_CLIMBERS, MAX_STATIONS, POD_KG};
pub use mw_tether::Anchor;
pub use site::{
    AnchorIo, AnchorView, Ride, Scrapped, Stall, TetherSite, ANCHOR_POWER, DESIGN_KG, LOWER_MS,
};

/// 船坞转运仓要接几段舱段（暂定）。
pub const DOCK_SECTIONS: u8 = 4;

/// 玩法包静态清单。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "tether",
    version: mw_runtime::SemVer::new(0, 3, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["tether"],
    domains: &["workshop_tether"],
};
