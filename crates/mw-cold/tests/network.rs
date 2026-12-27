//! 期望值按 `Grade`、`Pipe` 文档里的漏冷和流量手算。

use mw_cold::{solve, Bore, Cell, Duty, Grade, Load, Pipe, Short, Source, Wrap};
use std::collections::BTreeMap;

const BARE: Pipe = Pipe {
    bore: Bore::Small,
    wrap: Wrap::Bare,
};

/// x 从 `from` 到 `to`（含两端）的一段直管。
fn run(pipes: &mut BTreeMap<Cell, Pipe>, from: i64, to: i64, pipe: Pipe) {
    for x in from..=to {
        pipes.insert([x, 0, 0], pipe);
    }
}

fn source(x: i64, grade: Grade, capacity: u64) -> Source {
    Source {
        at: [x, 1, 0],
        grade,
        capacity,
    }
}

fn load(x: i64, demand: u64, priority: u8) -> Load {
    Load {
        at: [x, 1, 0],
        grade: Grade::Chilled,
        demand,
        priority,
    }
}

#[test]
fn a_long_bare_run_loses_more_than_a_short_or_insulated_one() {
    let got = |cells: i64, wrap| {
        let mut pipes = BTreeMap::new();
        run(
            &mut pipes,
            1,
            cells,
            Pipe {
                bore: Bore::Small,
                wrap,
            },
        );
        let out = solve(
            &pipes,
            &[source(1, Grade::Chilled, 800)],
            &[load(cells, 800, 0)],
        );
        out.loads[0].permille
    };
    // 每格裸管漏 5、保温漏 1：800 - 100×5 = 300。
    assert_eq!(got(100, Wrap::Bare), 375);
    assert_eq!(got(100, Wrap::Insulated), 875);
    assert_eq!(got(10, Wrap::Bare), 937);
}

#[test]
fn a_bigger_station_needs_a_bigger_pipe() {
    let got = |bore| {
        let mut pipes = BTreeMap::new();
        run(
            &mut pipes,
            1,
            10,
            Pipe {
                bore,
                wrap: Wrap::Insulated,
            },
        );
        let out = solve(
            &pipes,
            &[source(1, Grade::Chilled, 3_000)],
            &[load(10, 2_000, 0)],
        );
        out.loads[0]
    };
    let small = got(Bore::Small);
    assert_eq!((small.granted, small.short), (990, Some(Short::Supply)));
    let large = got(Bore::Large);
    assert_eq!((large.granted, large.short), (2_000, None));
}

#[test]
fn a_narrow_neck_limits_what_passes_through() {
    let mut pipes = BTreeMap::new();
    let wide = Pipe {
        bore: Bore::Large,
        wrap: Wrap::Bare,
    };
    run(&mut pipes, 1, 3, wide);
    run(&mut pipes, 4, 4, BARE);
    run(&mut pipes, 5, 6, wide);
    let out = solve(
        &pipes,
        &[source(1, Grade::Chilled, 4_000)],
        &[load(2, 1_500, 0), load(6, 1_500, 0)],
    );
    assert_eq!(out.loads[0].permille, 1000);
    assert_eq!(out.loads[1].granted, 1_000);
    assert_eq!(out.loads[1].short, Some(Short::Bore));
}

#[test]
fn priority_goes_first_and_equals_share_in_proportion() {
    let mut pipes = BTreeMap::new();
    run(&mut pipes, 1, 4, BARE);
    let sources = [source(1, Grade::Chilled, 620)];
    let mut loads = vec![load(2, 300, 1), load(3, 400, 0), load(4, 100, 1)];
    // 可供 620 - 4×5 = 600：零级拿满 400，剩 200 按 3:1 分。
    let out = solve(&pipes, &sources, &loads);
    let granted: Vec<u64> = out.loads.iter().map(|s| s.granted).collect();
    assert_eq!(granted, [150, 400, 50]);
    assert_eq!(out.nets[0].leak, 20);
    assert_eq!((out.nets[0].demand, out.nets[0].granted), (800, 600));
    loads.reverse();
    let again = solve(&pipes, &sources, &loads);
    let reversed: Vec<u64> = again.loads.iter().rev().map(|s| s.granted).collect();
    assert_eq!(reversed, granted);
}

#[test]
fn grades_do_not_share_a_pipe() {
    let mut pipes = BTreeMap::new();
    run(&mut pipes, 1, 4, BARE);
    let sources = [source(1, Grade::Chilled, 500), source(4, Grade::Brine, 500)];
    let out = solve(&pipes, &sources, &[load(2, 10, 0), load(9, 10, 0)]);
    assert_eq!(out.loads[0].short, Some(Short::Mixed));
    assert_eq!(out.loads[1].short, Some(Short::NoPipe));
    let brine_only = solve(&pipes, &sources[1..], &[load(2, 10, 0)]);
    assert_eq!(brine_only.loads[0].short, Some(Short::NoSource));
}

#[test]
fn separate_runs_are_separate_nets_at_the_far_edge_of_the_world() {
    let mut pipes = BTreeMap::new();
    let edge = i64::MAX;
    run(&mut pipes, edge - 1, edge, BARE);
    run(&mut pipes, 1, 2, BARE);
    let out = solve(
        &pipes,
        &[source(edge, Grade::Chilled, 100)],
        &[load(edge - 1, 50, 0), load(2, 50, 0)],
    );
    assert_eq!(out.nets.len(), 2);
    assert_eq!(out.loads[0].permille, 1000);
    assert_eq!(out.loads[1].short, Some(Short::NoSource));
}

#[test]
fn derating_is_the_same_for_any_step_size() {
    let mut once = Duty::default();
    let whole = once.advance(10_000, 375);
    let mut many = Duty::default();
    let split: u64 =
        (0..10_000 / 7).map(|_| many.advance(7, 375)).sum::<u64>() + many.advance(10_000 % 7, 375);
    assert_eq!((whole, split), (3_750, 3_750));
    assert_eq!(once, many);
}

#[test]
fn a_cold_cable_needs_more_the_longer_it_is() {
    assert_eq!(Grade::Nitrogen.line_demand(Wrap::Vacuum, 50), 100);
    assert_eq!(Grade::Helium.line_demand(Wrap::Vacuum, 50), 300);
}
