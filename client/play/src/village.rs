//! 村民的单机接线：邀请村民住下、让他们守着落脚点、右键交易。规则在 `mw-village`。
//!
//! 村民是生物台账里的常驻个体（[`VILLAGER_KIND`]）。村庄状态按维度各存一份，工分跟着玩家走。
//! 村民来自两处：自然生成的小村（`hamlets.rs`），和“村民邀请函”（工作台可做）。
//! 联机走 `remote/village.rs`。

use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_items::{ItemRegistry, ItemStack};
use mw_runtime::{ActorSpec, Residency};
pub use mw_village::{Member, Profession, Side, TradeError};
use mw_village::{
    OfferBook, OFFERS_JSON, VILLAGER_HALF_WIDTH_MM, VILLAGER_HEIGHT_MM, VILLAGER_SPEED_MM_S,
};
use mw_world::environment::DEFAULT_DAY_MS;
use mw_world::BlockPos;

pub use mw_village::{INVITE_ITEM, VILLAGER_KIND};
/// 缺村民贴图时画的方块。
pub(crate) const VILLAGER_TILE: &str = "base:planks";
pub(crate) const VILLAGER_SPEC: ActorSpec = ActorSpec {
    half_width_mm: VILLAGER_HALF_WIDTH_MM,
    height_mm: VILLAGER_HEIGHT_MM,
    speed_mm_s: VILLAGER_SPEED_MM_S as i32,
    residency: Residency::Persistent,
};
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
    /// 今天已经没有余量。
    pub sold_out: bool,
}

fn book() -> &'static OfferBook {
    static BOOK: std::sync::OnceLock<OfferBook> = std::sync::OnceLock::new();
    BOOK.get_or_init(|| OfferBook::from_json(OFFERS_JSON).expect("内置货单合法，有测试"))
}

fn era(items: &ItemRegistry, s: &Survival<'_>) -> u8 {
    mw_village::era_of(|k| items.id(k).is_some_and(|id| s.inv.inv.count(id) > 0))
}

impl VoxelGame {
    /// 在 `at` 处请来一位村民。联机时返回 `None`。
    pub fn invite_villager(&mut self, at: BlockPos) -> Option<u64> {
        let mm = [at.x * 1000 + 500, at.y * 1000, at.z * 1000 + 500];
        let id = self.spawn_actor_kind(VILLAGER_KIND, mm, Some(Residency::Persistent))?;
        self.dim.actors.set_actor_next_turn_ms(id, u64::MAX);
        self.dim.village.settle(id, [at.x, at.y, at.z]);
        Some(id)
    }

    /// 取走本帧右键找的村民。
    pub fn take_trade_request(&mut self) -> Option<u64> {
        self.utility.trading.take()
    }

    /// 某位村民；走了返回 `None`。
    pub fn villager(&self, id: u64) -> Option<&Member> {
        self.dim.village.member(id)
    }

    /// 玩家手上的工分。
    pub fn coins(&self) -> u64 {
        self.dim.village.coins
    }

    /// 这位村民现在摆出来的货。没装对应玩法包、物品不存在的条目不列。
    pub fn villager_offers(&self, id: u64, s: &Survival<'_>) -> Vec<OfferRow> {
        let Some(member) = self.villager(id) else {
            return Vec::new();
        };
        let (era, day) = (era(s.items, s), self.clock_ms() / DEFAULT_DAY_MS);
        book()
            .open_for(member.resident.profession, era)
            .filter_map(|o| {
                let item = s.items.id(&o.item)?;
                let quote = self.dim.village.quote(book(), id, &o.id, era, day);
                let coins = match &quote {
                    Ok(q) => q.coins,
                    Err(TradeError::Poor { need }) => *need,
                    Err(_) => u64::from(o.price),
                };
                let stocked = o.side == Side::Buy || s.inv.inv.count(item) >= o.count;
                Some(OfferRow {
                    offer: o.id.clone(),
                    side: o.side,
                    item: s.items.get(item).name.clone(),
                    count: o.count,
                    coins,
                    ready: quote.is_ok() && stocked,
                    sold_out: matches!(quote, Err(TradeError::SoldOut { .. })),
                })
            })
            .collect()
    }

    /// 成交一手：收付物品与工分。条件不够返回假，什么都不动。
    pub fn trade(&mut self, id: u64, offer: &str, s: &mut Survival<'_>) -> bool {
        let (era, day) = (era(s.items, s), self.clock_ms() / DEFAULT_DAY_MS);
        let Ok(quote) = self.dim.village.quote(book(), id, offer, era, day) else {
            return false;
        };
        let Some(item) = s.items.id(&quote.item) else {
            return false;
        };
        // 联机由服务端收付，本机只发命令。
        let stocked = quote.side == Side::Buy || s.inv.inv.count(item) >= quote.items;
        if stocked && self.send_trade(id, offer) {
            return true;
        }
        match quote.side {
            Side::Sell => {
                if s.inv.inv.count(item) < quote.items {
                    return false;
                }
                s.inv.inv.remove(item, quote.items);
            }
            Side::Buy => {
                let max = s.items.max_stack(item);
                let mut left = quote.items;
                while left > 0 {
                    let n = left.min(max);
                    left -= n;
                    if let Some(over) = s.inv.give(s.items, ItemStack::new(item, n)) {
                        let p = self.player.body.pos;
                        self.drop_item((p + glam::DVec3::Y * 0.5).to_array(), over, max, 0.5);
                    }
                }
            }
        }
        self.dim.village.commit(id, &quote);
        true
    }
}
