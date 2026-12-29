//! 从 `village` 拆出：村民、流浪商人、饰毯驮兽规格常量与界面读取结构。

use mw_runtime::{ActorSpec, Residency};
pub use mw_village::{
    Member, Profession, Side, TradeError, TradeTier, INVITE_ITEM, PACK_BEAST_KIND, VILLAGER_KIND,
    WANDERING_TRADER_KIND,
};
use mw_village::{
    PACK_BEAST_HALF_WIDTH_MM, PACK_BEAST_HEIGHT_MM, PACK_BEAST_SPEED_MM_S, VILLAGER_HALF_WIDTH_MM,
    VILLAGER_HEIGHT_MM, VILLAGER_SPEED_MM_S, WANDERER_HALF_WIDTH_MM, WANDERER_HEIGHT_MM,
    WANDERER_SPEED_MM_S,
};

/// 缺村民贴图时画的方块。
pub(crate) const VILLAGER_TILE: &str = "base:planks";
/// 缺流浪商人贴图时画的方块。
pub(crate) const WANDERING_TILE: &str = "base:cloth_blue";
/// 缺饰毯驮兽贴图时画的方块。
pub(crate) const PACK_BEAST_TILE: &str = "base:cloth_orange";

pub(crate) const VILLAGER_SPEC: ActorSpec = ActorSpec {
    half_width_mm: VILLAGER_HALF_WIDTH_MM,
    height_mm: VILLAGER_HEIGHT_MM,
    speed_mm_s: VILLAGER_SPEED_MM_S as i32,
    residency: Residency::Persistent,
};
pub(crate) const WANDERING_SPEC: ActorSpec = ActorSpec {
    half_width_mm: WANDERER_HALF_WIDTH_MM,
    height_mm: WANDERER_HEIGHT_MM,
    speed_mm_s: WANDERER_SPEED_MM_S as i32,
    residency: Residency::Persistent,
};
pub(crate) const PACK_BEAST_SPEC: ActorSpec = ActorSpec {
    half_width_mm: PACK_BEAST_HALF_WIDTH_MM,
    height_mm: PACK_BEAST_HEIGHT_MM,
    speed_mm_s: PACK_BEAST_SPEED_MM_S as i32,
    residency: Residency::Persistent,
};

/// 交易窗口顶部的商人摘要信息。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraderSummary {
    /// 显示名（常驻村民姓名或空串代表流浪商人）。
    pub name: String,
    /// 常驻村民行当；流浪商人为 `None`。
    pub profession: Option<Profession>,
    /// 当前交易阶位（`1..=5`）。
    pub tier: TradeTier,
    /// 累计交易经验。
    pub xp: u32,
    /// 升级所需累计经验；大师或流浪商人为 `None`。
    pub next_xp: Option<u32>,
    /// 永久治愈折扣层数。
    pub cured_stacks: u8,
    /// 当前玩家是否激活村落英雄折扣。
    pub hero_active: bool,
    /// 是否为流浪商人。
    pub is_wandering: bool,
}

/// 交易窗口里的一行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferRow {
    /// 条目名。
    pub offer: String,
    /// 玩家卖还是买。
    pub side: Side,
    /// 物品显示名。
    pub item: String,
    /// 一手件数。
    pub count: u32,
    /// 这一手的工分。
    pub coins: u64,
    /// 现在能不能成交。
    pub ready: bool,
    /// 当前补货窗口已经没有余量。
    pub sold_out: bool,
    /// 条目解锁阶位（`1..=5`）。
    pub tier: u8,
    /// 当前补货窗口剩余手数。
    pub remaining: u32,
    /// 当前补货窗口总限购手数。
    pub daily_limit: u32,
    /// 买单相对基准价的千分比增减（负数折扣，正数涨价）。
    pub discount_permille: i32,
    /// 一键补料/批量快捷交易最多可执行的手数（不可交易为 0）。
    pub quick_lots: u32,
    /// 是否为可预测锚点货单。
    pub predictable: bool,
    /// 可选附属标签（探险图目标或铭文类别）。
    pub meta_tag: Option<String>,
}
