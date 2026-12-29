//! 一个世界里的村民、他们的落脚点、经验阶位、折扣与流浪商人状态，以及玩家的工分。

use crate::pricing::{HeroBuff, PriceCtx, MAX_CURED_STACKS, MAX_HERO_LEVEL};
use crate::wandering::WanderingState;
use crate::{Ledger, OfferBook, Profession, Quote, Resident, Side, TradeError, TradeTier};
use mw_coord::Coord;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// 本包的存档域。
pub const DOMAIN: &str = "village";

/// 原创的村民名字，按入住次序轮着取。
const NAMES: [&str; 16] = [
    "阿禾", "石墩", "铁栓", "小满", "阿穗", "青瓦", "老榆", "杏花", "大川", "麦冬", "林溪", "白露",
    "松果", "苇风", "山核", "竹青",
];

/// 一位住下的村民。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Member {
    /// 身份。
    pub resident: Resident,
    /// 落脚点的方块坐标，村民不会走远。
    pub home: [Coord; 3],
    /// 补货窗口成交账与供需热度。
    pub ledger: Ledger,
    /// 累计交易经验（决定 1..=5 级阶位）。
    #[serde(default)]
    pub xp: u32,
    /// 治愈受感染村民获得的永久折扣层数（`0..=`[`MAX_CURED_STACKS`]）。
    #[serde(default)]
    pub cured_stacks: u8,
}

impl Member {
    /// 当前交易阶位（新手至大师 1..=5）。
    pub const fn tier(&self) -> TradeTier {
        TradeTier::from_xp(self.xp)
    }
}

/// 村庄状态。村民按宿主给的生物编号存。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VillageState {
    /// 玩家手上的工分。
    pub coins: u64,
    /// 累计入住过几位，决定下一位的行当和名字。
    arrived: u64,
    members: BTreeMap<u64, Member>,
    /// 已经住进过村民的小村（按生成单元记）。
    #[serde(default)]
    founded: BTreeSet<[i64; 2]>,
    /// 当前视角玩家的村落英雄限时折扣（服务端按玩家分表存储并在同步/询价时换入）。
    #[serde(default)]
    pub hero: Option<HeroBuff>,
    /// 定期出现的流浪商人及双饰毯驮兽状态。
    #[serde(default)]
    pub wandering: WanderingState,
}

impl VillageState {
    /// 什么都没有时不必写存档。
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// 安顿一位新村民，行当和名字按次序轮换。
    pub fn settle(&mut self, id: u64, home: [Coord; 3]) {
        let name_idx = (self.arrived % NAMES.len() as u64) as usize;
        let prof_idx = (self.arrived % Profession::ALL.len() as u64) as usize;
        self.arrived = self.arrived.saturating_add(1);
        let resident = Resident {
            id,
            name: NAMES[name_idx].to_owned(),
            profession: Profession::ALL[prof_idx],
            post: None,
        };
        self.members.insert(
            id,
            Member {
                resident,
                home,
                ledger: Ledger::default(),
                xp: 0,
                cured_stacks: 0,
            },
        );
    }

    /// 这座小村还没住过人时记下来并返回真；每座只住一次。
    pub fn found(&mut self, cell: [i64; 2]) -> bool {
        self.founded.insert(cell)
    }

    /// 这座小村住过人没有。
    pub fn is_founded(&self, cell: [i64; 2]) -> bool {
        self.founded.contains(&cell)
    }

    /// 村民离开。
    pub fn leave(&mut self, id: u64) {
        self.members.remove(&id);
    }

    /// 按编号取村民。
    pub fn member(&self, id: u64) -> Option<&Member> {
        self.members.get(&id)
    }

    /// 遍历全部常驻村民。
    pub fn members(&self) -> impl Iterator<Item = (&u64, &Member)> {
        self.members.iter()
    }

    /// 记录一次治愈受感染村民，赋予该村民永久折扣（叠加至 [`MAX_CURED_STACKS`]）。
    pub fn mark_cured(&mut self, id: u64) -> bool {
        let Some(member) = self.members.get_mut(&id) else {
            return false;
        };
        member.cured_stacks = member.cured_stacks.saturating_add(1).min(MAX_CURED_STACKS);
        true
    }

    /// 授予当前视角玩家限时村落英雄折扣。
    pub fn grant_hero(&mut self, level: u8, until_ms: u64) {
        let clamped = level.clamp(1, MAX_HERO_LEVEL);
        self.hero = Some(HeroBuff {
            level: clamped,
            until_ms,
        });
    }

    /// 当前时刻激活的村落英雄折扣等级（过期或未持有返回 0）。
    pub fn hero_level(&self, now_ms: u64) -> u8 {
        self.hero.map_or(0, |h| h.active_level(now_ms))
    }

    /// 兼容旧调用：槽位 0、单手、不计入限时英雄增益。
    pub fn quote(
        &self,
        book: &OfferBook,
        id: u64,
        offer: &str,
        era: u8,
        day: u64,
    ) -> Result<Quote, TradeError> {
        self.quote_at(book, id, offer, 1, era, day, 0, 0)
    }

    /// 完整询价（支持常驻村民与在场流浪商人、五级阶位、每日两次补货与全部动态折扣）。
    #[allow(clippy::too_many_arguments)]
    pub fn quote_at(
        &self,
        book: &OfferBook,
        id: u64,
        offer: &str,
        lots: u32,
        era: u8,
        day: u64,
        slot: u8,
        now_ms: u64,
    ) -> Result<Quote, TradeError> {
        let quote = if let Some(member) = self.members.get(&id) {
            let theirs = book
                .get(offer)
                .is_some_and(|o| o.profession == member.resident.profession);
            if !theirs {
                return Err(TradeError::Unknown);
            }
            let ctx = PriceCtx {
                demand: 0,
                cured_stacks: member.cured_stacks,
                hero_level: self.hero_level(now_ms),
            };
            member.ledger.quote_at(
                book,
                offer,
                lots,
                member.tier().level(),
                era,
                day,
                slot,
                ctx,
            )?
        } else if let Some(visit) = self.wandering.active().filter(|w| w.trader_id == id) {
            if !visit.offers.iter().any(|o| o == offer) {
                return Err(TradeError::Unknown);
            }
            visit.ledger.quote_at(
                book,
                offer,
                lots,
                TradeTier::Master.level(),
                era,
                day,
                slot,
                PriceCtx::default(),
            )?
        } else {
            return Err(TradeError::Unknown);
        };
        if quote.side == Side::Buy && quote.coins > self.coins {
            return Err(TradeError::Poor { need: quote.coins });
        }
        Ok(quote)
    }

    /// 原子校验并落账（常驻村民与流浪商人通用）：防负库存、防并发重复成交并累加交易经验。
    pub fn try_commit(
        &mut self,
        book: &OfferBook,
        id: u64,
        quote: &Quote,
    ) -> Result<(), TradeError> {
        let limit = book
            .get(&quote.offer)
            .ok_or(TradeError::Unknown)?
            .daily_limit;
        if quote.side == Side::Buy && quote.coins > self.coins {
            return Err(TradeError::Poor { need: quote.coins });
        }
        if let Some(member) = self.members.get_mut(&id) {
            member.ledger.try_commit(Some(book), quote, limit)?;
            member.xp = member.xp.saturating_add(quote.xp);
        } else if let Some(visit) = self.wandering.active_mut().filter(|w| w.trader_id == id) {
            visit.ledger.try_commit(Some(book), quote, limit)?;
        } else {
            return Err(TradeError::Unknown);
        }
        self.coins = match quote.side {
            Side::Sell => self.coins.saturating_add(quote.coins),
            Side::Buy => self.coins.saturating_sub(quote.coins),
        };
        Ok(())
    }

    /// 兼容旧调用的落账入口。宿主须已通过 [`Self::quote`] 校验。
    pub fn commit(&mut self, id: u64, quote: &Quote) {
        if let Some(member) = self.members.get_mut(&id) {
            member.ledger.commit(quote);
            member.xp = member.xp.saturating_add(quote.xp);
        } else if let Some(visit) = self.wandering.active_mut().filter(|w| w.trader_id == id) {
            visit.ledger.commit(quote);
        } else {
            return;
        }
        self.coins = match quote.side {
            Side::Sell => self.coins.saturating_add(quote.coins),
            Side::Buy => self.coins.saturating_sub(quote.coins),
        };
    }

    /// 写成存档字节。
    pub fn encode(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("只含字符串键与整数")
    }

    /// 从存档字节读回。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        serde_json::from_slice(bytes).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests;
