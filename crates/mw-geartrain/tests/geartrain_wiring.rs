//! 齿轮传动网络跨模块契约与边界条件的集成接线测试。

use mw_coord::Coord;
use mw_geartrain::{
    solve, Axis, Cell, Fault, Part, Side, Solved, LARGE_PITCH_RADIUS, LARGE_TEETH, MAX_RPM,
    RPM_EPS, SMALL_PITCH_RADIUS, SMALL_TEETH,
};
use std::collections::BTreeMap;

fn cell(x: Coord, y: Coord, z: Coord) -> Cell {
    [x, y, z]
}

fn src(rpm: f64, capacity: f64) -> Part {
    Part::Source { rpm, capacity }
}

fn load(impact: f64) -> Part {
    Part::Load { impact }
}

fn solve_slice(parts: &[(Cell, Part)]) -> Solved {
    solve(&parts.iter().copied().collect::<BTreeMap<_, _>>())
}

#[test]
fn axis_side_part_and_fault_metadata_invariants() {
    assert_eq!(Axis::ALL, [Axis::X, Axis::Y, Axis::Z]);
    for (idx, axis) in Axis::ALL.into_iter().enumerate() {
        assert_eq!(axis.index(), idx);
        assert_eq!(Axis::from_index(idx), Some(axis));
        let (u, v) = axis.plane_axes();
        assert!(u != axis && v != axis && u != v);
    }
    assert_eq!(Axis::from_index(3), None);
    assert_eq!(Axis::from_index(usize::MAX), None);

    assert_eq!(Side::ALL.len(), 6);
    for side in Side::ALL {
        assert_eq!(side.opposite().opposite(), side);
        assert_eq!(side.sign() * side.opposite().sign(), -1.0);
        assert_ne!(side, side.opposite());
    }

    assert_eq!(Part::Small(Axis::X).teeth(), Some(SMALL_TEETH));
    assert_eq!(Part::Large(Axis::Y).teeth(), Some(LARGE_TEETH));
    assert_eq!(
        Part::Small(Axis::X).pitch_radius(),
        Some(SMALL_PITCH_RADIUS)
    );
    assert_eq!(
        Part::Large(Axis::Y).pitch_radius(),
        Some(LARGE_PITCH_RADIUS)
    );
    let corner = Part::Corner(Side::new(Axis::X, true), Side::new(Axis::Z, false));
    for non_gear in [Part::Shaft(Axis::X), corner, src(16.0, 64.0), load(2.0)] {
        assert_eq!(non_gear.teeth(), None);
        assert_eq!(non_gear.pitch_radius(), None);
    }

    assert!(Part::Shaft(Axis::Z).has_port(Side::new(Axis::Z, true)));
    assert!(!Part::Shaft(Axis::Z).has_port(Side::new(Axis::X, true)));
    assert!(corner.has_port(Side::new(Axis::X, true)));
    assert!(corner.has_port(Side::new(Axis::Z, false)));
    assert!(!corner.has_port(Side::new(Axis::Y, true)));
    let bad_corner = Part::Corner(Side::new(Axis::Y, true), Side::new(Axis::Y, true));
    assert!(!bad_corner.is_valid());
    assert!(!bad_corner.has_port(Side::new(Axis::Y, true)));

    for side in Side::ALL {
        assert!(src(1.0, 1.0).has_port(side));
        assert!(load(1.0).has_port(side));
    }

    assert!(Fault::Jam < Fault::Crowded);
    assert!(Fault::Crowded < Fault::TooFast);
    assert!(Fault::TooFast < Fault::Overload);
    assert_eq!(Fault::Jam.as_key(), "jam");
    assert_eq!(Fault::Crowded.as_key(), "crowded");
    assert_eq!(Fault::TooFast.as_key(), "too_fast");
    assert_eq!(Fault::Overload.as_key(), "overload");
}

#[test]
fn adjacent_machines_do_not_connect_and_loads_terminate_flow() {
    let pair_sources = solve_slice(&[
        (cell(0, 0, 0), src(16.0, 64.0)),
        (cell(1, 0, 0), src(-32.0, 128.0)),
    ]);
    assert_eq!(pair_sources.trains.len(), 2);
    assert!(pair_sources.trains.iter().all(|t| t.is_running()));
    assert_eq!(pair_sources.effective_rpm(cell(0, 0, 0)), 16.0);
    assert_eq!(pair_sources.effective_rpm(cell(1, 0, 0)), -32.0);

    let direct_load = solve_slice(&[(cell(0, 0, 0), src(16.0, 64.0)), (cell(1, 0, 0), load(4.0))]);
    assert_eq!(direct_load.trains.len(), 1);
    assert!(direct_load.trains[0].loads.is_empty());
    assert_eq!(direct_load.trains[0].demand, 0.0);
    assert!(direct_load.train_of(cell(1, 0, 0)).is_none());
    assert_eq!(direct_load.effective_rpm(cell(1, 0, 0)), 0.0);

    let chained_loads = solve_slice(&[
        (cell(0, 0, 0), src(16.0, 512.0)),
        (cell(0, 0, 1), Part::Shaft(Axis::Z)),
        (cell(0, 0, 2), load(3.0)),
        (cell(0, 0, 3), Part::Shaft(Axis::Z)),
        (cell(0, 0, 4), load(5.0)),
    ]);
    assert_eq!(chained_loads.trains[0].loads, vec![cell(0, 0, 2)]);
    assert_eq!(chained_loads.trains[0].demand, 48.0);
    assert!(!chained_loads.cells.contains_key(&cell(0, 0, 3)));
    assert!(!chained_loads.cells.contains_key(&cell(0, 0, 4)));
}

#[test]
fn shared_load_belongs_to_first_train_without_jamming_second() {
    let got = solve_slice(&[
        (cell(0, 0, 0), src(16.0, 512.0)),
        (cell(0, 0, 1), Part::Shaft(Axis::Z)),
        (cell(0, 0, 2), load(4.0)),
        (cell(0, 0, 3), Part::Shaft(Axis::Z)),
        (cell(0, 0, 4), src(-24.0, 512.0)),
    ]);
    assert_eq!(got.trains.len(), 2);
    assert!(got.trains[0].is_running());
    assert!(got.trains[1].is_running());
    assert_eq!(got.trains[0].loads, vec![cell(0, 0, 2)]);
    assert!(got.trains[1].loads.is_empty());
    assert_eq!(got.trains[0].demand, 64.0);
    assert_eq!(got.trains[1].demand, 0.0);
    assert_eq!(got.cells[&cell(0, 0, 2)].train, 0);
}

#[test]
fn fault_priority_and_invalid_inputs_are_enforced() {
    let bad_sources = [
        src(f64::NAN, 64.0),
        src(f64::INFINITY, 64.0),
        src(16.0, -1.0),
        src(16.0, f64::INFINITY),
    ];
    for bad in bad_sources {
        assert!(!bad.is_valid());
        let got = solve_slice(&[(cell(0, 0, 0), bad), (cell(0, 0, 1), Part::Shaft(Axis::Z))]);
        assert_eq!(got.trains[0].fault, Some(Fault::Jam));
        assert_eq!(got.trains[0].sources, vec![cell(0, 0, 0)]);
        assert_eq!(got.effective_rpm(cell(0, 0, 0)), 0.0);
        assert!(!got.cells.contains_key(&cell(0, 0, 1)));
    }

    assert!(!load(-0.5).is_valid());
    assert!(!load(f64::INFINITY).is_valid());

    // Crowded + TooFast + Overload in one train -> Crowded wins.
    let crowded_and_fast = solve_slice(&[
        (cell(0, 0, 1), src(MAX_RPM, 1.0)),
        (cell(0, 0, 0), Part::Large(Axis::Z)),
        (cell(1, 0, 0), Part::Small(Axis::Z)),
        (cell(1, 1, 0), Part::Small(Axis::Z)),
        (cell(1, 1, -1), load(100.0)),
    ]);
    assert_eq!(crowded_and_fast.trains[0].fault, Some(Fault::Crowded));

    // Jam beats Crowded when a conflicting source shares the train.
    let jam_beats_crowded = solve_slice(&[
        (cell(0, 0, 1), src(16.0, 512.0)),
        (cell(0, 0, 0), Part::Large(Axis::Z)),
        (cell(1, 0, 0), Part::Small(Axis::Z)),
        (cell(0, 0, -1), src(-16.0, 512.0)),
    ]);
    assert_eq!(jam_beats_crowded.trains[0].fault, Some(Fault::Jam));
}

#[test]
fn zero_capacity_negative_speed_and_ratio_conservation() {
    let zero_cap_idle = solve_slice(&[
        (cell(0, 0, 0), src(16.0, 0.0)),
        (cell(0, 0, 1), Part::Shaft(Axis::Z)),
        (cell(0, 0, 2), load(0.0)),
    ]);
    assert!(zero_cap_idle.trains[0].is_running());
    assert_eq!(zero_cap_idle.trains[0].load_ratio(), None);

    let zero_cap_loaded = solve_slice(&[
        (cell(0, 0, 0), src(16.0, 0.0)),
        (cell(0, 0, 1), Part::Shaft(Axis::Z)),
        (cell(0, 0, 2), load(1.0)),
    ]);
    assert_eq!(zero_cap_loaded.trains[0].fault, Some(Fault::Overload));

    let neg_cap = solve_slice(&[
        (cell(0, 0, 0), src(-MAX_RPM, 512.0)),
        (cell(0, 0, 1), Part::Shaft(Axis::Z)),
    ]);
    assert!(neg_cap.trains[0].is_running());
    assert_eq!(neg_cap.effective_rpm(cell(0, 0, 1)), -MAX_RPM);

    let neg_over = solve_slice(&[
        (cell(0, 0, 0), src(-MAX_RPM - 0.1, 512.0)),
        (cell(0, 0, 1), Part::Shaft(Axis::Z)),
    ]);
    assert_eq!(neg_over.trains[0].fault, Some(Fault::TooFast));

    // Ratio and demand conservation on X/Y axes through corner and large->small mesh.
    let src_rpm = -12.0;
    let impact = 3.5;
    let got = solve_slice(&[
        (cell(0, 0, 0), src(src_rpm, 100.0)),
        (cell(1, 0, 0), Part::Large(Axis::X)),
        (cell(1, 1, 1), Part::Small(Axis::X)),
        (
            cell(2, 1, 1),
            Part::Corner(Side::new(Axis::Y, true), Side::new(Axis::X, false)),
        ),
        (cell(2, 2, 1), Part::Shaft(Axis::Y)),
        (cell(2, 3, 1), load(impact)),
    ]);
    assert!(got.trains[0].is_running());
    let small_rpm = got.effective_rpm(cell(1, 1, 1));
    assert!((small_rpm - (-src_rpm * 2.0)).abs() < RPM_EPS);
    let load_rpm = got.effective_rpm(cell(2, 3, 1));
    assert!((load_rpm.abs() - (src_rpm.abs() * 2.0)).abs() < RPM_EPS);
    assert!((got.trains[0].demand - impact * load_rpm.abs()).abs() < RPM_EPS);
}

#[test]
fn non_meshing_gears_wraparound_coords_and_determinism() {
    // Diagonal small gears and perpendicular axes do not mesh or crowd.
    let non_mesh = solve_slice(&[
        (cell(0, 0, 1), src(16.0, 64.0)),
        (cell(0, 0, 0), Part::Small(Axis::Z)),
        (cell(1, 1, 0), Part::Small(Axis::Z)),
        (cell(1, 0, 0), Part::Small(Axis::X)),
    ]);
    assert!(non_mesh.trains[0].is_running());
    assert!(!non_mesh.cells.contains_key(&cell(1, 1, 0)));
    assert!(!non_mesh.cells.contains_key(&cell(1, 0, 0)));

    // 64-bit Coord wraparound across Coord::MAX -> Coord::MIN on X and Z.
    let wrapped = solve_slice(&[
        (cell(Coord::MAX, 0, Coord::MIN), src(16.0, 128.0)),
        (cell(Coord::MIN, 0, Coord::MIN), Part::Shaft(Axis::X)),
        (cell(Coord::MIN + 1, 0, Coord::MIN), load(2.0)),
        (cell(Coord::MAX, 0, Coord::MAX), Part::Shaft(Axis::Z)),
    ]);
    assert!(wrapped.trains[0].is_running());
    assert_eq!(wrapped.trains[0].demand, 32.0);
    assert_eq!(wrapped.effective_rpm(cell(Coord::MIN, 0, Coord::MIN)), 16.0);
    assert_eq!(wrapped.effective_rpm(cell(Coord::MAX, 0, Coord::MAX)), 16.0);

    // Deterministic output independent of insertion order.
    let layout = [
        (cell(0, 0, 1), src(16.0, 256.0)),
        (cell(0, 0, 0), Part::Large(Axis::Z)),
        (cell(1, 1, 0), Part::Small(Axis::Z)),
        (cell(1, 2, 0), Part::Small(Axis::Z)),
        (cell(1, 2, -1), load(4.0)),
    ];
    let forward = solve_slice(&layout);
    let mut reversed = layout;
    reversed.reverse();
    let backward = solve_slice(&reversed);
    assert_eq!(forward, backward);
}
