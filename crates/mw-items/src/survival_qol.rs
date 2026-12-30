//! 生存便利装备与背包升级纯规则收口：
//! 自动喂食选食与冷却规划、自动修补耗材/能量扣除、免死传送护符状态机、
//! 遗物箱一键回装规划与跨时代渐进机动阶梯。
//!
//! 所有规则均为确定性纯整数运算，不依赖时钟、图形或运行框架；
//! 单机与独立服务端共用同一套状态转移。

pub mod auto_feed;
pub mod auto_repair;
pub mod codec;
pub mod death_ward;
pub mod mobility_tier;
pub mod relic_rebind;
pub mod state;

pub use auto_feed::{
    food_efficiency_milli, plan_auto_feed, FeedCooldown, FeedPlan, FeedPolicy, FeedSource,
};
pub use auto_repair::{
    apply_auto_repair, plan_auto_repair, repair_armor_stack, ConsumableSource, RepairPlan,
    RepairPolicy, RepairSourceKind, RepairTier,
};
pub use codec::{decode_survival_gear, encode_survival_gear, STATE_MAGIC, STATE_VERSION};
pub use death_ward::{DeathWard, DeathWardState, WardPos, WardTrigger};
pub use mobility_tier::{mobility_for_era, MobilityEra, MobilityProfile};
pub use relic_rebind::{apply_relic_rebind, plan_relic_rebind, RebindReport, RelicItem, RelicSlot};
pub use state::{validate_survival_gear, GearCodecError, SurvivalGearState, SurvivalGearSwitches};
