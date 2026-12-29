//! 定价、供需调价、治愈/村落英雄折扣与每日两次补货窗口（纯整数运算，无浮点误差与溢出）。

use serde::{Deserialize, Serialize};

/// 每个游戏日的补货窗口数（早、午两次）。
pub const RESTOCKS_PER_DAY: u8 = 2;
/// 供需偏移下限（最低 -2，对应 -20% 降价）。
pub const MIN_DEMAND: i32 = -2;
/// 供需偏移上限（最高 +4，对应 +40% 涨价）。
pub const MAX_DEMAND: i32 = 4;
/// 治愈受感染村民可叠加的最高层数。
pub const MAX_CURED_STACKS: u8 = 5;
/// 村落英雄折扣最高等级。
pub const MAX_HERO_LEVEL: u8 = 5;
/// 买价折扣后的最低比例（千分比），防止价格归零或出现极端折价。
pub const MIN_PRICE_PERMILLE: i32 = 250;
/// 买价涨价的最高比例（千分比）。
pub const MAX_PRICE_PERMILLE: i32 = 2_000;

/// 某条买单的调价输入。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PriceCtx {
    /// 供需热度（[`MIN_DEMAND`]..=[`MAX_DEMAND`]）。
    pub demand: i32,
    /// 该村民被治愈的次数（`0..=`[`MAX_CURED_STACKS`]）。
    pub cured_stacks: u8,
    /// 当前玩家激活的村落英雄等级（`0..=`[`MAX_HERO_LEVEL`]）。
    pub hero_level: u8,
}

/// 玩家的村落英雄限时增益。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeroBuff {
    /// 等级（`1..=`[`MAX_HERO_LEVEL`]）。
    pub level: u8,
    /// 到期游戏时刻（毫秒）。
    pub until_ms: u64,
}

impl HeroBuff {
    /// `now_ms` 时刻有效等级；过期返回 0。
    pub const fn active_level(&self, now_ms: u64) -> u8 {
        if now_ms < self.until_ms {
            if self.level > MAX_HERO_LEVEL {
                MAX_HERO_LEVEL
            } else {
                self.level
            }
        } else {
            0
        }
    }
}

/// 将游戏时刻 `sim_ms` 换算为 `(游戏日, 补货槽位)`；槽位固定 `0`（上半日）或 `1`（下半日）。
pub const fn day_window(sim_ms: u64, day_ms: u64) -> (u64, u8) {
    let safe_day = if day_ms < 2 { 2 } else { day_ms };
    let day = sim_ms / safe_day;
    let phase = sim_ms % safe_day;
    let slot = if phase >= safe_day / 2 { 1 } else { 0 };
    (day, slot)
}

/// 第 `lot` 手（从 0 数）的收购价：卖得越多越低，最低为原价一半（向上取整）且至少 1。
pub fn sell_price(base: u32, lot: u32, limit: u32) -> u64 {
    let base_u = u64::from(base.max(1));
    let spread = base_u / 2;
    let denom = u128::from(limit.saturating_sub(1).max(1));
    let drop = (u128::from(spread) * u128::from(lot) / denom) as u64;
    base_u.saturating_sub(drop.min(spread)).max(1)
}

/// 计算买单相对原价的千分比增减（负数表示折扣，正数表示涨价）。
///
/// 实际成交系数会被钳制在 `[MIN_PRICE_PERMILLE, MAX_PRICE_PERMILLE]` 内。
pub const fn buy_discount_permille(ctx: PriceCtx) -> i32 {
    let demand = if ctx.demand < MIN_DEMAND {
        MIN_DEMAND
    } else if ctx.demand > MAX_DEMAND {
        MAX_DEMAND
    } else {
        ctx.demand
    };
    let demand_delta = demand * 100;
    let cured = if ctx.cured_stacks > MAX_CURED_STACKS {
        MAX_CURED_STACKS
    } else {
        ctx.cured_stacks
    };
    // 首次治愈永久减免 20%，其后每次额外 -10%，上限 -50%。
    let cured_delta = if cured == 0 {
        0
    } else {
        let off = 200 + (cured as i32 - 1) * 100;
        if off > 500 {
            -500
        } else {
            -off
        }
    };
    let hero = if ctx.hero_level > MAX_HERO_LEVEL {
        MAX_HERO_LEVEL
    } else {
        ctx.hero_level
    };
    let hero_delta = -(hero as i32) * 100;
    let total = demand_delta + cured_delta + hero_delta;
    let min_delta = MIN_PRICE_PERMILLE - 1_000;
    let max_delta = MAX_PRICE_PERMILLE - 1_000;
    if total < min_delta {
        min_delta
    } else if total > max_delta {
        max_delta
    } else {
        total
    }
}

/// 计算买单单手最终工分价格（使用 `i128` 防止溢出，保证下限 ≥ 1）。
pub fn buy_unit_price(base: u32, ctx: PriceCtx) -> u64 {
    let mult = (1_000_i128 + i128::from(buy_discount_permille(ctx))).clamp(
        i128::from(MIN_PRICE_PERMILLE),
        i128::from(MAX_PRICE_PERMILLE),
    );
    let raw = (i128::from(base.max(1)) * mult + 500) / 1_000;
    raw.max(1) as u64
}

/// 补货切换窗口时更新该条目的供需热度：售罄涨 1，零成交降 1，其余不变并钳制范围。
pub const fn next_demand(current: i32, traded: u32, limit: u32) -> i32 {
    let next = if limit > 0 && traded >= limit {
        current + 1
    } else if traded == 0 {
        current - 1
    } else {
        current
    };
    if next < MIN_DEMAND {
        MIN_DEMAND
    } else if next > MAX_DEMAND {
        MAX_DEMAND
    } else {
        next
    }
}

/// 确定性整数哈希（用于可预测货单池筛选与流浪商人选品，不依赖墙钟与外部随机源）。
pub const fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}
