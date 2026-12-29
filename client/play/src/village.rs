//! 村民与流浪商人的单机接线：13 行当五级货单、每日两次补货、动态折扣与一键补料批量交易。
//!
//! 规则在 `mw-village`。物品引用按当前登记表存在性动态装配：纯底座只加载底座已登记物品，
//! 装入 `farm`/`husbandry` 后自动扩充对应扩展条目，零悬空引用。

mod books;
mod types;

use crate::game::VoxelGame;
use crate::survival::Survival;
use books::{can_hold_items, era, max_quick_lots, villager_book, wandering_book};
use mw_items::ItemStack;
use mw_village::{day_window, OfferBook};
use mw_world::environment::DEFAULT_DAY_MS;
pub use types::{
    Member, OfferRow, Profession, Side, TradeError, TradeTier, TraderSummary, INVITE_ITEM,
    PACK_BEAST_KIND, VILLAGER_KIND, WANDERING_TRADER_KIND,
};
pub(crate) use types::{
    PACK_BEAST_SPEC, PACK_BEAST_TILE, VILLAGER_SPEC, VILLAGER_TILE, WANDERING_SPEC, WANDERING_TILE,
};

impl VoxelGame {
    /// 取走本帧右键找的村民或流浪商人。
    pub fn take_trade_request(&mut self) -> Option<u64> {
        self.utility.trading.take()
    }

    /// 某位常驻村民；走了返回 `None`。
    pub fn villager(&self, id: u64) -> Option<&Member> {
        self.dim.village.member(id)
    }

    /// 取交易对象摘要（兼容常驻村民与在场流浪商人）。
    pub fn trader_summary(&self, id: u64) -> Option<TraderSummary> {
        let now_ms = self.clock_ms();
        let hero_active = self.dim.village.hero_level(now_ms) > 0;
        if let Some(m) = self.dim.village.member(id) {
            let tier = m.tier();
            return Some(TraderSummary {
                name: m.resident.name.clone(),
                profession: Some(m.resident.profession),
                tier,
                xp: m.xp,
                next_xp: tier.next_xp(),
                cured_stacks: m.cured_stacks,
                hero_active,
                is_wandering: false,
            });
        }
        if self
            .dim
            .village
            .wandering
            .active()
            .is_some_and(|w| w.trader_id == id)
        {
            return Some(TraderSummary {
                name: String::new(),
                profession: None,
                tier: TradeTier::Master,
                xp: 0,
                next_xp: None,
                cured_stacks: 0,
                hero_active: false,
                is_wandering: true,
            });
        }
        None
    }

    /// 玩家手上的工分。
    pub fn coins(&self) -> u64 {
        self.dim.village.coins
    }

    /// 这位村民或流浪商人当前展示的货单（可预测锚点 + 确定性阶位池 + 每日两次补货余量）。
    pub fn villager_offers(&self, id: u64, s: &Survival<'_>) -> Vec<OfferRow> {
        let now_ms = self.clock_ms();
        let era = era(s.items, s);
        let (day, slot) = day_window(now_ms, DEFAULT_DAY_MS);
        let (book, picked, ledger): (OfferBook, Vec<String>, &mw_village::Ledger) =
            if let Some(m) = self.villager(id) {
                let b = villager_book(s.items);
                let list = b
                    .offers_for(m.resident.profession, m.tier().level(), era, id)
                    .into_iter()
                    .map(|o| o.id.clone())
                    .collect();
                (b, list, &m.ledger)
            } else if let Some(w) = self
                .dim
                .village
                .wandering
                .active()
                .filter(|w| w.trader_id == id)
            {
                (wandering_book(s.items), w.offers.clone(), &w.ledger)
            } else {
                return Vec::new();
            };

        picked
            .into_iter()
            .filter_map(|offer_id| {
                let o = book.get(&offer_id)?;
                let item = s.items.id(&o.item)?;
                let done = ledger.traded_at(&o.id, day, slot);
                let remaining = o.daily_limit.saturating_sub(done);
                let quote = self
                    .dim
                    .village
                    .quote_at(&book, id, &o.id, 1, era, day, slot, now_ms);
                let (coins, discount_permille) = match &quote {
                    Ok(q) => (q.coins, q.discount_permille),
                    Err(TradeError::Poor { need }) => (*need, 0),
                    Err(_) => (u64::from(o.price), 0),
                };
                let stocked = o.side == Side::Buy || s.inv.inv.count(item) >= o.count;
                let ready = quote.is_ok() && stocked;
                let quick_lots = if ready {
                    max_quick_lots(
                        self,
                        &book,
                        id,
                        o,
                        item,
                        remaining,
                        era,
                        (day, slot, now_ms),
                        s,
                    )
                } else {
                    0
                };
                Some(OfferRow {
                    offer: o.id.clone(),
                    side: o.side,
                    item: s.items.get(item).name.clone(),
                    count: o.count,
                    coins,
                    ready,
                    sold_out: matches!(quote, Err(TradeError::SoldOut { .. })),
                    tier: o.tier,
                    remaining,
                    daily_limit: o.daily_limit,
                    discount_permille,
                    quick_lots,
                    predictable: o.predictable,
                    meta_tag: o.meta_tag.clone(),
                })
            })
            .collect()
    }

    /// 成交一手：收付物品与工分。条件不够返回假，什么都不动。
    pub fn trade(&mut self, id: u64, offer: &str, s: &mut Survival<'_>) -> bool {
        self.trade_batch(id, offer, 1, s)
    }

    /// 批量或一键补料成交（`lots == 0` 自动取当前可成交的最大手数）。先校验后写入。
    pub fn trade_batch(&mut self, id: u64, offer: &str, lots: u32, s: &mut Survival<'_>) -> bool {
        let now_ms = self.clock_ms();
        let era = era(s.items, s);
        let (day, slot) = day_window(now_ms, DEFAULT_DAY_MS);
        let is_wandering = self
            .dim
            .village
            .wandering
            .active()
            .is_some_and(|w| w.trader_id == id);
        let book = if is_wandering {
            wandering_book(s.items)
        } else {
            villager_book(s.items)
        };
        let Some(entry) = book.get(offer) else {
            return false;
        };
        let Some(item) = s.items.id(&entry.item) else {
            return false;
        };
        let chosen = if lots == 0 {
            let done = self
                .villager(id)
                .map(|m| m.ledger.traded_at(offer, day, slot))
                .or_else(|| {
                    self.dim
                        .village
                        .wandering
                        .active()
                        .filter(|w| w.trader_id == id)
                        .map(|w| w.ledger.traded_at(offer, day, slot))
                })
                .unwrap_or(entry.daily_limit);
            let left = entry.daily_limit.saturating_sub(done);
            max_quick_lots(
                self,
                &book,
                id,
                entry,
                item,
                left,
                era,
                (day, slot, now_ms),
                s,
            )
        } else {
            lots
        };
        if chosen == 0 {
            return false;
        }
        let Ok(quote) = self
            .dim
            .village
            .quote_at(&book, id, offer, chosen, era, day, slot, now_ms)
        else {
            return false;
        };
        let stocked = match quote.side {
            Side::Sell => s.inv.inv.count(item) >= quote.items,
            Side::Buy => can_hold_items(s, item, quote.items),
        };
        if !stocked {
            return false;
        }
        if chosen == 1 && self.send_trade(id, offer) {
            return true;
        }
        if chosen > 1 && self.send_trade_batch(id, offer, chosen) {
            return true;
        }
        if self.dim.village.try_commit(&book, id, &quote).is_err() {
            return false;
        }
        match quote.side {
            Side::Sell => {
                debug_assert!(s.inv.inv.remove(item, quote.items));
            }
            Side::Buy => {
                let max = s.items.max_stack(item).max(1);
                let mut left = quote.items;
                while left > 0 {
                    let n = left.min(max);
                    left -= n;
                    s.inv.give(s.items, ItemStack::new(item, n));
                }
            }
        }
        true
    }
}
