use mw_millrace::{solve, Cell, Drought, Pos, Supply, MAX_OUTPUT};
use std::collections::BTreeMap;

fn lined(springs: u8) -> Cell {
    Cell::Lined { springs }
}

/// 从引水口往东的一条渠，`heights` 是各格高度，`wheels` 是放轮子的下标。
fn race(heights: &[i64], wheels: &[usize], cell: Cell) -> BTreeMap<Pos, Supply> {
    let mut map = BTreeMap::new();
    for (x, &y) in heights.iter().enumerate() {
        let at = [x as i64, y, 0];
        let c = match x {
            0 => Cell::Lined { springs: 2 },
            _ if wheels.contains(&x) => Cell::Wheel,
            _ => cell,
        };
        map.insert(at, c);
    }
    solve(&map)
}

fn total(out: &BTreeMap<Pos, Supply>) -> u64 {
    out.values().map(|s| s.output()).sum()
}

#[test]
fn a_flat_race_turns_nothing_and_water_never_climbs() {
    assert_eq!(total(&race(&[5, 5, 5], &[2], lined(0))), 0);
    assert!(race(&[5, 6, 6], &[2], lined(0)).is_empty());
}

#[test]
fn spreading_the_fall_over_two_wheels_beats_stacking_them_at_the_bottom() {
    let spread = race(&[9, 8, 7, 6, 5], &[2, 4], lined(0));
    let stacked = race(&[9, 8, 7, 6, 6], &[3, 4], lined(0));
    assert_eq!(total(&spread), 2 * MAX_OUTPUT);
    assert!(total(&spread) > total(&stacked), "{spread:?} {stacked:?}");
}

#[test]
fn an_earth_ditch_loses_water_along_the_way() {
    let heights = [9, 9, 9, 9, 9, 9, 9, 9, 8];
    let earth = race(&heights, &[8], Cell::Earth { springs: 0 });
    let stone = race(&heights, &[8], lined(0));
    assert!(total(&earth) < total(&stone));
}

#[test]
fn a_side_branch_takes_water_from_the_wheel_below() {
    let mut map = BTreeMap::from([
        ([0, 1, 0], lined(1)),
        ([1, 1, 0], lined(0)),
        ([2, 0, 0], Cell::Wheel),
    ]);
    let alone = solve(&map)[&[2, 0, 0]];
    map.insert([1, 1, 1], lined(0));
    let shared = solve(&map)[&[2, 0, 0]];
    assert_eq!(shared.flow * 2, alone.flow);
}

#[test]
fn reservoirs_upstream_put_off_the_dry_spell() {
    let rule = Drought {
        after_ms: 1_000,
        pond_ms: 100,
        max_ponds: 12,
        percent: 50,
    };
    let run = |second: Cell| {
        let cells = BTreeMap::from([
            ([0, 1, 0], Cell::Lined { springs: 2 }),
            ([1, 1, 0], second),
            ([2, 0, 0], Cell::Wheel),
        ]);
        solve(&cells)[&[2, 0, 0]]
    };
    let plain = run(Cell::Lined { springs: 0 });
    let held = run(Cell::Pond { springs: 0 });
    assert_eq!((plain.ponds, held.ponds), (0, 1));
    assert_eq!(rule.output(plain, 1_000), plain.output());
    assert_eq!(rule.output(plain, 1_001), plain.output() / 2);
    assert_eq!(rule.output(held, 1_100), held.output());
    assert_eq!(rule.output(held, 1_101), held.output() / 2);
}
