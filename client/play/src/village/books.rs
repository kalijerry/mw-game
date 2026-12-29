//! 从 `village` 拆出：按登记表存在性组装货单、时代判断、背包容量预检与最大批量手数计算。

use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_items::{ItemId, ItemRegistry, ItemStack};
use mw_village::{
    Offer, OfferBook, Side, OFFERS_JSON, OPTIONAL_OFFERS_JSON, WANDERING_OFFERS_JSON,
};

pub(super) fn villager_book(items: &ItemRegistry) -> OfferBook {
    OfferBook::with_present_items(OFFERS_JSON, OPTIONAL_OFFERS_JSON, |k| items.id(k).is_some())
        .expect("内置与扩展货单合法，有测试")
}

pub(super) fn wandering_book(items: &ItemRegistry) -> OfferBook {
    OfferBook::with_present_items(WANDERING_OFFERS_JSON, r#"{"offers":[]}"#, |k| {
        items.id(k).is_some()
    })
    .expect("流浪商人货单合法，有测试")
}

pub(super) fn era(items: &ItemRegistry, s: &Survival<'_>) -> u8 {
    mw_village::era_of(|k| items.id(k).is_some_and(|id| s.inv.inv.count(id) > 0))
}

pub(super) fn can_hold_items(s: &Survival<'_>, item: ItemId, mut total: u32) -> bool {
    let mut probe = s.inv.inv.clone();
    let max = s.items.max_stack(item).max(1);
    while total > 0 {
        let n = total.min(max);
        if probe.insert(s.items, ItemStack::new(item, n)).is_some() {
            return false;
        }
        total -= n;
    }
    true
}

#[allow(clippy::too_many_arguments)]
pub(super) fn max_quick_lots(
    game: &VoxelGame,
    book: &OfferBook,
    id: u64,
    o: &Offer,
    item: ItemId,
    remaining: u32,
    era: u8,
    time: (u64, u8, u64),
    s: &Survival<'_>,
) -> u32 {
    let cap = match o.side {
        Side::Sell => (s.inv.inv.count(item) / o.count.max(1)).min(remaining),
        Side::Buy => remaining,
    };
    let (day, slot, now_ms) = time;
    for lots in (1..=cap).rev() {
        if let Ok(q) = game
            .dim
            .village
            .quote_at(book, id, &o.id, lots, era, day, slot, now_ms)
        {
            let fit = q.side == Side::Sell || can_hold_items(s, item, q.items);
            if fit {
                return lots;
            }
        }
    }
    0
}
