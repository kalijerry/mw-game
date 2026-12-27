use mw_antimatter::*;

const ON: Supply = Supply {
    main: true,
    second: false,
    cold: true,
};
const DARK: Supply = Supply {
    main: false,
    second: false,
    cold: true,
};

#[test]
fn making_does_not_depend_on_step_size() {
    let mut once = Maker::new(Target::Dedicated);
    let mut steps = once;
    let all = once.run(300, 1_000, 6_000_000);
    let mut sum = Output::default();
    for _ in 0..6_000 {
        let o = steps.run(300, 1_000, 1_000);
        sum.units += o.units;
        sum.spent_targets += o.spent_targets;
    }
    assert_eq!(all, sum);
    assert_eq!(once, steps);
    assert_eq!(all.units, 10);
    assert_eq!(all.spent_targets, 1);
}

#[test]
fn a_shared_target_is_slower_and_a_weak_beam_makes_nothing() {
    let mut own = Maker::new(Target::Dedicated);
    let mut shared = Maker::new(Target::Shared);
    assert_eq!(own.run(300, 1_000, 2_400_000).units, 4);
    assert_eq!(shared.run(300, 1_000, 2_400_000).units, 1);
    assert_eq!(own.run(199, 1_000, 2_400_000), Output::default());
}

#[test]
fn a_second_feed_saves_the_stock_and_losing_both_drains_it() {
    let mut single = Trap::new(TrapSize::Large);
    assert_eq!(single.put(200), 72);
    let mut double = single;
    assert_eq!(single.advance(DARK, 59_999), 0);
    assert_eq!(single.advance(DARK, 1), 128);
    assert_eq!(single.put(1), 1);
    let fed = Supply {
        second: true,
        ..DARK
    };
    assert_eq!(double.advance(fed, 600_000), 0);
    assert_eq!(double.stored(), 128);
    let warm = Supply { cold: false, ..ON };
    assert_eq!(double.advance(warm, 60_000), 128);
}

#[test]
fn reserve_refills_when_power_returns() {
    let mut trap = Trap::new(TrapSize::Small);
    trap.put(3);
    trap.advance(DARK, 40_000);
    trap.advance(ON, 10_000);
    assert_eq!(trap.reserve_millis(), 30_000);
    assert_eq!(trap.stored(), 3);
}

#[test]
fn a_late_bottle_is_drained_and_topping_up_keeps_the_clock() {
    let mut trap = Trap::new(TrapSize::Small);
    trap.put(2);
    let mut bottle = Bottle::default();
    bottle.fill(&mut trap);
    assert_eq!(bottle.advance(170_000), 0);
    trap.put(5);
    bottle.fill(&mut trap);
    assert_eq!(bottle.units(), Bottle::CAPACITY);
    assert_eq!(bottle.advance(10_000), Bottle::CAPACITY);
    bottle.fill(&mut trap);
    bottle.pour(&mut trap);
    assert_eq!(trap.stored(), 3);
}

#[test]
fn burning_it_for_power_loses() {
    const { assert!(RELEASE_PER_UNIT * 10 < ENERGY_PER_UNIT) };
    assert!(Use::Hardening.cost() < Use::Freight.cost());
}
