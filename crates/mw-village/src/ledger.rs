//! 每位村民的补货窗口成交账、供需热度与报价（先校验、后落账，杜绝负库存与溢出）。

use crate::pricing::{buy_discount_permille, buy_unit_price, next_demand, sell_price, PriceCtx};
use crate::{OfferBook, Side};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 一笔算好但还没落账的交易。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quote {
    /// 条目名。
    pub offer: String,
    /// 方向。
    pub side: Side,
    /// 物品名。
    pub item: String,
    /// 过手的总件数。
    pub items: u32,
    /// 总工分：卖货时是玩家收入，买货时是玩家支出。
    pub coins: u64,
    /// 成交给予村民的交易经验。
    pub xp: u32,
    /// 买单相对基准价的千分比增减（负数折扣，正数涨价）；卖单恒为 0。
    pub discount_permille: i32,
    lots: u32,
    day: u64,
    slot: u8,
}

impl Quote {
    /// 本次报价的手数。
    pub const fn lots(&self) -> u32 {
        self.lots
    }

    /// 报价所属游戏日。
    pub const fn day(&self) -> u64 {
        self.day
    }

    /// 报价所属补货槽位（`0` 或 `1`）。
    pub const fn slot(&self) -> u8 {
        self.slot
    }
}

/// 交易被拒绝的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TradeError {
    /// 没有这条交易，或数量为零。
    Unknown,
    /// 还没到开放的时代。
    Locked,
    /// 村民阶位未达到要求。
    TierLocked {
        /// 所需阶位（`1..=5`）。
        need: u8,
    },
    /// 工分不够。
    Poor {
        /// 这一笔要多少工分。
        need: u64,
    },
    /// 本窗口剩下的手数不够。
    SoldOut {
        /// 当前补货窗口还能成交的手数。
        left: u32,
    },
    /// 数量或工分超出安全整数范围。
    Overflow,
}

/// 一位村民的补货窗口成交记录与供需热度。每个游戏日两次窗口（早 0 / 午 1）只进不退。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ledger {
    day: u64,
    #[serde(default)]
    restock_slot: u8,
    #[serde(default)]
    restocks_today: u8,
    traded: BTreeMap<String, u32>,
    #[serde(default)]
    demand: BTreeMap<String, i32>,
}

impl Ledger {
    fn is_newer(&self, day: u64, slot: u8) -> bool {
        let clamped_slot = slot.min(1);
        day > self.day || (day == self.day && clamped_slot > self.restock_slot)
    }

    /// 某条目在 `(day, slot=0)` 的已成交手数。
    pub fn traded(&self, offer: &str, day: u64) -> u32 {
        self.traded_at(offer, day, 0)
    }

    /// 某条目在 `(day, slot)` 窗口已成交的手数；遇到更新的窗口返回 0（模拟补货）。
    pub fn traded_at(&self, offer: &str, day: u64, slot: u8) -> u32 {
        if self.is_newer(day, slot) {
            0
        } else {
            self.traded.get(offer).copied().unwrap_or(0)
        }
    }

    /// 当前窗口某条目的供需热度（`-2..=4`）。
    pub fn demand_of(&self, offer: &str) -> i32 {
        self.demand.get(offer).copied().unwrap_or(0)
    }

    fn is_untouched(&self) -> bool {
        self.day == 0 && self.restock_slot == 0 && self.traded.is_empty() && self.demand.is_empty()
    }

    /// 若 `(day, slot)` 严格新于当前窗口，则在预览供需时计算单步热度变化。
    fn preview_demand(&self, offer: &str, limit: u32, day: u64, slot: u8) -> i32 {
        let cur = self.demand_of(offer);
        if !self.is_newer(day, slot) {
            return cur;
        }
        if self.is_untouched() || (self.traded.is_empty() && day > self.day.saturating_add(1)) {
            return 0;
        }
        let prev = self.traded.get(offer).copied().unwrap_or(0);
        next_demand(cur, prev, limit)
    }

    /// 推进到新补货窗口（仅向前推进，防止倒调时钟无限刷货）。
    pub fn advance_window(&mut self, book: &OfferBook, day: u64, slot: u8) {
        let clamped_slot = slot.min(1);
        if !self.is_newer(day, clamped_slot) {
            return;
        }
        if self.is_untouched() {
            self.day = day;
            self.restock_slot = clamped_slot;
            return;
        }
        for offer in book.all() {
            let prev = self.traded.get(&offer.id).copied().unwrap_or(0);
            let cur = self.demand_of(&offer.id);
            let updated = if self.traded.is_empty() && day > self.day.saturating_add(1) {
                0
            } else {
                next_demand(cur, prev, offer.daily_limit)
            };
            if updated == 0 {
                self.demand.remove(&offer.id);
            } else {
                self.demand.insert(offer.id.clone(), updated);
            }
        }
        if day > self.day {
            self.restocks_today = 0;
        } else {
            self.restocks_today = self.restocks_today.saturating_add(1).min(1);
        }
        self.day = day;
        self.restock_slot = clamped_slot;
        self.traded.clear();
    }

    /// 兼容旧调用：按槽位 0、无额外折扣、最高阶位报价。
    pub fn quote(
        &self,
        book: &OfferBook,
        offer: &str,
        lots: u32,
        era: u8,
        day: u64,
    ) -> Result<Quote, TradeError> {
        self.quote_at(book, offer, lots, 5, era, day, 0, PriceCtx::default())
    }

    /// 完整报价：校验存在性、数量、阶位、时代、本窗口余量，并采用安全整数算价。
    #[allow(clippy::too_many_arguments)]
    pub fn quote_at(
        &self,
        book: &OfferBook,
        offer: &str,
        lots: u32,
        tier: u8,
        era: u8,
        day: u64,
        slot: u8,
        mut ctx: PriceCtx,
    ) -> Result<Quote, TradeError> {
        let clamped_slot = slot.min(1);
        let found = book
            .get(offer)
            .filter(|_| lots > 0)
            .ok_or(TradeError::Unknown)?;
        if found.tier > tier {
            return Err(TradeError::TierLocked { need: found.tier });
        }
        if !found.gate.open(era) {
            return Err(TradeError::Locked);
        }
        let done = self.traded_at(offer, day, clamped_slot);
        let left = found.daily_limit.saturating_sub(done);
        if lots > left {
            return Err(TradeError::SoldOut { left });
        }
        let items = found.count.checked_mul(lots).ok_or(TradeError::Overflow)?;
        let xp = found.xp.checked_mul(lots).ok_or(TradeError::Overflow)?;
        let (coins, discount_permille) = match found.side {
            Side::Buy => {
                ctx.demand = self.preview_demand(&found.id, found.daily_limit, day, clamped_slot);
                let unit = buy_unit_price(found.price, ctx);
                let total = unit
                    .checked_mul(u64::from(lots))
                    .ok_or(TradeError::Overflow)?;
                (total, buy_discount_permille(ctx))
            }
            Side::Sell => {
                let mut total = 0_u64;
                for offset in 0..lots {
                    let p = sell_price(found.price, done + offset, found.daily_limit);
                    total = total.checked_add(p).ok_or(TradeError::Overflow)?;
                }
                (total, 0)
            }
        };
        Ok(Quote {
            offer: found.id.clone(),
            side: found.side,
            item: found.item.clone(),
            items,
            coins,
            xp,
            discount_permille,
            lots,
            day,
            slot: clamped_slot,
        })
    }

    /// 原子校验并落账：若余量不足（如并发重提）或出现窗口回退则拒绝，不改任何字段。
    pub fn try_commit(
        &mut self,
        book: Option<&OfferBook>,
        quote: &Quote,
        limit: u32,
    ) -> Result<(), TradeError> {
        let clamped_slot = quote.slot.min(1);
        if quote.lots == 0 {
            return Err(TradeError::Unknown);
        }
        if quote.day < self.day || (quote.day == self.day && clamped_slot < self.restock_slot) {
            return Err(TradeError::SoldOut { left: 0 });
        }
        let done = self.traded_at(&quote.offer, quote.day, clamped_slot);
        let left = limit.saturating_sub(done);
        if quote.lots > left {
            return Err(TradeError::SoldOut { left });
        }
        if self.is_newer(quote.day, clamped_slot) {
            if let Some(b) = book {
                self.advance_window(b, quote.day, clamped_slot);
            } else {
                if quote.day > self.day {
                    self.restocks_today = 0;
                } else {
                    self.restocks_today = self.restocks_today.saturating_add(1).min(1);
                }
                self.day = quote.day;
                self.restock_slot = clamped_slot;
                self.traded.clear();
            }
        }
        let entry = self.traded.entry(quote.offer.clone()).or_insert(0);
        *entry = entry.saturating_add(quote.lots);
        Ok(())
    }

    /// 兼容旧调用的落账入口（按已知不越界前提写入，并饱和防溢出）。
    pub fn commit(&mut self, quote: &Quote) {
        if self.is_newer(quote.day, quote.slot) {
            if quote.day > self.day {
                self.restocks_today = 0;
            } else {
                self.restocks_today = self.restocks_today.saturating_add(1).min(1);
            }
            self.day = quote.day;
            self.restock_slot = quote.slot.min(1);
            self.traded.clear();
        }
        let entry = self.traded.entry(quote.offer.clone()).or_insert(0);
        *entry = entry.saturating_add(quote.lots);
    }
}

#[cfg(test)]
mod tests;
