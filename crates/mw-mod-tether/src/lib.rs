//! 轨道升降机的接线模块：在世界里认出缆绳锚点，按游戏时间把缆段一段段放下来。
//!
//! - 缆段够不够结实、接没接到地面归 `mw-tether`，这里只管哪里有锚点、放到第几段；
//! - 锚点的类型在放下时按地点定好：挨着水是海上平台，够高是山顶，其余是平原货场；
//! - 缆段经 [`AnchorIo`] 从锚点的进货格里取，电由宿主按 [`TetherSite::demands`] 结算后
//!   用 [`TetherSite::set_power`] 告知；
//! - 爬升器和运货还没接：要等轨道站。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod save;
mod site;

pub use mw_tether::Anchor;
pub use site::{AnchorIo, AnchorView, Stall, TetherSite, ANCHOR_POWER, DESIGN_KG, LOWER_MS};

/// 玩法包静态清单。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "tether",
    version: mw_runtime::SemVer::new(0, 1, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["tether"],
    domains: &["workshop_tether"],
};
