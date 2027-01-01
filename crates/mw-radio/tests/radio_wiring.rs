use mw_radio::{
    in_range, jammed, line_cells, reach, solve, Antenna, Band, Cell, Payload, Size, CHANNELS,
    JAM_RADIUS,
};
use std::collections::BTreeSet;

fn antenna(at: Cell, band: Band, size: Size, channel: u8) -> Antenna {
    Antenna {
        at,
        band,
        size,
        channel,
    }
}

fn clear(_: usize, _: usize) -> Option<u32> {
    Some(0)
}

#[test]
fn reach_and_in_range_respect_band_size_and_boundaries() {
    assert_eq!(Band::Low.range(), 512);
    assert_eq!(Band::Mid.range(), 320);
    assert_eq!(Band::High.range(), 192);
    assert!(Band::Low < Band::Mid && Band::Mid < Band::High);
    assert!(Payload::Telemetry < Payload::Command && Payload::Command < Payload::Survey);

    for band in [Band::Low, Band::Mid, Band::High] {
        let base = band.range();
        let whip_a = antenna([0, 0, 0], band, Size::Whip, 0);
        let whip_b = antenna([base, 0, 0], band, Size::Whip, 1);
        let whip_far = antenna([base + 1, 0, 0], band, Size::Whip, 1);
        let dish_a = antenna([0, 0, 0], band, Size::Dish, 0);
        let dish_b = antenna([base * 2, 0, 0], band, Size::Dish, 1);
        let dish_far = antenna([base * 2 + 1, 0, 0], band, Size::Dish, 1);
        let half = base * 3 / 2;
        let mixed_ok = antenna([half, 0, 0], band, Size::Dish, 1);
        let mixed_far = antenna([half + 1, 0, 0], band, Size::Dish, 1);

        assert_eq!(reach(&whip_a, &whip_b), base);
        assert_eq!(reach(&whip_a, &mixed_ok), half);
        assert_eq!(reach(&mixed_ok, &whip_a), half);
        assert_eq!(reach(&dish_a, &dish_b), base * 2);

        assert!(in_range(&whip_a, &whip_b));
        assert!(!in_range(&whip_a, &whip_far));
        assert!(in_range(&whip_a, &mixed_ok));
        assert!(in_range(&mixed_ok, &whip_a));
        assert!(!in_range(&whip_a, &mixed_far));
        assert!(in_range(&dish_a, &dish_b));
        assert!(!in_range(&dish_a, &dish_far));

        // Same cell never counts as in range.
        assert!(!in_range(&whip_a, &antenna([0, 0, 0], band, Size::Whip, 1)));
    }

    // Different bands are never in range even when adjacent.
    let low = antenna([0, 0, 0], Band::Low, Size::Dish, 0);
    let mid = antenna([1, 0, 0], Band::Mid, Size::Dish, 0);
    let high = antenna([1, 0, 0], Band::High, Size::Dish, 0);
    assert!(!in_range(&low, &mid));
    assert!(!in_range(&mid, &high));
    assert!(!in_range(&low, &high));
}

#[test]
fn obstruction_thresholds_are_exact_per_band() {
    for (band, limit, expected) in [
        (Band::Low, 32, Payload::Telemetry),
        (Band::Mid, 4, Payload::Command),
        (Band::High, 0, Payload::Survey),
    ] {
        assert_eq!(band.obstruction(), limit);
        assert_eq!(band.payload(), expected);
        let pair = [
            antenna([0, 0, 0], band, Size::Whip, 0),
            antenna([100, 0, 0], band, Size::Whip, 1),
        ];

        let at_limit = solve(&pair, &[0], |_, _| Some(limit));
        assert_eq!(at_limit.get(&0), Some(&expected));
        assert_eq!(at_limit.get(&1), Some(&expected));

        let over_limit = solve(&pair, &[0], |_, _| Some(limit + 1));
        assert_eq!(over_limit.get(&0), Some(&expected));
        assert!(!over_limit.contains_key(&1));

        let unknown = solve(&pair, &[0], |_, _| None);
        assert_eq!(unknown.get(&0), Some(&expected));
        assert!(!unknown.contains_key(&1));
    }
}

#[test]
fn jam_radius_channel_isolation_and_relay_bypass() {
    assert_eq!(JAM_RADIUS, 48);
    assert_eq!(CHANNELS, 4);

    // Exact JAM_RADIUS boundary.
    let at_boundary = [
        antenna([0, 0, 0], Band::Mid, Size::Whip, 0),
        antenna([JAM_RADIUS, 0, 0], Band::Mid, Size::Dish, 0),
    ];
    assert_eq!(jammed(&at_boundary), BTreeSet::from([0, 1]));
    assert!(solve(&at_boundary, &[0], clear).is_empty());

    let just_outside = [
        antenna([0, 0, 0], Band::Mid, Size::Whip, 0),
        antenna([JAM_RADIUS + 1, 0, 0], Band::Mid, Size::Whip, 0),
    ];
    assert!(jammed(&just_outside).is_empty());
    assert_eq!(solve(&just_outside, &[0], clear).len(), 2);

    // Co-located same band and channel jam; different band does not.
    let colocated = [
        antenna([10, 20, 30], Band::High, Size::Whip, 2),
        antenna([10, 20, 30], Band::High, Size::Whip, 2),
        antenna([10, 20, 30], Band::Low, Size::Whip, 2),
    ];
    assert_eq!(jammed(&colocated), BTreeSet::from([0, 1]));

    // CHANNELS distinct channels in a tight cluster do not jam; a 5th on channel 0 jams only 0 and 4.
    let mut cluster: Vec<Antenna> = (0..CHANNELS)
        .map(|ch| antenna([i64::from(ch), 0, 0], Band::Mid, Size::Whip, ch))
        .collect();
    assert!(jammed(&cluster).is_empty());
    cluster.push(antenna([10, 0, 0], Band::Mid, Size::Whip, 0));
    assert_eq!(jammed(&cluster), BTreeSet::from([0, 4]));

    // Jammed relay is bypassed by an unjammed alternate path.
    let net = [
        antenna([0, 0, 0], Band::High, Size::Whip, 0), // 0: source
        antenna([150, 0, 0], Band::High, Size::Whip, 1), // 1: jammed relay
        antenna([160, 0, 0], Band::High, Size::Whip, 1), // 2: jammer
        antenna([150, 80, 0], Band::High, Size::Whip, 2), // 3: clear relay
        antenna([300, 0, 0], Band::High, Size::Whip, 3), // 4: destination
    ];
    assert_eq!(jammed(&net), BTreeSet::from([1, 2]));
    let reached = solve(&net, &[0], clear);
    assert_eq!(reached.get(&0), Some(&Payload::Survey));
    assert!(!reached.contains_key(&1));
    assert!(!reached.contains_key(&2));
    assert_eq!(reached.get(&3), Some(&Payload::Survey));
    assert_eq!(reached.get(&4), Some(&Payload::Survey));
}

#[test]
fn solve_handles_empty_oob_duplicate_sources_cycles_and_mixed_bands() {
    assert!(solve(&[], &[], clear).is_empty());
    assert!(solve(&[], &[0, 5], clear).is_empty());

    let net = [
        antenna([0, 0, 0], Band::High, Size::Whip, 0),
        antenna([100, 0, 0], Band::High, Size::Whip, 1),
        antenna([100, 100, 0], Band::High, Size::Whip, 2),
        antenna([0, 0, 0], Band::Low, Size::Whip, 0),
        antenna([400, 0, 0], Band::Low, Size::Whip, 1),
    ];

    assert!(solve(&net, &[], clear).is_empty());
    assert!(solve(&net, &[99], clear).is_empty());

    // Duplicate and out-of-bounds sources are ignored without breaking valid seeds.
    let reached = solve(&net, &[99, 0, 0, 3, 100], clear);
    assert_eq!(reached.len(), 5);
    assert_eq!(reached[&0], Payload::Survey);
    assert_eq!(reached[&1], Payload::Survey);
    assert_eq!(reached[&2], Payload::Survey);
    assert_eq!(reached[&3], Payload::Telemetry);
    assert_eq!(reached[&4], Payload::Telemetry);

    // Cycle with only High source does not leak into Low component.
    let high_only = solve(&net, &[0], clear);
    assert_eq!(high_only.keys().copied().collect::<Vec<_>>(), vec![0, 1, 2]);
}

#[test]
fn line_cells_wires_into_solve_with_wall_occlusion_and_large_coords() {
    let base: i64 = 1_i64 << 40;
    let a: Cell = [base, -base, base + 10];
    let b: Cell = [base + 120, -base, base + 10];
    let c: Cell = [base + 60, -base + 80, base + 10];

    let cells_ab: Vec<Cell> = line_cells(a, b).collect();
    assert_eq!(cells_ab.len(), 119);
    assert!(!cells_ab.contains(&a));
    assert!(!cells_ab.contains(&b));
    assert_eq!(cells_ab, line_cells(b, a).collect::<Vec<_>>());

    // Identical and adjacent endpoints produce no interior cells.
    assert_eq!(line_cells(a, a).count(), 0);
    assert_eq!(line_cells(a, [a[0] + 1, a[1], a[2]]).count(), 0);

    // Place a single solid voxel on the direct path between a and b.
    let mut walls = BTreeSet::new();
    walls.insert(cells_ab[59]);

    fn wall_blocker<'a>(
        all: &'a [Antenna],
        walls: &'a BTreeSet<Cell>,
    ) -> impl Fn(usize, usize) -> Option<u32> + 'a {
        move |i: usize, j: usize| {
            let count = line_cells(all[i].at, all[j].at)
                .filter(|cell| walls.contains(cell))
                .count() as u32;
            Some(count)
        }
    }

    let high_direct = [
        antenna(a, Band::High, Size::Whip, 0),
        antenna(b, Band::High, Size::Whip, 1),
    ];
    assert!(!solve(&high_direct, &[0], wall_blocker(&high_direct, &walls)).contains_key(&1));

    // Low band tolerates the single-cell wall at large 64-bit coordinates.
    let low_direct = [
        antenna(a, Band::Low, Size::Whip, 0),
        antenna(b, Band::Low, Size::Whip, 1),
    ];
    assert_eq!(
        solve(&low_direct, &[0], wall_blocker(&low_direct, &walls)).get(&1),
        Some(&Payload::Telemetry)
    );

    // Adding an unobstructed relay c routes High around the wall.
    let high_relayed = [
        antenna(a, Band::High, Size::Whip, 0),
        antenna(b, Band::High, Size::Whip, 1),
        antenna(c, Band::High, Size::Whip, 2),
    ];
    let first = solve(&high_relayed, &[0], wall_blocker(&high_relayed, &walls));
    let second = solve(&high_relayed, &[0], wall_blocker(&high_relayed, &walls));
    assert_eq!(first, second);
    assert_eq!(first.get(&1), Some(&Payload::Survey));
    assert_eq!(first.get(&2), Some(&Payload::Survey));
}

#[test]
fn solve_is_deterministic_under_antenna_reordering() {
    let original = [
        antenna([0, 0, 0], Band::Mid, Size::Whip, 0),
        antenna([200, 0, 0], Band::Mid, Size::Whip, 1),
        antenna([400, 0, 0], Band::Mid, Size::Whip, 2),
        antenna([200, 120, 0], Band::Mid, Size::Whip, 3),
        antenna([600, 0, 0], Band::Mid, Size::Whip, 0),
    ];
    let order = [3, 4, 1, 0, 2];
    let reordered: Vec<Antenna> = order.iter().map(|&idx| original[idx]).collect();
    let src_reordered = order.iter().position(|&idx| idx == 0).unwrap();

    fn pillar_blocker<'a>(all: &'a [Antenna]) -> impl Fn(usize, usize) -> Option<u32> + 'a {
        move |i: usize, j: usize| {
            let line = line_cells(all[i].at, all[j].at);
            Some(line.filter(|&[x, y, _]| x == 100 && y == 0).count() as u32)
        }
    }

    let res_orig = solve(&original, &[0], pillar_blocker(&original));
    let res_reord = solve(&reordered, &[src_reordered], pillar_blocker(&reordered));

    assert_eq!(res_orig.len(), res_reord.len());
    for (new_idx, &orig_idx) in order.iter().enumerate() {
        assert_eq!(res_reord.get(&new_idx), res_orig.get(&orig_idx));
    }
}
