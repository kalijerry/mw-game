//! 从公开接口复核训练场的视线、逐口射路与保守停火。

use mw_coord::Coord;
use mw_weapon_training::{
    sight::{gate, trace, visible, Trace, Voxel, MAX_SPAN},
    Cell, Device, Gate, Reject, Role, Training,
};

const BUOY: Cell = [12, 1, -16];
const WALL: Cell = [3, 1, -4];
const LEFT: Cell = [0, 1, 0];
const RIGHT: Cell = [4, 2, 0];
const EYE: Cell = [0, 5, 0];

fn wall(cell: Cell) -> Voxel {
    if cell == WALL {
        Voxel::Solid
    } else {
        Voxel::Air
    }
}

#[test]
fn high_eye_does_not_clear_low_outlet() {
    assert!(visible(EYE, BUOY, wall));
    assert_eq!(gate(LEFT, BUOY, wall), Gate::Blocked(WALL));
    assert_eq!(gate(RIGHT, BUOY, wall), Gate::Open);
    assert_eq!(gate(LEFT, BUOY, |_| Voxel::Air), Gate::Open);
}

#[test]
fn lost_sight_does_not_move_the_previous_mark() {
    let mut t = Training::new(Device::Twin, 3, 2);
    let observer = t.take_seat(Role::Observer);
    t.observe(visible(EYE, BUOY, wall).then_some(BUOY));
    let hidden = [13, 1, -16];
    t.observe(
        visible(EYE, hidden, |cell| {
            if cell[2] == -2 {
                Voxel::Solid
            } else {
                Voxel::Air
            }
        })
        .then_some(hidden),
    );
    assert_eq!(t.last_seen(), Some((BUOY, 0)));
    assert_eq!(t.designate(observer), Err(Reject::NoSight));
}

#[test]
fn first_restriction_depends_on_direction_and_purpose() {
    let query = |cell: Cell| match cell[1] {
        2 => Voxel::Forbidden,
        3 => Voxel::Solid,
        _ => Voxel::Air,
    };
    let top = [0, 4, 0];
    assert_eq!(trace(LEFT, top, query), Trace::Forbidden([0, 2, 0]));
    assert_eq!(gate(LEFT, top, query), Gate::Forbidden);
    assert_eq!(gate(top, LEFT, query), Gate::Blocked([0, 3, 0]));
    assert!(visible(LEFT, [0, 2, 0], query));
    assert!(!visible(LEFT, top, query));
}

#[test]
fn unknown_stops_before_any_later_cell() {
    let query = |cell: Cell| match cell[0] {
        0 => Voxel::Air,
        1 => Voxel::Unknown,
        _ => panic!("不应越过未载入格"),
    };
    let end = [5, 1, 0];
    assert_eq!(gate(LEFT, end, query), Gate::Forbidden);
    assert!(!visible(LEFT, end, query));
}

#[test]
fn zero_length_and_endpoints_are_checked() {
    let mut visits = Vec::new();
    assert_eq!(
        gate(LEFT, LEFT, |cell| {
            visits.push(cell);
            Voxel::Air
        }),
        Gate::Open
    );
    assert_eq!(visits, [LEFT]);
    assert_eq!(gate(WALL, LEFT, wall), Gate::Blocked(WALL));
    assert_eq!(gate(LEFT, WALL, wall), Gate::Blocked(WALL));
    assert!(!visible(LEFT, LEFT, |_| Voxel::Unknown));
}

#[test]
fn edge_and_corner_contacts_block_in_both_directions() {
    for end in [[1, 1, 0], [1, 1, -1]] {
        for x in 0..=1 {
            for y in 0..=1 {
                for z in end[2]..=0 {
                    let touched = [x, y, z];
                    let query = |cell| {
                        if cell == touched {
                            Voxel::Solid
                        } else {
                            Voxel::Air
                        }
                    };
                    assert_eq!(gate([0; 3], end, query), Gate::Blocked(touched));
                    assert_eq!(gate(end, [0; 3], query), Gate::Blocked(touched));
                }
            }
        }
    }
}

#[test]
fn small_relative_steps_remain_exact_near_integer_limits() {
    let start = [Coord::MAX, 0, Coord::MIN];
    let end = [Coord::MAX - 3, 0, Coord::MIN + 1];
    let mut path = Vec::new();
    assert_eq!(
        trace(start, end, |cell| {
            path.push([start[0] - cell[0], cell[2] - start[2]]);
            Voxel::Air
        }),
        Trace::Clear
    );
    assert_eq!(path, [[0, 0], [1, 0], [2, 0], [1, 1], [2, 1], [3, 1]]);
}

#[test]
fn scene_limit_bounds_query_work() {
    assert_eq!(
        gate([Coord::MIN; 3], [Coord::MAX; 3], |_| panic!("超限不查格")),
        Gate::Forbidden
    );
    let span = Coord::try_from(MAX_SPAN).unwrap();
    assert!(!visible([0; 3], [0, span + 1, 0], |_| Voxel::Air));
    let mut count = 0_u64;
    assert_eq!(
        gate([0; 3], [span; 3], |_| {
            count += 1;
            Voxel::Air
        }),
        Gate::Open
    );
    assert_eq!(count, 1 + 7 * MAX_SPAN);
}
