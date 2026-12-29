//! 流浪商人生成、双饰毯驮兽牵引与交易边界测试。

use crate::wandering::{
    follow_step, plan_spawn, WanderingState, BLANKET_COLORS, LEASH_MAX_MM, WANDERER_BUY_PICKS,
    WANDERER_SELL_PICKS,
};
use crate::{OfferBook, Side, TradeError, VillageState, WANDERING_OFFERS_JSON};
use mw_coord::Coord;

#[test]
fn wandering_spawn_plan_is_deterministic_and_handles_extreme_coords() {
    let book = OfferBook::from_json(WANDERING_OFFERS_JSON).unwrap();
    let p1 = plan_spawn(2026, 0, [100, 64, -50], 0, 1_200_000, &book);
    let p2 = plan_spawn(2026, 0, [100, 64, -50], 0, 1_200_000, &book);
    assert_eq!(p1, p2);
    assert_eq!(p1.offers.len(), WANDERER_SELL_PICKS + WANDERER_BUY_PICKS);
    assert_ne!(p1.blanket_colors[0], p1.blanket_colors[1]);
    assert!(p1
        .blanket_colors
        .iter()
        .all(|&c| (c as usize) < BLANKET_COLORS));
    assert!(p1
        .offers
        .iter()
        .any(|id| book.get(id).is_some_and(|o| o.side == Side::Buy)));
    assert!(p1
        .offers
        .iter()
        .any(|id| book.get(id).is_some_and(|o| o.side == Side::Sell)));
    // 极端 Coord 不发生溢出或 panic。
    let ext = plan_spawn(7, 3, [Coord::MAX, 64, Coord::MIN], 0, 1_200_000, &book);
    assert_eq!(ext.escort_cells.len(), 2);
}

#[test]
fn escorts_follow_trader_and_respect_leash_without_overflow() {
    let trader = [10_000, 64_000, 10_000];
    let far = [trader[0] + LEASH_MAX_MM * 3, 64_000, trader[2]];
    let snapped = follow_step(trader, far, 0, 50);
    assert_eq!(snapped, [trader[0] + 1_600, 64_000, trader[2]]);

    let near = [trader[0] + 4_000, 64_000, trader[2]];
    let moved = follow_step(trader, near, 1, 500);
    assert!(moved[0] < near[0]);
    // 极端 Coord 下也不会溢出。
    let _ = follow_step(
        [Coord::MAX, 0, Coord::MIN],
        [Coord::MIN, 0, Coord::MAX],
        0,
        50,
    );
}

#[test]
fn wandering_trader_trades_through_atomic_ledger() {
    let book = OfferBook::from_json(WANDERING_OFFERS_JSON).unwrap();
    let plan = plan_spawn(99, 0, [0, 64, 0], 1_000, 1_200_000, &book);
    let mut state = VillageState::default();
    state
        .wandering
        .install(501, [502, 503], &plan, 1_000, 1_200_000);
    assert!(!state.wandering.should_spawn(1_000));
    assert!(!state.wandering.is_expired(1_000));
    assert!(state.wandering.is_expired(plan.despawn_ms));

    let sell_offer = plan
        .offers
        .iter()
        .find(|id| book.get(id).is_some_and(|o| o.side == Side::Sell))
        .unwrap();
    let q = state
        .quote_at(&book, 501, sell_offer, 1, 0, 0, 0, 1_000)
        .unwrap();
    state.try_commit(&book, 501, &q).unwrap();
    assert_eq!(state.coins, q.coins);
    // 非本轮携带的条目不可交易。
    assert_eq!(
        state.quote_at(&book, 501, "farmer_berry", 1, 0, 0, 0, 1_000),
        Err(TradeError::Unknown)
    );
    assert_eq!(VillageState::decode(&state.encode()), Ok(state.clone()));
    assert_eq!(state.wandering.clear(), Some((501, [502, 503])));
    assert!(WanderingState::default().is_empty());
}
