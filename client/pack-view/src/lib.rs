//! 客户端玩法包适配层，提供注册回调、准星信息与战斗快照。
//!
//! 游戏局负责决定挂载哪些包。这里从共享注册表取得内容，按已有顺序创建适配实例，
//! 不持有游戏局或图形资源，也不负责权威模拟。

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod combat_hud;
mod look_extra;
mod pack;
pub mod packs;

#[cfg(any(feature = "farm", feature = "husbandry", feature = "combat"))]
use mw_core::i18n;

pub use combat_hud::{CombatVictorySummary, EliteTargetView, TrialHudPhase};
pub use look_extra::LookLine;
pub use pack::{ActorTypeReg, GameplayPack};

#[cfg(feature = "husbandry")]
pub use mw_mod_husbandry::{
    host::actor_specs, HusbandrySnapshot, APIARY_SITES_ID, INDUSTRIAL_BLOCK,
    MANIFEST as HUSBANDRY_MANIFEST, WOOD_BLOCK,
};

/// 该种类是否是有地面行走参数的牲畜。
#[cfg(feature = "husbandry")]
pub fn is_walker(kind: &str) -> bool {
    mw_mod_husbandry::host::walker(kind).is_some()
}

/// 客户端可以发起收蜂请求的野生蜂巢。
#[cfg(feature = "husbandry")]
pub fn is_wild_hive(block: &str) -> bool {
    mw_mod_husbandry::wild_hive_species(block).is_some()
}

#[cfg(feature = "husbandry")]
pub use packs::husbandry_data::display_name as animal_name;

#[cfg(feature = "farm")]
pub use packs::farm_ops::format_look as farm_lines;
