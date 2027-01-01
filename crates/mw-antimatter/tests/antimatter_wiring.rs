//! Cross-module wiring integration tests for `mw-antimatter`.
//!
//! Covers end-to-end conservation across `Maker`, `Trap`, `Bottle`, and `Use`,
//! plus boundary limits, restore clamping, step-size independence, and
//! deterministic replay.

use mw_antimatter::{
    Bottle, Maker, Output, Supply, Target, Trap, TrapSize, Use, BOTTLE_LIMIT_MILLIS,
    ENERGY_PER_UNIT, RELEASE_PER_UNIT,
};

const RESERVE_LIMIT_MILLIS: u64 = 60_000;
const DEDICATED_WORK_PER_UNIT: u64 = 600_000_000;
const SHARED_WORK_PER_UNIT: u64 = DEDICATED_WORK_PER_UNIT * 4;
const UNITS_PER_SPENT_TARGET: u64 = 8;

const fn supply(main: bool, second: bool, cold: bool) -> Supply {
    Supply { main, second, cold }
}
const FULL_SUPPLY: Supply = supply(true, true, true);
const MAIN_ONLY: Supply = supply(true, false, true);
const SECOND_ONLY: Supply = supply(false, true, true);
const NO_POWER: Supply = supply(false, false, true);
const NO_COLD: Supply = supply(true, true, false);
const NO_SUPPLY: Supply = supply(false, false, false);

const fn output(units: u64, spent_targets: u64) -> Output {
    Output {
        units,
        spent_targets,
    }
}

#[test]
fn maker_threshold_boundary_and_zero_inputs_preserve_progress() {
    let mut maker = Maker::new(Target::Dedicated);

    // Build partial progress at exact threshold (200 MeV).
    assert_eq!(maker.run(200, 1_000, 300_000), Output::default());
    let saved = maker.progress();
    assert_eq!(saved, (300_000_000, 0));

    // Sub-threshold beam, zero intensity, and zero duration must not alter state.
    assert_eq!(maker.run(199, 5_000, 1_000_000), Output::default());
    assert_eq!(maker.run(200, 0, 1_000_000), Output::default());
    assert_eq!(maker.run(200, 5_000, 0), Output::default());
    assert_eq!(maker.progress(), saved);

    assert_eq!(maker.run(200, 1_000, 300_000), output(1, 0));
    assert_eq!(maker.progress(), (0, 1));
}

#[test]
fn shared_target_step_independence_and_spent_target_rollover() {
    let mut once = Maker::new(Target::Shared);
    let mut chunked = Maker::new(Target::Shared);

    let total_millis = 24_000_000;
    let all = once.run(200, 1_000, total_millis);

    let steps = [777_777_u64, 1_234_567, 500_000, 3_333_333, 18_154_323];
    assert_eq!(steps.iter().sum::<u64>(), total_millis);

    let mut sum = Output::default();
    for millis in steps {
        let out = chunked.run(200, 1_000, millis);
        sum.units += out.units;
        sum.spent_targets += out.spent_targets;
    }

    assert_eq!(all, sum);
    assert_eq!(once, chunked);
    assert_eq!(all, output(10, 1));
    assert_eq!(chunked.progress(), (0, 2));
    assert_eq!(Target::Dedicated.power(), 4_000);
    assert_eq!(Target::Shared.power(), 800);
}

#[test]
fn maker_restore_normalizes_out_of_range_progress() {
    let dedicated = Maker::restore(
        Target::Dedicated,
        (DEDICATED_WORK_PER_UNIT + 50, UNITS_PER_SPENT_TARGET + 3),
    );
    assert_eq!(dedicated.progress(), (50, 3));

    let mut shared = Maker::restore(
        Target::Shared,
        (
            SHARED_WORK_PER_UNIT * 2 + 123,
            UNITS_PER_SPENT_TARGET * 3 + 7,
        ),
    );
    assert_eq!(shared.progress(), (123, 7));

    // Completing the 8th unit must emit 1 spent target and reset counter.
    assert_eq!(shared.run(200, 1, SHARED_WORK_PER_UNIT - 123), output(1, 1));
    assert_eq!(shared.progress(), (0, 0));
}

#[test]
fn trap_restore_clamping_and_cold_loss_overrides_dual_power() {
    assert_eq!(TrapSize::Small.capacity(), 16);
    assert_eq!(TrapSize::Small.hold_power(), 60);
    assert_eq!(TrapSize::Large.capacity(), 128);
    assert_eq!(TrapSize::Large.hold_power(), 240);

    let mut small = Trap::restore(TrapSize::Small, 999, RESERVE_LIMIT_MILLIS + 5_000);
    assert_eq!(small.size(), TrapSize::Small);
    assert_eq!(small.stored(), 16);
    assert_eq!(small.reserve_millis(), RESERVE_LIMIT_MILLIS);

    // Losing cold drains reserve even with both power feeds active.
    assert_eq!(small.advance(NO_COLD, 20_000), 0);
    assert_eq!(small.reserve_millis(), 40_000);

    // Second feed + cold refills reserve up to the cap without overflow.
    assert_eq!(small.advance(SECOND_ONLY, u64::MAX), 0);
    assert_eq!(small.reserve_millis(), RESERVE_LIMIT_MILLIS);
    assert_eq!(small.stored(), 16);

    // Losing both power and cold empties stock only when reserve hits zero.
    assert_eq!(small.advance(NO_SUPPLY, 59_999), 0);
    assert_eq!(small.stored(), 16);
    assert_eq!(small.advance(NO_SUPPLY, 1), 16);
    assert_eq!(small.stored(), 0);
    assert_eq!(small.reserve_millis(), 0);

    // Subsequent outage ticks stay drained and refuse deposits.
    assert_eq!(small.advance(NO_POWER, 10_000), 0);
    assert_eq!(small.put(4), 4);

    // Restoring power+cold recharges reserve and re-enables deposits.
    assert_eq!(small.advance(MAIN_ONLY, 1), 0);
    assert_eq!(small.reserve_millis(), 1);
    assert_eq!(small.put(4), 0);
    assert_eq!(small.take(10), 4);
    assert_eq!(small.stored(), 0);
}

#[test]
fn trap_advance_matches_across_step_sizes() {
    let mut single = Trap::new(TrapSize::Large);
    assert_eq!(single.put(50), 0);
    let mut stepped = single;

    let drained_single = single.advance(NO_POWER, 45_000)
        + single.advance(FULL_SUPPLY, 20_000)
        + single.advance(NO_COLD, 40_000);

    let mut drained_stepped = 0;
    for (supply, ticks) in [(NO_POWER, 9), (FULL_SUPPLY, 4), (NO_COLD, 8)] {
        for _ in 0..ticks {
            drained_stepped += stepped.advance(supply, 5_000);
        }
    }

    assert_eq!(drained_single, 50);
    assert_eq!(drained_stepped, drained_single);
    assert_eq!(single, stepped);
    assert_eq!(single.reserve_millis(), 0);
}

#[test]
fn bottle_restore_empty_rules_and_depleted_trap_pour_safety() {
    let mut empty = Bottle::default();
    assert_eq!(empty.advance(BOTTLE_LIMIT_MILLIS * 2), 0);
    assert_eq!((empty.units(), empty.left_millis()), (0, 0));

    // Filling from an empty trap must not start the countdown.
    let mut empty_trap = Trap::new(TrapSize::Small);
    empty.fill(&mut empty_trap);
    assert_eq!((empty.units(), empty.left_millis()), (0, 0));

    // Restore clamps units and remaining time.
    let bottle = Bottle::restore(Bottle::CAPACITY + 10, BOTTLE_LIMIT_MILLIS + 10);
    assert_eq!(bottle.units(), Bottle::CAPACITY);
    assert_eq!(bottle.left_millis(), BOTTLE_LIMIT_MILLIS);

    // Filling a partial bottle from an empty trap preserves units and clock.
    let mut partial = Bottle::restore(2, 50_000);
    partial.fill(&mut empty_trap);
    assert_eq!((partial.units(), partial.left_millis()), (2, 50_000));

    // Pouring into a depleted trap keeps all units inside the bottle.
    let mut dead_trap = Trap::restore(TrapSize::Small, 0, 0);
    partial.pour(&mut dead_trap);
    assert_eq!(dead_trap.stored(), 0);
    assert_eq!((partial.units(), partial.left_millis()), (2, 50_000));

    // Pouring into a nearly full trap keeps the exact overflow in the bottle.
    let mut nearly_full = Trap::restore(TrapSize::Small, TrapSize::Small.capacity() - 1, 10_000);
    partial.pour(&mut nearly_full);
    assert_eq!(nearly_full.stored(), TrapSize::Small.capacity());
    assert_eq!(partial.units(), 1);

    // Exact boundary expiration matches single-step expiration.
    let mut split = partial;
    assert_eq!(partial.advance(50_000), 1);
    assert_eq!(split.advance(49_999), 0);
    assert_eq!(split.advance(1), 1);
    assert_eq!(partial, split);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PipelineSummary {
    produced: u64,
    spent_targets: u64,
    overflow_rejected: u64,
    drained_source: u64,
    drained_bottles: u64,
    drained_dest: u64,
    consumed: u64,
    source_left: u64,
    dest_left: u64,
    bottle_left: u64,
}

fn run_pipeline_scenario() -> PipelineSummary {
    let mut maker = Maker::new(Target::Dedicated);
    let mut source = Trap::new(TrapSize::Small);
    let mut dest = Trap::new(TrapSize::Large);
    let mut bottle = Bottle::default();

    let out = maker.run(250, 1_000, 10_800_000);
    let overflow_rejected = source.put(out.units);
    let (mut drained_source, mut drained_bottles, mut drained_dest) = (0, 0, 0);

    for _ in 0..4 {
        bottle.fill(&mut source);
        drained_bottles += bottle.advance(120_000);
        bottle.pour(&mut dest);
        drained_source += source.advance(MAIN_ONLY, 120_000);
        drained_dest += dest.advance(FULL_SUPPLY, 120_000);
    }

    let consumed: u64 = [
        Use::FusionIgnition,
        Use::Freight,
        Use::Hardening,
        Use::Power,
    ]
    .into_iter()
    .map(|u| dest.take(u.cost()))
    .sum();

    PipelineSummary {
        produced: out.units,
        spent_targets: out.spent_targets,
        overflow_rejected,
        drained_source,
        drained_bottles,
        drained_dest,
        consumed,
        source_left: source.stored(),
        dest_left: dest.stored(),
        bottle_left: bottle.units(),
    }
}

#[test]
fn end_to_end_pipeline_conserves_every_unit_and_is_deterministic() {
    let first = run_pipeline_scenario();
    let second = run_pipeline_scenario();
    assert_eq!(first, second);

    let expected = PipelineSummary {
        produced: 18,
        spent_targets: 2,
        overflow_rejected: 2,
        drained_source: 0,
        drained_bottles: 0,
        drained_dest: 0,
        consumed: 4 + 10 + 1 + 1,
        source_left: 0,
        dest_left: 0,
        bottle_left: 0,
    };
    assert_eq!(first, expected);
    let accounted = first.overflow_rejected
        + first.drained_source
        + first.drained_bottles
        + first.drained_dest
        + first.consumed
        + first.source_left
        + first.dest_left
        + first.bottle_left;
    assert_eq!(accounted, first.produced);
    assert_eq!((RELEASE_PER_UNIT, ENERGY_PER_UNIT), (40_000, 2_000_000));
    assert!(Use::Power.cost() * RELEASE_PER_UNIT < Use::Power.cost() * ENERGY_PER_UNIT);
}
