//! 大件运输的接线模块：在世界里认出路面、航标、发运场、就位座、胎架和吊机，交给 `mw-heavyhaul`。
//!
//! - 路线、车辆、吊装和预拼的规则归 `mw-heavyhaul`，这里只把方块换成登记；
//! - 每格路量两样：头顶空着几格，下面是不是悬空（悬空就按桥算承重）；
//! - 货经 [`YardIo`] 进出；见过的路和设备写进存档，区块没载入时件照样在路上。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod site;

pub use mw_heavyhaul::{
    Delivery, LiftRefusal, Limit, Run, Stall, YardIo, YardView, CARRIERS, CRADLE, JOBS, MAX_PARTS,
};
pub use site::{HaulSite, KEYS};

/// 玩法包静态清单。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "haul",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["haul"],
    domains: &["workshop_haul"],
};
