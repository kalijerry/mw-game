//! 村庄经济的规则：13 行当与五级阶位、可预测货单、每日两次补货、动态折扣与流浪商人。
//!
//! 本包只算账：不认识方块、背包、生物和窗口。工分记在 [`VillageState`] 里。
//! 宿主先用 [`VillageState::quote_at`] 得到一笔交易要收什么、给什么、工分与经验怎么变，
//! 确认背包和余额都够之后一起落账，再调用 [`VillageState::try_commit`]。
//! 时间只用游戏日与补货槽位，同样的输入得到同样的结果。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod ledger;
mod offer;
pub mod pricing;
mod resident;
mod state;
pub mod village_layout;
pub mod village_life_codec;
pub mod village_styles;
pub mod villager_life;
mod walk;
pub mod wandering;

pub use ledger::{Ledger, Quote, TradeError};
pub use offer::{
    CatalogError, Gate, Offer, OfferBook, Side, OFFERS_JSON, OPTIONAL_OFFERS_JSON,
    POOL_PICKS_PER_TIER, WANDERING_OFFERS_JSON,
};
pub use pricing::{
    buy_discount_permille, buy_unit_price, day_window, next_demand, sell_price, HeroBuff, PriceCtx,
    MAX_CURED_STACKS, MAX_DEMAND, MAX_HERO_LEVEL, MIN_DEMAND, MIN_PRICE_PERMILLE, RESTOCKS_PER_DAY,
};
pub use resident::{Post, Profession, Resident, TradeTier};
pub use state::{Member, VillageState, DOMAIN};
pub use walk::{
    walk_villager, Walker, VILLAGER_HALF_WIDTH_MM, VILLAGER_HEIGHT_MM, VILLAGER_ROAM_MM,
    VILLAGER_SPEED_MM_S, VILLAGER_STEP_MS,
};
pub use wandering::{
    follow_step, plan_spawn, SpawnPlan, WanderingState, WanderingVisit, BLANKET_COLORS,
    LEASH_MAX_MM, PACK_BEAST_HALF_WIDTH_MM, PACK_BEAST_HEIGHT_MM, PACK_BEAST_KIND,
    PACK_BEAST_SPEED_MM_S, WANDERER_HALF_WIDTH_MM, WANDERER_HEIGHT_MM, WANDERER_INTERVAL_DAYS,
    WANDERER_SPEED_MM_S, WANDERER_STAY_DAYS, WANDERING_TRADER_KIND,
};

/// 村民的生物种类名。单机与服务端登记同一个。
pub const VILLAGER_KIND: &str = "base:villager";
/// 邀请村民住下的物品。
pub const INVITE_ITEM: &str = "village_invite";

/// 按背包里的金属判断玩家走到了哪个时代（游戏里还没有时代记录）。
pub fn era_of(has: impl Fn(&str) -> bool) -> u8 {
    let any = |keys: &[&str]| keys.iter().any(|k| has(k));
    if any(&["iron_ingot", "iron_pick", "iron_axe", "iron_shovel"]) {
        2
    } else if any(&["bronze_pick", "bronze_axe", "bronze_shovel", "copper_ingot"]) {
        1
    } else {
        0
    }
}

#[cfg(test)]
mod pricing_tests;
#[cfg(test)]
mod wandering_tests;
