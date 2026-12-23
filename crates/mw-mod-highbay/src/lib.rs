//! 立体仓库的接线模块：在世界里认出操作台、堆垛机和货架。
//!
//! - 存取规则归 `mw-high-bay`，这里只管哪台堆垛机归哪张操作台、哪些货架在它的巷道里；
//! - 堆垛机归最近的操作台，[`REACH`] 格以内才算，一张操作台只用一台；
//! - 巷道从堆垛机背后笔直伸出去 [`AISLE`] 格，两侧紧挨着、不高过 [`HEIGHT`] 层的货架归它；
//! - 货经 [`DeskIo`] 进出，电由宿主按 [`HighBaySite::demands`] 结算后用 [`HighBaySite::set_power`] 告知；
//! - 见过的方块写进存档，区块没载入时仓库照样运转。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod events;
mod save;
mod site;
mod view;

pub use mw_high_bay::{CraneAt, Spot, Stock};
pub use site::{DeskIo, HighBaySite, AISLE, CRANE_POWER, DESK_POWER, HEIGHT, REACH};
pub use view::{CraneView, Stall, WarehouseView};

/// 玩法包静态清单。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "highbay",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["highbay"],
    domains: &["workshop_highbay"],
};
