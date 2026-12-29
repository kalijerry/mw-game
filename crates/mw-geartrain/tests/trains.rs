//! 齿轮传动网络解算契约的独立验收测试。

use mw_coord::coord;
use mw_geartrain::{
    solve, Axis, Cell, Fault, Part, Side, Solved, LARGE_TEETH, MAX_RPM, RPM_EPS, SMALL_TEETH,
};
use std::collections::BTreeMap;

const WHEEL: Part = Part::Source {
    rpm: 16.0,
    capacity: 512.0,
};
const CRUSHER: Part = Part::Load { impact: 8.0 };

fn cell(x: i64, y: i64, z: i64) -> Cell {
    [x, y, z]
}

fn run(parts: &[(Cell, Part)]) -> Solved {
    solve(&parts.iter().copied().collect::<BTreeMap<_, _>>())
}

#[test]
fn large_to_small_doubles_speed_and_neighbours_counter_rotate() {
    let got = run(&[
        (cell(0, 0, 1), WHEEL),
        (cell(0, 0, 0), Part::Large(Axis::Z)),
        (cell(1, 1, 0), Part::Small(Axis::Z)),
        (cell(2, 1, 0), Part::Small(Axis::Z)),
        (cell(2, 2, 0), Part::Small(Axis::Z)),
    ]);
    assert_eq!(got.effective_rpm(cell(0, 0, 0)), 16.0);
    assert_eq!(got.effective_rpm(cell(1, 1, 0)), -32.0);
    assert_eq!(got.effective_rpm(cell(2, 1, 0)), 32.0);
    assert_eq!(got.effective_rpm(cell(2, 2, 0)), -32.0);
    assert!(got.trains[0].is_running());
}

#[test]
fn small_to_large_halves_speed() {
    let got = run(&[
        (cell(0, 0, 1), WHEEL),
        (cell(0, 0, 0), Part::Small(Axis::Z)),
        (cell(1, 1, 0), Part::Large(Axis::Z)),
    ]);
    assert_eq!(got.effective_rpm(cell(0, 0, 0)), 16.0);
    assert_eq!(got.effective_rpm(cell(1, 1, 0)), -8.0);
    assert_eq!(got.trains[0].fault, None);
}

#[test]
fn meshed_teeth_stay_in_gaps_across_game_time() {
    let got = run(&[
        (cell(0, 0, 1), WHEEL),
        (cell(0, 0, 0), Part::Large(Axis::Z)),
        (cell(1, 1, 0), Part::Small(Axis::Z)),
        (cell(1, 2, 0), Part::Small(Axis::Z)),
        (cell(2, 2, 0), Part::Small(Axis::Z)),
    ]);
    for t in [0.0, 0.37, 12.5, 97.25] {
        let tooth =
            |p: Cell, turn: f64, n: u16| (turn - got.cells[&p].angle_turns(t)) * f64::from(n);
        let pair_diag =
            tooth(cell(0, 0, 0), 0.125, LARGE_TEETH) + tooth(cell(1, 1, 0), 0.625, SMALL_TEETH);
        let pair_up =
            tooth(cell(1, 1, 0), 0.25, SMALL_TEETH) + tooth(cell(1, 2, 0), 0.75, SMALL_TEETH);
        let pair_right =
            tooth(cell(1, 2, 0), 0.0, SMALL_TEETH) + tooth(cell(2, 2, 0), 0.5, SMALL_TEETH);
        for sum in [pair_diag, pair_up, pair_right] {
            assert!((sum.rem_euclid(1.0) - 0.5).abs() < 1e-9, "t={t}, sum={sum}");
        }
    }
}

#[test]
fn corner_turns_axis_ninety_degrees_and_drives_machine() {
    let back = Side::new(Axis::Z, true);
    let right = Side::new(Axis::X, true);
    let got = run(&[
        (cell(0, 0, 1), WHEEL),
        (cell(0, 0, 0), Part::Corner(back, right)),
        (cell(1, 0, 0), Part::Shaft(Axis::X)),
        (cell(2, 0, 0), CRUSHER),
    ]);
    assert_eq!(got.cells[&cell(1, 0, 0)].rpm, -16.0);
    assert_eq!(got.trains[0].demand, 128.0);
    assert_eq!(got.trains[0].loads, vec![cell(2, 0, 0)]);
    assert_eq!(got.trains[0].load_ratio(), Some(0.25));

    // 从负 Z 面入轴、正 X 面出轴时，物理右手定则保持一致。
    let neg_back = Side::new(Axis::Z, false);
    let flipped = run(&[
        (cell(0, 0, -1), WHEEL),
        (cell(0, 0, 0), Part::Corner(neg_back, right)),
        (cell(1, 0, 0), Part::Shaft(Axis::X)),
    ]);
    assert_eq!(flipped.cells[&cell(1, 0, 0)].rpm, 16.0);
}

#[test]
fn overload_stops_the_whole_train_while_exact_capacity_runs() {
    let exact = run(&[
        (cell(0, 0, 1), WHEEL),
        (cell(0, 0, 0), Part::Large(Axis::Z)),
        (cell(1, 1, 0), Part::Small(Axis::Z)),
        (cell(2, 1, 0), Part::Small(Axis::Z)),
        (cell(1, 1, -1), CRUSHER),
        (cell(2, 1, -1), CRUSHER),
    ]);
    assert_eq!(exact.trains[0].demand, 512.0);
    assert_eq!(exact.trains[0].fault, None);

    let overloaded = run(&[
        (cell(0, 0, 1), WHEEL),
        (cell(0, 0, 0), Part::Large(Axis::Z)),
        (cell(1, 1, 0), Part::Small(Axis::Z)),
        (cell(2, 1, 0), Part::Small(Axis::Z)),
        (cell(3, 1, 0), Part::Small(Axis::Z)),
        (cell(1, 1, -1), CRUSHER),
        (cell(2, 1, -1), CRUSHER),
        (cell(3, 1, -1), CRUSHER),
    ]);
    assert_eq!(overloaded.trains[0].demand, 768.0);
    assert_eq!(overloaded.trains[0].fault, Some(Fault::Overload));
    assert_eq!(overloaded.effective_rpm(cell(0, 0, 0)), 0.0);
    assert_eq!(Fault::Overload.as_key(), "overload");
}

#[test]
fn even_loop_runs_and_odd_conflict_jams() {
    let square = run(&[
        (cell(0, 0, 1), WHEEL),
        (cell(0, 0, 0), Part::Small(Axis::Z)),
        (cell(1, 0, 0), Part::Small(Axis::Z)),
        (cell(1, 1, 0), Part::Small(Axis::Z)),
        (cell(0, 1, 0), Part::Small(Axis::Z)),
    ]);
    assert_eq!(square.trains[0].fault, None);
    assert_eq!(square.cells[&cell(0, 0, 0)].rpm, 16.0);
    assert_eq!(square.cells[&cell(1, 0, 0)].rpm, -16.0);
    assert_eq!(square.cells[&cell(1, 1, 0)].rpm, 16.0);
    assert_eq!(square.cells[&cell(0, 1, 0)].rpm, -16.0);

    let jam = run(&[
        (cell(0, 0, 1), WHEEL),
        (cell(0, 0, 0), Part::Large(Axis::Z)),
        (cell(1, 1, 0), Part::Small(Axis::Z)),
        (cell(2, 1, 0), Part::Small(Axis::Z)),
        (cell(2, 1, 1), Part::Shaft(Axis::Z)),
        (cell(2, 1, 2), WHEEL),
    ]);
    assert_eq!(jam.trains[0].fault, Some(Fault::Jam));
}

#[test]
fn large_gear_crowds_orthogonally_and_diagonally_with_another_large() {
    let ortho = run(&[
        (cell(0, 0, 1), WHEEL),
        (cell(0, 0, 0), Part::Large(Axis::Z)),
        (cell(1, 0, 0), Part::Small(Axis::Z)),
    ]);
    assert_eq!(ortho.trains[0].fault, Some(Fault::Crowded));

    let two_large = run(&[
        (cell(0, 0, 1), WHEEL),
        (cell(0, 0, 0), Part::Large(Axis::Z)),
        (cell(1, 1, 0), Part::Large(Axis::Z)),
    ]);
    assert_eq!(two_large.trains[0].fault, Some(Fault::Crowded));
}

#[test]
fn speed_at_cap_runs_and_above_cap_stops() {
    let at_cap = run(&[
        (
            cell(0, 0, 1),
            Part::Source {
                rpm: MAX_RPM,
                capacity: 100.0,
            },
        ),
        (cell(0, 0, 0), Part::Shaft(Axis::Z)),
    ]);
    assert_eq!(at_cap.trains[0].fault, None);

    let fast = run(&[
        (cell(0, 0, 1), WHEEL),
        (cell(0, 0, 0), Part::Large(Axis::Z)),
        (cell(1, 1, 0), Part::Small(Axis::Z)),
        (cell(1, 1, 1), Part::Large(Axis::Z)),
        (cell(2, 2, 1), Part::Small(Axis::Z)),
        (cell(2, 2, 2), Part::Large(Axis::Z)),
        (cell(3, 3, 2), Part::Small(Axis::Z)),
        (cell(3, 3, 3), Part::Large(Axis::Z)),
        (cell(4, 4, 3), Part::Small(Axis::Z)),
        (cell(4, 4, 4), Part::Large(Axis::Z)),
        (cell(5, 5, 4), Part::Small(Axis::Z)),
    ]);
    assert_eq!(fast.trains[0].fault, Some(Fault::TooFast));
    assert!((fast.cells[&cell(5, 5, 4)].rpm.abs() - 512.0).abs() < RPM_EPS);
}

#[test]
fn multiple_sources_sum_capacity_and_isolated_parts_are_omitted() {
    let got = run(&[
        (cell(0, 0, 0), WHEEL),
        (cell(0, 0, 1), Part::Shaft(Axis::Z)),
        (
            cell(0, 0, 2),
            Part::Source {
                rpm: 16.0,
                capacity: 256.0,
            },
        ),
        (cell(10, 0, 0), Part::Small(Axis::Y)),
    ]);
    assert_eq!(got.trains.len(), 1);
    assert_eq!(got.trains[0].capacity, 768.0);
    assert_eq!(got.trains[0].fault, None);
    assert!(!got.cells.contains_key(&cell(10, 0, 0)));
}

#[test]
fn works_at_64_bit_coords_and_handles_invalid_parts_without_panic() {
    let base = 10_000_000_000_i64;
    let got = run(&[
        ([base, coord(64), -base], WHEEL),
        ([base, coord(64), -base + 1], Part::Shaft(Axis::Z)),
        ([base, coord(64), -base + 2], CRUSHER),
    ]);
    assert_eq!(got.trains[0].fault, None);
    assert_eq!(got.trains[0].demand, 128.0);

    let bad_corner = Part::Corner(Side::new(Axis::X, false), Side::new(Axis::X, true));
    assert!(!bad_corner.is_valid());
    let bad = run(&[
        (cell(0, 0, 0), WHEEL),
        (cell(1, 0, 0), bad_corner),
        (cell(0, 1, 0), Part::Load { impact: f64::NAN }),
    ]);
    assert_eq!(bad.trains[0].fault, Some(Fault::Jam));
}

#[test]
fn long_chain_of_1026_parts_solves_deterministically() {
    let mut parts = BTreeMap::new();
    parts.insert(cell(0, 0, 0), WHEEL);
    for i in 1..=1024_i64 {
        parts.insert(cell(0, 0, i), Part::Shaft(Axis::Z));
    }
    parts.insert(cell(0, 0, 1025), CRUSHER);
    let got = solve(&parts);
    assert_eq!(got.cells.len(), 1026);
    assert_eq!(got.trains[0].fault, None);
    assert_eq!(got.trains[0].demand, 128.0);
}
