//! Cross-module wiring tests for `mw-cold`: conservation, routing, boundaries, and determinism.

use mw_cold::{solve, Bore, Cell, Duty, Grade, Load, Pipe, Short, Source, Wrap};
use std::collections::BTreeMap;

const SMALL_BARE: Pipe = Pipe {
    bore: Bore::Small,
    wrap: Wrap::Bare,
};
const LARGE_BARE: Pipe = Pipe {
    bore: Bore::Large,
    wrap: Wrap::Bare,
};
const SMALL_VACUUM: Pipe = Pipe {
    bore: Bore::Small,
    wrap: Wrap::Vacuum,
};

fn straight_pipe(pipes: &mut BTreeMap<Cell, Pipe>, from: i64, to: i64, y: i64, pipe: Pipe) {
    for x in from..=to {
        pipes.insert([x, y, 0], pipe);
    }
}

fn src(at: Cell, grade: Grade, capacity: u64) -> Source {
    Source {
        at,
        grade,
        capacity,
    }
}

fn load(at: Cell, grade: Grade, demand: u64, priority: u8) -> Load {
    Load {
        at,
        grade,
        demand,
        priority,
    }
}

#[test]
fn empty_inputs_and_zero_demand_loads() {
    let empty = solve(&BTreeMap::new(), &[], &[]);
    assert!(empty.loads.is_empty());
    assert!(empty.nets.is_empty());

    let mut pipes = BTreeMap::new();
    straight_pipe(&mut pipes, 0, 2, 0, SMALL_BARE);
    let sources = [
        src([0, 1, 0], Grade::Chilled, 500),
        src([2, 1, 0], Grade::Brine, 500),
    ];
    let loads = [
        load([100, 100, 100], Grade::Helium, 0, 0),
        load([1, 1, 0], Grade::Chilled, 0, 1),
    ];
    let out = solve(&pipes, &sources, &loads);
    for supply in &out.loads {
        assert_eq!(
            (supply.granted, supply.permille, supply.short),
            (0, 1000, None)
        );
    }
    let net = &out.nets[0];
    assert_eq!(out.nets.len(), 1);
    assert_eq!(
        (net.grade, net.capacity, net.leak, net.demand, net.granted),
        (None, 0, 0, 0, 0)
    );
}

#[test]
fn grade_leak_scaling_and_line_demand_saturation() {
    let grades = [
        Grade::CoolingWater,
        Grade::Chilled,
        Grade::Brine,
        Grade::Nitrogen,
        Grade::Helium,
    ];
    let wraps = [Wrap::Bare, Wrap::Insulated, Wrap::Vacuum];
    for grade in grades {
        for wrap in wraps {
            let small = Pipe {
                bore: Bore::Small,
                wrap,
            };
            let large = Pipe {
                bore: Bore::Large,
                wrap,
            };
            assert_eq!(small.leak(grade), grade.leak_per_cell(wrap));
            assert_eq!(large.leak(grade), small.leak(grade) * 2);
            if grade == Grade::CoolingWater {
                assert_eq!((small.leak(grade), large.leak(grade)), (0, 0));
            }
        }
    }
    assert_eq!(Grade::Helium.line_demand(Wrap::Bare, u64::MAX), u64::MAX);
    assert_eq!(Grade::CoolingWater.line_demand(Wrap::Bare, u64::MAX), 0);
}

#[test]
fn leak_exhausting_capacity_yields_zero_supply_and_conserves_cooling_water() {
    let mut pipes = BTreeMap::new();
    straight_pipe(&mut pipes, 0, 9, 0, SMALL_BARE);
    let out = solve(
        &pipes,
        &[src([0, 1, 0], Grade::Helium, 1_000)],
        &[load([9, 1, 0], Grade::Helium, 100, 0)],
    );
    // 10 cells * 200 leak = 2_000 > capped capacity 1_000.
    assert_eq!(
        (out.nets[0].capacity, out.nets[0].leak, out.nets[0].granted),
        (1_000, 2_000, 0)
    );
    assert_eq!(
        (
            out.loads[0].granted,
            out.loads[0].permille,
            out.loads[0].short
        ),
        (0, 0, Some(Short::Supply))
    );

    let water = solve(
        &pipes,
        &[src([0, 1, 0], Grade::CoolingWater, 1_000)],
        &[
            load([3, 1, 0], Grade::CoolingWater, 400, 0),
            load([9, 1, 0], Grade::CoolingWater, 600, 0),
        ],
    );
    assert_eq!((water.nets[0].leak, water.nets[0].granted), (0, 1_000));
    assert_eq!((water.loads[0].granted, water.loads[1].granted), (400, 600));
}

#[test]
fn multiple_sources_sum_with_outlet_caps_and_ignore_source_order() {
    let mut pipes = BTreeMap::new();
    straight_pipe(&mut pipes, 0, 5, 0, SMALL_VACUUM);
    let mut sources = [
        src([0, 1, 0], Grade::Nitrogen, 5_000), // capped to Small flow = 1_000
        src([5, 1, 0], Grade::Nitrogen, 600),
        src([50, 50, 50], Grade::Helium, 9_000), // detached source, ignored
    ];
    let loads = [
        load([2, 1, 0], Grade::Nitrogen, 800, 0),
        load([3, 1, 0], Grade::Nitrogen, 800, 0),
    ];
    let first = solve(&pipes, &sources, &loads);
    // 1_000 + 600 = 1_600 capacity; 6 cells * 2 leak = 12; available = 1_588.
    assert_eq!(
        (
            first.nets[0].capacity,
            first.nets[0].leak,
            first.nets[0].demand
        ),
        (1_600, 12, 1_600)
    );
    let sum_granted: u64 = first.loads.iter().map(|s| s.granted).sum();
    assert_eq!(sum_granted, first.nets[0].granted);
    assert!(first.nets[0].granted <= 1_588);

    sources.reverse();
    assert_eq!(first, solve(&pipes, &sources, &loads));
}

#[test]
fn load_on_pipe_and_multi_net_selection_with_negative_extreme_coords() {
    let mut pipes = BTreeMap::new();
    let min = i64::MIN;
    // Net A at y = 0 (Brine), Net B at y = 2 (Chilled).
    straight_pipe(&mut pipes, min, min + 1, 0, SMALL_BARE);
    straight_pipe(&mut pipes, min, min + 1, 2, SMALL_BARE);
    let sources = [
        src([min, 0, 0], Grade::Brine, 500),
        src([min, 3, 0], Grade::Chilled, 500),
    ];
    // Load at [min + 1, 1, 0] touches both nets; it must pick Net B (Chilled).
    let loads = [
        load([min + 1, 1, 0], Grade::Chilled, 200, 0),
        load([min + 1, 0, 0], Grade::Brine, 150, 0),
    ];
    let out = solve(&pipes, &sources, &loads);
    assert_eq!(out.nets.len(), 2);
    assert!(out.nets[0].first < out.nets[1].first);
    assert_eq!(out.nets[0].first, [min, 0, 0]);
    assert_eq!(out.nets[1].first, [min, 2, 0]);
    assert_eq!((out.loads[0].granted, out.loads[0].short), (200, None));
    assert_eq!((out.loads[1].granted, out.loads[1].short), (150, None));
    assert_eq!((out.nets[0].granted, out.nets[1].granted), (150, 200));
}

#[test]
fn bore_contention_caps_shared_bottleneck_and_reports_short_reason() {
    let mut pipes = BTreeMap::new();
    straight_pipe(&mut pipes, 0, 1, 0, LARGE_BARE);
    pipes.insert([2, 0, 0], SMALL_BARE); // bottleneck: flow = 1_000
    straight_pipe(&mut pipes, 3, 4, 0, LARGE_BARE);
    let out = solve(
        &pipes,
        &[src([0, 1, 0], Grade::CoolingWater, 4_000)],
        &[
            load([3, 1, 0], Grade::CoolingWater, 800, 0),
            load([4, 1, 0], Grade::CoolingWater, 800, 0),
        ],
    );
    // Demand 1_600 <= capacity 4_000, so each share is 800; second hits remaining 200 on [2, 0, 0].
    assert_eq!((out.loads[0].granted, out.loads[0].short), (800, None));
    assert_eq!(
        (
            out.loads[1].granted,
            out.loads[1].permille,
            out.loads[1].short
        ),
        (200, 250, Some(Short::Bore))
    );
    assert_eq!(out.nets[0].granted, 1_000);
}

#[test]
fn duty_clamping_zero_permille_roundtrip_and_large_dt() {
    let mut duty = Duty::from_rest(1_375);
    assert_eq!(duty.rest(), 375);
    assert_eq!(duty.advance(100, 0), 0);
    assert_eq!(duty.rest(), 375);

    assert_eq!(duty.advance(1_000, 2_500), 1_000);
    assert_eq!(duty.rest(), 375);

    let mut clean = Duty::default();
    let a = clean.advance(10, 333);
    let mut restored = Duty::from_rest(clean.rest());
    let b = restored.advance(20, 333);
    let mut uninterrupted = Duty::default();
    let total = uninterrupted.advance(30, 333);
    assert_eq!(a + b, total);
    assert_eq!(restored, uninterrupted);

    let mut huge = Duty::default();
    assert_eq!(huge.advance(u64::MAX, 1_000), u64::MAX);
    assert_eq!(huge.rest(), 0);
}
