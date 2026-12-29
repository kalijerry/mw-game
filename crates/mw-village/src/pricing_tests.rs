//! 定价、补货窗口与折扣钳制的边界测试。

use crate::pricing::{
    buy_discount_permille, buy_unit_price, day_window, next_demand, sell_price, HeroBuff, PriceCtx,
    MAX_CURED_STACKS, MAX_DEMAND, MAX_HERO_LEVEL, MIN_DEMAND, MIN_PRICE_PERMILLE,
};

#[test]
fn price_floor_is_never_below_one_and_handles_extremes() {
    assert_eq!(
        buy_unit_price(
            1,
            PriceCtx {
                demand: i32::MIN,
                cured_stacks: u8::MAX,
                hero_level: u8::MAX,
            },
        ),
        1
    );
    let max_ctx = PriceCtx {
        demand: i32::MAX,
        cured_stacks: 0,
        hero_level: 0,
    };
    let big = buy_unit_price(u32::MAX, max_ctx);
    assert_eq!(big, u64::from(u32::MAX) * 14 / 10);
    assert_eq!(
        buy_discount_permille(PriceCtx {
            demand: MIN_DEMAND,
            cured_stacks: MAX_CURED_STACKS,
            hero_level: MAX_HERO_LEVEL,
        }),
        MIN_PRICE_PERMILLE - 1_000
    );
    assert_eq!(sell_price(1, 100, 1), 1);
    assert_eq!(sell_price(0, 0, 0), 1);
}

#[test]
fn day_window_splits_day_into_two_slots_safely() {
    assert_eq!(day_window(0, 1_200_000), (0, 0));
    assert_eq!(day_window(599_999, 1_200_000), (0, 0));
    assert_eq!(day_window(600_000, 1_200_000), (0, 1));
    assert_eq!(day_window(1_200_000, 1_200_000), (1, 0));
    // 零日长不会除零崩溃。
    assert_eq!(day_window(5, 0), (2, 1));
}

#[test]
fn demand_and_hero_buff_stay_clamped() {
    let mut d = 0;
    for _ in 0..10 {
        d = next_demand(d, 4, 4);
    }
    assert_eq!(d, MAX_DEMAND);
    for _ in 0..10 {
        d = next_demand(d, 0, 4);
    }
    assert_eq!(d, MIN_DEMAND);
    assert_eq!(next_demand(1, 2, 4), 1);

    let buff = HeroBuff {
        level: 9,
        until_ms: 100,
    };
    assert_eq!(buff.active_level(99), MAX_HERO_LEVEL);
    assert_eq!(buff.active_level(100), 0);
}
