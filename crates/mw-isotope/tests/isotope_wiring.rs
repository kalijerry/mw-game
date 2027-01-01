//! Cross-module wiring tests for `mw-isotope`: irradiation -> cooling -> decay.
//! Expected values are hand-derived from the rules, never copied from the impl.

use mw_isotope::{cooling, expired, irradiate, strength, Cooling, Irradiator, Product, Target};

#[test]
fn product_catalog_and_beam_reactor_equivalence() {
    assert_eq!(
        Product::ALL,
        [Product::Heat, Product::Gauge, Product::Tracer]
    );
    assert_eq!(Product::Heat.half_life_ms(), 14_400_000);
    assert_eq!(Product::Gauge.half_life_ms(), 3_600_000);
    assert_eq!(Product::Tracer.half_life_ms(), 600_000);

    // Beam runs 4x faster, holds 1 target, and draws 400 W per item.
    assert_eq!(Irradiator::Reactor.capacity(), 8);
    assert_eq!(Irradiator::Beam.capacity(), 1);
    assert_eq!(Irradiator::Reactor.power(), 0);
    assert_eq!(Irradiator::Beam.power(), 400);

    let reactor_times = [0, 15_000, 60_000, 240_000, 600_000, 1_800_000, 9_600_000];
    for product in Product::ALL {
        for &beam_ms in &reactor_times {
            let by_beam = irradiate(product, Irradiator::Beam, beam_ms);
            let by_reactor = irradiate(product, Irradiator::Reactor, beam_ms * 4);
            assert_eq!(by_beam, by_reactor, "product={product:?} beam_ms={beam_ms}");
        }
    }
}

#[test]
fn irradiation_bounds_threshold_and_impurity_cap() {
    // build_ms: Heat=600_000, Gauge=240_000, Tracer=60_000
    let build_times = [
        (Product::Heat, 600_000_u64),
        (Product::Gauge, 240_000_u64),
        (Product::Tracer, 60_000_u64),
    ];

    for (product, build_ms) in build_times {
        let zero = irradiate(product, Irradiator::Reactor, 0);
        assert_eq!(zero.yield_permille, 0);
        assert_eq!(zero.impurity_permille, 0);

        let half = irradiate(product, Irradiator::Reactor, build_ms);
        assert_eq!((half.yield_permille, half.impurity_permille), (500, 0));

        // Impurity begins strictly after 3 * build_ms.
        let edge = irradiate(product, Irradiator::Reactor, 3 * build_ms);
        assert_eq!((edge.yield_permille, edge.impurity_permille), (750, 0));

        let over_one = irradiate(product, Irradiator::Reactor, 4 * build_ms);
        // 4/5 = 800 permille yield; 1 extra build_ms = 100 permille impurity.
        assert_eq!(
            (over_one.yield_permille, over_one.impurity_permille),
            (800, 100)
        );

        // 13 * build_ms => over = 10 * build_ms => impurity hits 1000 cap.
        let cap = irradiate(product, Irradiator::Reactor, 13 * build_ms);
        assert_eq!(cap.impurity_permille, 1000);
        assert!(cap.yield_permille < 1000);

        // Past saturation, impurity stays clamped and yield stays <= 1000.
        let way_over = irradiate(product, Irradiator::Reactor, 30 * build_ms);
        assert_eq!(way_over.impurity_permille, 1000);
        assert!(way_over.yield_permille >= cap.yield_permille);
        assert!(way_over.yield_permille <= 1000);

        // Extreme game time must not overflow and yield must remain bounded.
        let extreme = irradiate(product, Irradiator::Beam, u64::MAX);
        assert_eq!(extreme.impurity_permille, 1000);
        assert!(extreme.yield_permille <= 1000);
    }
}

#[test]
fn cooling_shield_steps_and_over_shielding_cap() {
    let target = irradiate(Product::Heat, Irradiator::Reactor, 1_800_000);
    assert_eq!((target.yield_permille, target.impurity_permille), (750, 0));

    // Cooling step is 480_000 / 3 = 160_000 ms.
    let boundaries = [
        (0_u64, 4_u8),
        (159_999, 4),
        (160_000, 3),
        (319_999, 3),
        (320_000, 2),
        (479_999, 2),
        (480_000, 1),
        (1_200_000, 1),
    ];
    for (cooled_ms, expected_shield) in boundaries {
        let got = cooling(target, cooled_ms, 4);
        assert_eq!(got.shield_needed, expected_shield, "cooled_ms={cooled_ms}");
        // Over-shielding beyond 4 gives no bonus over exact required shield.
        let exact = cooling(target, cooled_ms, expected_shield);
        let over = cooling(target, cooled_ms, 10);
        let max_shield = cooling(target, cooled_ms, u8::MAX);
        assert_eq!(got, exact);
        assert_eq!(got, over);
        assert_eq!(got, max_shield);
    }

    // Missing all 4 levels of shielding loses 4 * 250 = 1000 permille (zero output).
    assert_eq!(
        cooling(target, 0, 0),
        Cooling {
            shield_needed: 4,
            product_permille: 0,
        }
    );
    // Missing 1, 2, 3 levels at t=0 (yield=750, clean=1000, strength=1000):
    // 750 * 750 / 1000 = 562, 750 * 500 / 1000 = 375, 750 * 250 / 1000 = 187.
    assert_eq!(cooling(target, 0, 3).product_permille, 562);
    assert_eq!(cooling(target, 0, 2).product_permille, 375);
    assert_eq!(cooling(target, 0, 1).product_permille, 187);
}

#[test]
fn cooling_combines_impurity_decay_and_zero_yield_inputs() {
    // Gauge: build=240_000, half=3_600_000. At 4*build = 960_000 ms:
    // yield = 800, impurity = 100 => clean = 900.
    let gauge = irradiate(Product::Gauge, Irradiator::Reactor, 960_000);
    assert_eq!((gauge.yield_permille, gauge.impurity_permille), (800, 100));

    // Cooled 480_000 ms with shield=1: shield_needed=1, kept=1000.
    // strength(Gauge, 480_000) = 1000 - 500 * 480_000 / 3_600_000 = 1000 - 66 = 934.
    // product = (800 * 1000 * 900 / 1_000_000) * 934 / 1000 = 720 * 934 / 1000 = 672.
    let cooled = cooling(gauge, 480_000, 1);
    assert_eq!(
        cooled,
        Cooling {
            shield_needed: 1,
            product_permille: 672,
        }
    );

    // Saturated impurity (1000) yields zero product even with full shielding.
    let dirty = irradiate(Product::Tracer, Irradiator::Reactor, 13 * 60_000);
    assert_eq!(dirty.impurity_permille, 1000);
    assert_eq!(cooling(dirty, 0, 4).product_permille, 0);

    // Manually constructed invalid/over-range Target saturates cleanly to zero.
    let over_dirty = Target {
        product: Product::Heat,
        yield_permille: 900,
        impurity_permille: 1500,
    };
    assert_eq!(cooling(over_dirty, 0, 4).product_permille, 0);

    let zero_yield = Target {
        product: Product::Tracer,
        yield_permille: 0,
        impurity_permille: 0,
    };
    assert_eq!(cooling(zero_yield, 0, 4).product_permille, 0);
}

#[test]
fn waiting_trades_decay_for_thinner_shielding() {
    // Long-lived Heat with shield=1 benefits from waiting 480_000 ms:
    // t=0: yield=750, kept=250 => 187.
    // t=480_000: shield_needed=1, kept=1000, strength=1000 - 500*480_000/14_400_000 = 984 => 738.
    let heat = irradiate(Product::Heat, Irradiator::Reactor, 1_800_000);
    let immediate = cooling(heat, 0, 1);
    let waited = cooling(heat, 480_000, 1);
    assert_eq!(immediate.product_permille, 187);
    assert_eq!(waited.product_permille, 738);
    assert!(waited.product_permille > immediate.product_permille);

    // With full shielding, cooling output never increases as wait grows.
    for product in Product::ALL {
        let t = irradiate(product, Irradiator::Beam, 180_000);
        let mut prev = u32::MAX;
        for step in 0..=10_u64 {
            let out = cooling(t, step * 160_000, 4);
            assert!(out.product_permille <= prev);
            assert!(out.product_permille <= t.yield_permille);
            prev = out.product_permille;
        }
    }
}

#[test]
fn strength_halving_interpolation_and_exact_expiry_boundary() {
    let expected_halves = [1000_u32, 500, 250, 125, 62, 31, 15, 7, 3, 1, 0, 0];

    for product in Product::ALL {
        let half = product.half_life_ms();
        for (n, &exp) in expected_halves.iter().enumerate() {
            assert_eq!(
                strength(product, n as u64 * half),
                exp,
                "product={product:?} halves={n}"
            );
        }

        // Exact expiry threshold: EXPIRED_BELOW = 250.
        // At 2*half, strength is 250 (not expired).
        // Within halves=2, top=250, top/2=125; drop of 1 happens at half/125 ms.
        let boundary = 2 * half;
        let first_drop = half / 125;
        assert_eq!(strength(product, boundary), 250);
        assert!(!expired(product, boundary));
        assert_eq!(strength(product, boundary + first_drop - 1), 250);
        assert!(!expired(product, boundary + first_drop - 1));
        assert_eq!(strength(product, boundary + first_drop), 249);
        assert!(expired(product, boundary + first_drop));

        // Monotonic non-increasing across checkpoints and u64::MAX safety.
        let mut prev = 1000_u32;
        for i in 0..=40_u64 {
            let age = i * (half / 4);
            let s = strength(product, age);
            assert!(s <= prev);
            assert!(s <= 1000);
            prev = s;
        }
        assert_eq!(strength(product, u64::MAX), 0);
        assert!(expired(product, u64::MAX));
    }
}

#[test]
fn full_lifecycle_is_deterministic_and_const_evaluable() {
    // Compile-time evaluation confirms pure integer, clock-free rules.
    const CONST_TARGET: Target = irradiate(Product::Tracer, Irradiator::Beam, 45_000);
    const CONST_COOLED: Cooling = cooling(CONST_TARGET, 320_000, 2);
    const CONST_STRENGTH: u32 = strength(Product::Tracer, 320_000);

    // Beam 45_000 = Reactor 180_000 = 3 * build_ms => yield=750, impurity=0.
    assert_eq!(
        CONST_TARGET,
        Target {
            product: Product::Tracer,
            yield_permille: 750,
            impurity_permille: 0,
        }
    );
    // Tracer half=600_000; strength(320_000) = 1000 - 500*320_000/600_000 = 734.
    assert_eq!(CONST_STRENGTH, 734);
    // At 320_000 ms, shield_needed=2, kept=1000 => 750 * 734 / 1000 = 550.
    assert_eq!(
        CONST_COOLED,
        Cooling {
            shield_needed: 2,
            product_permille: 550,
        }
    );

    // Repeated runtime evaluation yields identical state.
    let again = cooling(
        irradiate(Product::Tracer, Irradiator::Beam, 45_000),
        320_000,
        2,
    );
    assert_eq!(again, CONST_COOLED);
    assert!(!expired(Product::Tracer, 320_000));
    assert!(expired(Product::Tracer, 1_205_000));
}
