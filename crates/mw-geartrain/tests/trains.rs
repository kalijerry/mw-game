use mw_geartrain::{solve, Axis, Cell, Fault, Part, Side};
use std::collections::BTreeMap;

const WHEEL: Part = Part::Source {
    rpm: 16.0,
    capacity: 512.0,
};
const CRUSHER: Part = Part::Load { impact: 8.0 };

fn c(x: i64, y: i64, z: i64) -> Cell {
    [x.into(), y.into(), z.into()]
}

fn run(parts: &[(Cell, Part)]) -> mw_geartrain::Solved {
    solve(&parts.iter().copied().collect::<BTreeMap<_, _>>())
}

#[test]
fn large_to_small_doubles_speed_and_neighbours_counter_rotate() {
    let got = run(&[
        (c(0, 0, 1), WHEEL),
        (c(0, 0, 0), Part::Large(Axis::Z)),
        (c(1, 1, 0), Part::Small(Axis::Z)),
        (c(2, 1, 0), Part::Small(Axis::Z)),
        (c(2, 2, 0), Part::Small(Axis::Z)),
    ]);
    let rpm = |p| got.cells[&p].rpm;
    assert_eq!(rpm(c(0, 0, 0)), 16.0);
    assert_eq!(rpm(c(1, 1, 0)), -32.0);
    assert_eq!(rpm(c(2, 1, 0)), 32.0);
    assert_eq!(rpm(c(2, 2, 0)), -32.0);
    assert_eq!(got.trains[0].fault, None);
}

/// 咬合点上两边的齿数相位之和是半个齿，即齿正好对着缝。
#[test]
fn meshed_teeth_fall_into_gaps() {
    let got = run(&[
        (c(0, 0, 1), WHEEL),
        (c(0, 0, 0), Part::Large(Axis::Z)),
        (c(1, 1, 0), Part::Small(Axis::Z)),
        (c(1, 2, 0), Part::Small(Axis::Z)),
    ]);
    let at = |p: Cell, turn: f64, n: f64| (turn - got.cells[&p].phase) * n;
    let sum = |v: f64| v.rem_euclid(1.0);
    let big = at(c(0, 0, 0), 0.125, 16.0) + at(c(1, 1, 0), 0.625, 8.0);
    assert!((sum(big) - 0.5).abs() < 1e-9, "{big}");
    let small = at(c(1, 1, 0), 0.25, 8.0) + at(c(1, 2, 0), 0.75, 8.0);
    assert!((sum(small) - 0.5).abs() < 1e-9, "{small}");
}

#[test]
fn a_corner_turns_the_axis_and_drives_a_machine() {
    let back = Side {
        axis: Axis::Z,
        positive: true,
    };
    let right = Side {
        axis: Axis::X,
        positive: true,
    };
    let got = run(&[
        (c(0, 0, 1), WHEEL),
        (c(0, 0, 0), Part::Corner(back, right)),
        (c(1, 0, 0), Part::Shaft(Axis::X)),
        (c(2, 0, 0), CRUSHER),
    ]);
    // 绕两个口朝外方向的转速相反。
    assert_eq!(got.cells[&c(1, 0, 0)].rpm, -16.0);
    assert_eq!(got.trains[0].demand, 128.0);
    assert_eq!(got.trains[0].loads, vec![c(2, 0, 0)]);
}

#[test]
fn too_many_machines_stop_the_whole_train() {
    let got = run(&[
        (c(0, 0, 1), WHEEL),
        (c(0, 0, 0), Part::Large(Axis::Z)),
        (c(1, 1, 0), Part::Small(Axis::Z)),
        (c(2, 1, 0), Part::Small(Axis::Z)),
        (c(3, 1, 0), Part::Small(Axis::Z)),
        (c(1, 1, -1), CRUSHER),
        (c(2, 1, -1), CRUSHER),
        (c(3, 1, -1), CRUSHER),
    ]);
    assert_eq!(got.trains[0].demand, 768.0);
    assert_eq!(got.trains[0].fault, Some(Fault::Overload));
}

#[test]
fn a_loop_with_an_odd_count_jams() {
    // 大齿轮同时经两条路带同一个零件，一路方向相反。
    let got = run(&[
        (c(0, 0, 1), WHEEL),
        (c(0, 0, 0), Part::Large(Axis::Z)),
        (c(1, 1, 0), Part::Small(Axis::Z)),
        (c(2, 1, 0), Part::Small(Axis::Z)),
        (c(2, 1, 1), Part::Shaft(Axis::Z)),
        (c(2, 1, 2), WHEEL),
    ]);
    assert_eq!(got.trains[0].fault, Some(Fault::Jam));
}

#[test]
fn gears_crowding_a_large_gear_jam() {
    let got = run(&[
        (c(0, 0, 1), WHEEL),
        (c(0, 0, 0), Part::Large(Axis::Z)),
        (c(1, 0, 0), Part::Small(Axis::Z)),
    ]);
    assert_eq!(got.trains[0].fault, Some(Fault::Crowded));
}
