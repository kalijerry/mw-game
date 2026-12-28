//! 架空线路的接线模块：在世界里认出间隔、开关柜、变压器和三种塔，走出线路并计投运时间。
//!
//! - 怎么算一条线归 `mw-gridline`，这里只管哪里有什么、线通了多久；
//! - 输电本身是远程输电站：宿主按 [`GridlineSite::pairs`] 把投运的两端间隔配对，别的间隔解对；
//! - 见过的方块和线路写进存档，区块没载入时线照样送电。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod save;
mod site;
mod wires;

pub use mw_gridline::Fault;
pub use site::{GridlineSite, LineView, BLOCKS};
pub use wires::Wire;

/// 玩法包静态清单。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "gridline",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["gridline"],
    domains: &["workshop_gridline"],
};
