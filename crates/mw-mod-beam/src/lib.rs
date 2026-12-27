//! 世界里的束线：认出离子源、管道、磁铁和终端，沿着方块追一遍，告诉宿主哪些终端收得到束。
//!
//! 追线规则：从离子源向相邻的束线方块出发，一直往前；只有弯转磁铁能拐弯；岔口上如果直走能绕
//! 回岔口就是储存环，其余出口各通一个终端。加速腔旁边两格内要有泵组和配电柜、磁铁旁边两格内要有
//! 配电柜，否则只当一截空管道。结果只看摆了什么方块，和推进快慢无关。
//! 束流怎么算见 `mw-beam`。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod site;
mod trace;

pub use site::{BeamSite, Cell};
pub use trace::{Status, Why, MAX_LENGTH};

/// 玩法包静态清单。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "beam",
    version: mw_runtime::SemVer::new(0, 1, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["beam"],
    domains: &[],
};
