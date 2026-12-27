//! 超重核素热线接进世界和电网：认方块、量转移管、取料出货、申请功率、存读档。
//!
//! 衰变和每一秒的规则在 `mw-decay`，这里只回答“这台此刻有没有电、有没有料、离别家多远”。
//! 四种设备都是没有配方的单格机器，料从进料口取，成品进出料口，管道和机械臂照常用。
//! 收没收到束流由宿主经 [`DecaySite::set_beams`] 告诉这里，本包不认识束线。
#![warn(missing_docs)]

mod ids;
mod power;
mod row;
mod save;
mod shared;
mod site;
mod tubes;

pub use ids::{HotIds, HOT_ITEMS, TARGET_ITEMS};
pub use mw_decay::{Kind, Nuclide, Run, Thickness};
pub use row::{demand, HotWait, HOT_POWER_TIER};
pub use shared::Milestones;
pub use site::{DecaySite, HotReading, COOLER, DEVICES, TUBES};

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "decay",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["decay"],
    domains: &["workshop_hot_line"],
};
