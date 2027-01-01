//! Cross-module wiring tests for `mw-millrace`: downstream topology, flow and
//! head conservation, seepage saturation, pond deduplication, drought clamping,
//! determinism, and 64-bit world coordinates.

use mw_coord::Coord;
use mw_millrace::{
    downstream, solve, Cell, Drought, Pos, Supply, MAX_DROP, MAX_OUTPUT, MAX_SPRINGS, PER_SPRING,
    SEEP,
};
use std::collections::{BTreeMap, BTreeSet};

fn build_map(entries: &[(Pos, Cell)]) -> BTreeMap<Pos, Cell> {
    entries.iter().copied().collect()
}

#[test]
fn downstream_lists_exact_nine_non_ascending_neighbors() {
    let origin: Pos = [10, 20, -30];
    let got: BTreeSet<Pos> = downstream(origin).into_iter().collect();
    let expected: BTreeSet<Pos> = [
        [11, 20, -30],
        [9, 20, -30],
        [10, 20, -29],
        [10, 20, -31],
        [10, 19, -30],
        [11, 19, -30],
        [9, 19, -30],
        [10, 19, -29],
        [10, 19, -31],
    ]
    .into_iter()
    .collect();
    assert_eq!(got.len(), 9);
    assert_eq!(got, expected);
}

#[test]
fn empty_springless_and_unreachable_layouts_produce_no_wheels() {
    assert!(solve(&BTreeMap::new()).is_empty());

    let no_springs = build_map(&[
        ([0, 5, 0], Cell::Lined { springs: 0 }),
        ([1, 5, 0], Cell::Earth { springs: 0 }),
        ([2, 4, 0], Cell::Wheel),
    ]);
    assert!(solve(&no_springs).is_empty());

    let disconnected = build_map(&[
        ([0, 5, 0], Cell::Lined { springs: 2 }),
        ([1, 5, 0], Cell::Lined { springs: 0 }),
        // Two-layer drop skips intermediate height and cannot be bridged directly.
        ([2, 3, 0], Cell::Wheel),
        // Separated by a gap.
        ([10, 4, 0], Cell::Wheel),
    ]);
    assert!(solve(&disconnected).is_empty());
}

#[test]
fn spring_count_is_clamped_across_all_source_cell_variants() {
    let variants = [
        Cell::Earth { springs: u8::MAX },
        Cell::Lined { springs: u8::MAX },
        Cell::Pond { springs: u8::MAX },
    ];
    for source in variants {
        let map = build_map(&[([0, 2, 0], source), ([0, 1, 0], Cell::Wheel)]);
        let supply = solve(&map)[&[0, 1, 0]];
        let seep = if matches!(source, Cell::Earth { .. }) {
            SEEP
        } else {
            0
        };
        assert_eq!(supply.flow, u64::from(MAX_SPRINGS) * PER_SPRING - seep);
        assert_eq!(supply.drop, 1);
    }
}

#[test]
fn split_and_merge_conserve_flow_and_keep_highest_head() {
    // 3-way split from a single lined spring with 1 spring (6_000 flow).
    let split = build_map(&[
        ([0, 5, 0], Cell::Lined { springs: 1 }),
        ([1, 4, 0], Cell::Wheel),
        ([-1, 4, 0], Cell::Wheel),
        ([0, 4, 1], Cell::Wheel),
    ]);
    let split_out = solve(&split);
    assert_eq!(split_out.len(), 3);
    for supply in split_out.values() {
        assert_eq!(supply.flow, PER_SPRING / 3);
        assert_eq!(supply.drop, 1);
    }
    let total_flow: u64 = split_out.values().map(|s| s.flow).sum();
    assert_eq!(total_flow, PER_SPRING);

    // Two sources converge onto a lined junction before a wheel at [1, 5, 1]:
    // the higher upstream head (y = 7) wins over y = 6, and both flows sum.
    let merge = build_map(&[
        ([0, 7, 0], Cell::Lined { springs: 1 }),
        ([1, 6, 0], Cell::Lined { springs: 0 }),
        ([2, 6, 0], Cell::Lined { springs: 1 }),
        ([1, 5, 1], Cell::Wheel),
    ]);
    let supply = solve(&merge)[&[1, 5, 1]];
    assert_eq!(supply.flow, 2 * PER_SPRING);
    assert_eq!(supply.drop, 2);
}

#[test]
fn earth_seepage_saturates_at_zero_without_underflow() {
    let mut map = BTreeMap::new();
    let total_earth = (u64::from(MAX_SPRINGS) * PER_SPRING / SEEP + 4) as Coord;
    let springs = MAX_SPRINGS;
    map.insert([0, 5, 0], Cell::Earth { springs });
    for x in 1..total_earth {
        map.insert([x, 5, 0], Cell::Earth { springs: 0 });
    }
    map.insert([total_earth, 4, 0], Cell::Wheel);

    let supply = solve(&map)[&[total_earth, 4, 0]];
    assert_eq!(supply.flow, 0);
    assert_eq!(supply.drop, 1);
    assert_eq!(supply.output(), 0);
}

#[test]
fn lined_and_pond_cells_do_not_seep_along_a_long_run() {
    let mut map = BTreeMap::new();
    map.insert([0, 5, 0], Cell::Lined { springs: 1 });
    for x in 1..12 {
        let cell = if x % 2 == 0 {
            Cell::Pond { springs: 0 }
        } else {
            Cell::Lined { springs: 0 }
        };
        map.insert([x, 5, 0], cell);
    }
    map.insert([12, 4, 0], Cell::Wheel);

    let supply = solve(&map)[&[12, 4, 0]];
    assert_eq!(supply.flow, PER_SPRING);
    assert_eq!(supply.drop, 1);
    assert_eq!(supply.ponds, 5);
    assert_eq!(supply.output(), 24);
}

#[test]
fn vertical_drop_clamps_to_max_drop_and_resets_head_per_wheel() {
    // Straight vertical shaft of 5 drops onto the first wheel, then 2 more onto the second.
    let map = build_map(&[
        ([0, 10, 0], Cell::Lined { springs: 1 }),
        ([0, 9, 0], Cell::Lined { springs: 0 }),
        ([0, 8, 0], Cell::Lined { springs: 0 }),
        ([0, 7, 0], Cell::Lined { springs: 0 }),
        ([0, 6, 0], Cell::Lined { springs: 0 }),
        ([0, 5, 0], Cell::Wheel),
        ([0, 4, 0], Cell::Lined { springs: 0 }),
        ([0, 3, 0], Cell::Wheel),
    ]);
    let out = solve(&map);
    let upper = out[&[0, 5, 0]];
    let lower = out[&[0, 3, 0]];
    assert_eq!(upper.drop, MAX_DROP);
    assert_eq!(lower.drop, 2);
    assert_eq!(upper.flow, PER_SPRING);
    assert_eq!(lower.flow, PER_SPRING);
    assert_eq!(upper.output(), MAX_OUTPUT);
    assert_eq!(lower.output(), (PER_SPRING * 2 * 4 / 1_000).min(MAX_OUTPUT));
}

#[test]
fn flat_upstream_wheel_has_zero_output_and_passes_flow_downstream() {
    let map = build_map(&[
        ([0, 5, 0], Cell::Lined { springs: 1 }),
        ([1, 5, 0], Cell::Wheel),
        ([2, 4, 0], Cell::Wheel),
    ]);
    let out = solve(&map);
    let first = out[&[1, 5, 0]];
    let second = out[&[2, 4, 0]];
    assert_eq!(first.drop, 0);
    assert_eq!(first.output(), 0);
    assert_eq!(first.flow, PER_SPRING);
    assert_eq!(second.drop, 1);
    assert_eq!(second.flow, PER_SPRING);
    assert_eq!(second.output(), 24);
}

#[test]
fn same_height_loop_terminates_without_recirculating_water() {
    let map = build_map(&[
        ([0, 5, 0], Cell::Lined { springs: 1 }),
        ([1, 5, 0], Cell::Lined { springs: 0 }),
        ([1, 5, 1], Cell::Lined { springs: 0 }),
        ([0, 5, 1], Cell::Lined { springs: 0 }),
        ([2, 4, 0], Cell::Wheel),
    ]);
    let out = solve(&map);
    let wheel = out[&[2, 4, 0]];
    // Step 0: (0,5,0) splits to (1,5,0) and (0,5,1) -> 3_000 each.
    // Step 1: (1,5,0) splits to (1,5,1) and (2,4,0) -> 1_500 each.
    assert_eq!(wheel.flow, PER_SPRING / 4);
    assert_eq!(wheel.drop, 1);
}

#[test]
fn ponds_are_deduplicated_on_diamonds_and_ignore_non_feeding_branches() {
    let map = build_map(&[
        ([0, 5, 0], Cell::Pond { springs: 1 }),
        // Diamond splits through two ponds and rejoins before the wheel.
        ([1, 5, 0], Cell::Pond { springs: 0 }),
        ([0, 5, 1], Cell::Pond { springs: 0 }),
        ([1, 5, 1], Cell::Lined { springs: 0 }),
        // Side branch pond that never feeds the wheel.
        ([0, 5, -1], Cell::Pond { springs: 0 }),
        ([2, 4, 1], Cell::Wheel),
        // Downstream pond after the wheel must not count for this wheel.
        ([3, 4, 1], Cell::Pond { springs: 0 }),
    ]);
    let supply = solve(&map)[&[2, 4, 1]];
    // Only the three feeding ponds: (0,5,0), (1,5,0), (0,5,1).
    assert_eq!(supply.ponds, 3);
}

#[test]
fn drought_clamps_ponds_and_percent_and_guards_overflow() {
    let supply = Supply {
        flow: PER_SPRING,
        drop: 2,
        ponds: 20,
    };
    let base = supply.output();
    assert_eq!(base, 48);

    let rule = Drought {
        after_ms: 500,
        pond_ms: 100,
        max_ponds: 3,
        percent: 25,
    };
    // Only 3 ponds count: threshold is 500 + 300 = 800 ms.
    assert_eq!(rule.output(supply, 800), base);
    assert_eq!(rule.output(supply, 801), base * 25 / 100);

    let over_hundred = Drought {
        percent: u64::MAX,
        ..rule
    };
    assert_eq!(over_hundred.output(supply, u64::MAX), base);

    let zero_percent = Drought { percent: 0, ..rule };
    assert_eq!(zero_percent.output(supply, 801), 0);

    let huge_window = Drought {
        after_ms: u64::MAX - 10,
        pond_ms: u64::MAX,
        max_ponds: u64::MAX,
        percent: 10,
    };
    assert_eq!(huge_window.output(supply, u64::MAX), base);
}

#[test]
fn solve_is_deterministic_and_invariant_under_64_bit_translation() {
    let base_entries = [
        ([0, 6, 0], Cell::Pond { springs: 2 }),
        ([1, 6, 0], Cell::Earth { springs: 0 }),
        ([2, 5, 0], Cell::Lined { springs: 0 }),
        ([3, 4, 0], Cell::Wheel),
        ([3, 4, 1], Cell::Lined { springs: 0 }),
        ([4, 3, 0], Cell::Wheel),
    ];
    let forward = solve(&build_map(&base_entries));
    let mut reversed_entries = base_entries;
    reversed_entries.reverse();
    let reversed = solve(&build_map(&reversed_entries));
    assert_eq!(forward, reversed);

    let offsets: [Pos; 2] = [
        [1_000_000_000_000, 50_000_000_000, -2_000_000_000_000],
        [-3_000_000_000_000, -40_000_000_000, 4_000_000_000_000],
    ];
    for [ox, oy, oz] in offsets {
        let shifted: BTreeMap<Pos, Cell> = base_entries
            .iter()
            .map(|&([x, y, z], c)| ([x + ox, y + oy, z + oz], c))
            .collect();
        let shifted_out = solve(&shifted);
        let recentered: BTreeMap<Pos, Supply> = shifted_out
            .into_iter()
            .map(|([x, y, z], s)| ([x - ox, y - oy, z - oz], s))
            .collect();
        assert_eq!(recentered, forward);
    }
}
