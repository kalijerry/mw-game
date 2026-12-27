//! 期望值按规则手算，不从实现里抄。

use mw_isotope::*;

#[test]
fn reactor_is_slow_and_bulk_beam_is_fast_and_powered() {
    let in_core = irradiate(Product::Tracer, Irradiator::Reactor, 60_000);
    let on_beam = irradiate(Product::Tracer, Irradiator::Beam, 15_000);
    assert_eq!(in_core.yield_permille, 500);
    assert_eq!(on_beam, in_core);
    assert_eq!(
        (Irradiator::Reactor.capacity(), Irradiator::Beam.capacity()),
        (8, 1)
    );
    assert!(Irradiator::Beam.power() > Irradiator::Reactor.power());
}

#[test]
fn over_irradiation_adds_impurity() {
    let good = irradiate(Product::Gauge, Irradiator::Reactor, 720_000);
    let long = irradiate(Product::Gauge, Irradiator::Reactor, 1_200_000);
    assert_eq!((good.yield_permille, good.impurity_permille), (750, 0));
    assert_eq!(long.impurity_permille, 200);
}

#[test]
fn early_pickup_needs_thicker_shielding_or_loses_product() {
    let t = irradiate(Product::Heat, Irradiator::Reactor, 1_800_000);
    let hot = cooling(t, 0, 4);
    assert_eq!((hot.shield_needed, hot.product_permille), (4, 750));
    assert_eq!(cooling(t, 0, 2).product_permille, 375);
    assert_eq!(cooling(t, 480_000, 1).shield_needed, 1);
}

#[test]
fn short_lived_product_is_lost_by_waiting_in_the_pool() {
    let t = irradiate(Product::Tracer, Irradiator::Reactor, 180_000);
    assert!(cooling(t, 0, 4).product_permille > cooling(t, 600_000, 4).product_permille);
}

#[test]
fn strength_halves_each_half_life_and_expires() {
    let half = Product::Gauge.half_life_ms();
    assert_eq!(strength(Product::Gauge, 0), 1000);
    assert_eq!(strength(Product::Gauge, half), 500);
    assert_eq!(strength(Product::Gauge, half / 2), 750);
    assert!(!expired(Product::Gauge, 2 * half));
    assert!(expired(Product::Gauge, 2 * half + 1_000_000));
}
