//! 数据中心的算力出口：认出汇聚交换机柜和服务器机柜，按正在跑的机柜数算出给库网多少算力。
//!
//! - 机柜跑不跑由厂房决定（料、电、冷却都在那边），这里只读结果；
//! - 机柜分型：调度机柜算力减半、订单调度路数多；
//! - 机柜要留过道、网线不能太长，摆得不好的只给一半算力；
//! - 同一间机房的几台交换机柜是一个来源，库网只计一次；
//! - 光互连机柜要用光纤接到交换机柜（距离和光口数有限），接上了才给多倍算力；
//! - 见过的方块写进存档，区块没载入时算力照样供着。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod model;
mod save;
mod site;

pub use model::{Model, AIR_CROWDED_SIDES, UNITS_PER_ACCEL};
pub use site::{
    DataSite, Halls, Source, Tally, CABLE_REACH, CROWDED_SIDES, FIBER_REACH, SCHED_WEIGHT,
    SLOT_RACKS, SWITCH_PORTS, UNITS_PER_LINKED, UNITS_PER_RACK, UNITS_PER_SCHED,
};

/// 玩法包静态清单。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "datacenter",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["datacenter"],
    domains: &["workshop_datacenter"],
};
