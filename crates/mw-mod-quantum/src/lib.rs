//! 量子机接进世界和电网：认控制柜和下面那座塔，数芯片、控制线和氦三，按游戏整秒推进作业。
//!
//! 规则在 `mw-quantum`，这里只回答“塔搭成什么样、旁边吵不吵、有没有电和题带”。控制柜是没有配方的
//! 单格机器：芯片、控制线和氦三放在进料口里算装上，不消耗；题带从同一个口取，配比卡进出料口。
//! 冷却水分到多少由宿主经 [`QuantumSite::set_cooling`] 告诉这里，本包不认识冷量管网。
//! 路线题和排产题的成果是一段有效时间，课题题的成果是算力点，都由宿主取去用。
#![warn(missing_docs)]

mod ids;
mod power;
mod save;
mod shared;
mod site;
mod tower;

pub use ids::{QuantumIds, CARDS_PER_JOB, INSTALLED, RATIO_CARD, TAPE};
pub use mw_quantum::{plan, Block, Distance, Machine, Plan, Rig, Runner, State, Task};
pub use shared::{QuantumDone, EFFECT_CAP_MS, EFFECT_MS, TOPIC_POINTS};
pub use site::{QuantumReading, QuantumSite, CABINETS, MOUNT, POWER, POWER_TIER, SHIELD, STAGE};

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "quantum",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["quantum"],
    domains: &["workshop_quantum"],
};
