//! 神经机架的算力出口：认出世界里的汇聚交换机柜和神经机架，按布局规则给库网算力。
//!
//! - 机架跑不跑由厂房决定（处理器、营养液、废液和电都在那边），这里经 [`Halls`] 只读结果；
//! - 数据链路和供养回路怎么算见 `mw-bioprocess`；
//! - 见过的方块写进存档，区块没载入时算力照样供着。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod save;
mod site;

pub use mw_bioprocess::Tally;
pub use site::{Halls, NeuralSite, Source};

/// 玩法包静态清单。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "bioprocess",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["bioprocess"],
    domains: &["workshop_bioprocess"],
};
