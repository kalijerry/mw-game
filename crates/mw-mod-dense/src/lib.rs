//! 分级压机和约束烧结炉接进世界和电网：数旁边的去应力炉、磁敏设备和屏蔽板，按游戏整秒推进。
//!
//! 规则在 `mw_endgame::dense_works`，这里管投料、出料、供电和存档。两台都是没有配方的单格机器，
//! 料从进料口取，成品、裂坯收回的粉和用过的粉套进出料口；出料口放不下就停机等搬走。
//! 冷却水和超导磁体够不够冷由宿主经 [`DenseSite::set_cooling`] 告诉这里，本包不认识冷量管网。
#![warn(missing_docs)]

mod ids;
mod layout;
mod power;
mod reading;
mod row;
mod save;
mod shared;
mod site;
mod step;

pub use ids::{DenseIds, HOT_SLEEVE, SLEEVE};
pub use layout::SENSITIVE;
pub use mw_endgame::dense_works::{
    Aim, Family, Material, Pace, Press, PressPlan, PressRig, Sinter, SinterRig, Verdict, MATERIALS,
};
pub use reading::{DenseReading, FurnaceReading, PressReading};
pub use row::{PressSet, Wait};
pub use shared::DenseDone;
pub use site::{DenseSite, FURNACE, FURNACE_POWER, OVEN, POWER_TIER, PRESS, PRESS_POWER, SHIELD};

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "dense",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["dense"],
    domains: &["workshop_dense_works"],
};
