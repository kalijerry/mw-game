//! Cross-module wiring tests for `mw-sea-lane`.
//!
//! Covers port/lane/ship/save interactions not already checked in `lanes.rs`:
//! 64-bit coordinate distance boundaries, yard capacity and lifting signals,
//! crane priority and zero-crane recovery, unlink overflow conservation,
//! multi-lane determinism, and save-format rejection paths.

use mw_coord::Coord;
use mw_sea_lane::{
    Lanes, LinkError, LoadError, Pos, BOX, HOLD, MIN_LENGTH, PATIENCE_MS, TICK_MS, YARD,
};

const FAR_X: Coord = 1_000_000_000_000;
const FAR_Z: Coord = -2_000_000_000_000;

fn pos(x: Coord, y: Coord, z: Coord) -> Pos {
    [x, y, z]
}

fn lane_pair(a: Pos, b: Pos, cranes_a: u32, cranes_b: u32) -> Lanes {
    let mut lanes = Lanes::default();
    lanes.set_port(a, cranes_a);
    lanes.set_port(b, cranes_b);
    lanes.link(a, b).unwrap();
    lanes
}

fn total_goods(lanes: &Lanes) -> u64 {
    let on_ports: u64 = lanes
        .ports()
        .map(|p| {
            let (out, inn) = lanes.yards(p).unwrap();
            out.values().chain(inn.values()).sum::<u64>()
        })
        .sum();
    let on_ships: u64 = lanes.voyages().map(|v| v.loaded).sum();
    on_ports + on_ships
}

#[test]
fn link_distance_boundary_uses_64bit_horizontal_coords() {
    let mut lanes = Lanes::default();
    let origin = pos(FAR_X, 64, FAR_Z);
    let too_close = pos(FAR_X + MIN_LENGTH - 1, 300, FAR_Z);
    let exact = pos(FAR_X, 64, FAR_Z - MIN_LENGTH);
    let vertical_only = pos(FAR_X, 64 + MIN_LENGTH * 4, FAR_Z);

    for p in [origin, too_close, exact, vertical_only] {
        lanes.set_port(p, 1);
    }

    assert_eq!(lanes.link(origin, too_close), Err(LinkError::TooClose));
    assert_eq!(lanes.link(origin, vertical_only), Err(LinkError::TooClose));
    assert_eq!(lanes.link(origin, exact), Ok(()));
    assert_eq!(lanes.partner(origin), Some(exact));
    assert_eq!(lanes.partner(exact), Some(origin));

    // Extreme signed 64-bit coordinates must not overflow distance calculation.
    let min_end = pos(-4_000_000_000_000_000_000, 0, 0);
    let max_end = pos(4_000_000_000_000_000_000, 0, 0);
    lanes.set_port(min_end, 1);
    lanes.set_port(max_end, 1);
    assert_eq!(lanes.link(min_end, max_end), Ok(()));
    let saved = lanes.save();
    let restored = Lanes::load(&saved).unwrap();
    assert_eq!(restored, lanes);
}

#[test]
fn yard_capacity_and_unknown_port_queries() {
    let a = pos(0, 64, 0);
    let b = pos(128, 64, 0);
    let unknown = pos(512, 64, 512);
    let mut lanes = lane_pair(a, b, 1, 1);

    assert_eq!(lanes.room(unknown), 0);
    assert!(!lanes.yard_full(unknown));
    assert_eq!(lanes.partner(unknown), None);
    assert_eq!(lanes.voyage(unknown), None);
    assert_eq!(lanes.yards(unknown), None);
    assert_eq!(lanes.deliver(unknown, 1, 10), 0);
    assert_eq!(lanes.collect(unknown, 1, 10), 0);
    assert!(!lanes.lifting(unknown));
    assert!(lanes.remove_port(unknown).is_empty());

    assert_eq!(lanes.deliver(a, 10, 0), 0);
    assert!(!lanes.yards(a).unwrap().0.contains_key(&10));

    assert_eq!(lanes.room(a), YARD);
    assert_eq!(lanes.deliver(a, 1, YARD - 10), YARD - 10);
    assert_eq!(lanes.room(a), 10);
    assert_eq!(lanes.deliver(a, 2, 50), 10);
    assert_eq!(lanes.room(a), 0);
    assert!(!lanes.yard_full(a));
    assert_eq!(lanes.collect(a, 999, 5), 0);
}

#[test]
fn zero_cranes_block_work_and_resume_when_added() {
    let a = pos(0, 64, 0);
    let b = pos(160, 64, 0);
    let mut lanes = lane_pair(a, b, 0, 0);

    assert_eq!(lanes.deliver(b, 7, 10), 10);
    lanes.advance(PATIENCE_MS * 3);
    assert_eq!(lanes.voyage(a).unwrap().left_ms, None);
    assert!(!lanes.lifting(a));

    assert_eq!(lanes.deliver(a, 3, BOX), BOX);
    lanes.advance(TICK_MS * 200);
    assert_eq!(lanes.voyage(a).unwrap().loaded, 0);
    assert!(!lanes.lifting(a));

    lanes.set_port(a, 1);
    lanes.advance(TICK_MS);
    assert!(lanes.lifting(a));
    assert!(!lanes.lifting(b));

    lanes.advance(TICK_MS * 79);
    assert_eq!(lanes.voyage(a).unwrap().loaded, BOX);
    assert!(!lanes.lifting(a));
    assert_eq!(total_goods(&lanes), BOX + 10);
}

#[test]
fn shift_prioritizes_largest_stack_then_lowest_item_id() {
    let a = pos(0, 64, 0);
    let b = pos(160, 64, 0);
    let mut lanes = lane_pair(a, b, 1, 1);

    lanes.deliver(a, 10, BOX);
    lanes.deliver(a, 2, BOX);
    lanes.deliver(a, 99, BOX + 5);

    // First lift (4s) picks item 99 (largest stack).
    lanes.advance(4_000);
    let (out, _) = lanes.yards(a).unwrap();
    assert_eq!(out.get(&99), Some(&5));
    assert_eq!(out.get(&2), Some(&BOX));
    assert_eq!(out.get(&10), Some(&BOX));

    // Second lift breaks tie between items 2 and 10 by smallest item ID (2).
    lanes.advance(4_000);
    let (out, _) = lanes.yards(a).unwrap();
    assert!(!out.contains_key(&2));
    assert_eq!(out.get(&10), Some(&BOX));

    // Third lift takes item 10.
    lanes.advance(4_000);
    let (out, _) = lanes.yards(a).unwrap();
    assert!(!out.contains_key(&10));
    assert_eq!(out.get(&99), Some(&5));
    assert_eq!(total_goods(&lanes), BOX * 3 + 5);
}

#[test]
fn unlink_preserves_cargo_even_when_inbound_yard_is_full() {
    let a = pos(0, 64, 0);
    let b = pos(160, 64, 0);
    let mut lanes = lane_pair(a, b, 8, 8);

    let mut delivered = 0;
    for _ in 0..8 {
        delivered += lanes.deliver(a, 42, YARD);
        lanes.advance(10_000);
    }
    let before = total_goods(&lanes);
    assert_eq!(before, delivered);

    // Unlink at the port whose ship may hold cargo; unlinking twice is a no-op.
    lanes.unlink(b);
    lanes.unlink(b);
    assert_eq!(lanes.partner(a), None);
    assert_eq!(lanes.voyage(a), None);
    assert_eq!(total_goods(&lanes), before);

    // Remove both ports and confirm returned stock matches exact total.
    let back_a = lanes.remove_port(a);
    let back_b = lanes.remove_port(b);
    let returned: u64 = back_a.values().chain(back_b.values()).sum();
    assert_eq!(returned, before);
}

#[test]
fn multi_lane_sorting_and_step_partition_determinism() {
    let build = || {
        let mut lanes = Lanes::default();
        let a1 = pos(1_000, 64, 0);
        let b1 = pos(1_160, 64, 0);
        let a2 = pos(-500, 64, 200);
        let b2 = pos(-500, 64, 200 + MIN_LENGTH * 2);

        for p in [a1, b1, a2, b2] {
            lanes.set_port(p, 2);
        }
        // Link out of coordinate order to verify deterministic sorting.
        lanes.link(a1, b1).unwrap();
        lanes.link(a2, b2).unwrap();

        lanes.deliver(a1, 1, HOLD + 30);
        lanes.deliver(b1, 2, BOX * 3);
        lanes.deliver(a2, 3, BOX * 10);
        lanes.deliver(b2, 4, BOX * 5);
        lanes
    };

    let expected_ports = vec![
        pos(-500, 64, 200),
        pos(-500, 64, 200 + MIN_LENGTH * 2),
        pos(1_000, 64, 0),
        pos(1_160, 64, 0),
    ];
    let mut whole = build();
    assert_eq!(whole.ports().collect::<Vec<_>>(), expected_ports);
    let initial_total = total_goods(&whole);
    let voyage_froms: Vec<_> = whole.voyages().map(|v| v.from).collect();
    assert_eq!(voyage_froms, vec![pos(-500, 64, 200), pos(1_000, 64, 0)]);

    whole.advance(120_000);
    assert_eq!(total_goods(&whole), initial_total);

    let mut stepped = build();
    let mut elapsed = 0;
    for chunk in [13, 37, 50, 0, 123, 777].into_iter().cycle() {
        let step = chunk.min(120_000 - elapsed);
        stepped.advance(step);
        stepped = Lanes::load(&stepped.save()).unwrap();
        elapsed += step;
        if elapsed == 120_000 {
            break;
        }
    }
    assert_eq!(stepped, whole);
}

#[test]
fn corrupted_save_variants_are_rejected() {
    let a = pos(0, 64, 0);
    let b = pos(160, 64, 0);
    let mut lanes = lane_pair(a, b, 1, 1);
    lanes.deliver(a, 5, BOX);
    lanes.advance(25); // non-zero sub-tick remainder

    let valid = lanes.save();
    assert_eq!(Lanes::load(&valid), Ok(lanes.clone()));

    // Wrong version byte.
    let mut bad_ver = valid.clone();
    bad_ver[0] = 99;
    assert_eq!(Lanes::load(&bad_ver), Err(LoadError));

    // Trailing garbage byte.
    let mut trailing = valid.clone();
    trailing.push(0);
    assert_eq!(Lanes::load(&trailing), Err(LoadError));

    // Error implements Display and std::error::Error.
    let err = LoadError;
    assert!(!err.to_string().is_empty());
    let _: &dyn std::error::Error = &err;

    // Craft a minimal valid save, then corrupt ship.at and ship.phase kind.
    let empty_lanes = lane_pair(a, b, 1, 1);
    let raw = empty_lanes.save();
    // Header layout: version(1) + rest(8) + port_count(8) + 2 ports * (pos(24) + cranes(8) + out(8) + in(8))
    // + lane_count(8) + ends(48) + at(1) + kind(1) + n(8) + lift(8) + hold(8).
    let at_offset = raw.len() - (1 + 1 + 8 + 8 + 8);
    let kind_offset = at_offset + 1;

    let mut bad_at = raw.clone();
    bad_at[at_offset] = 2;
    assert_eq!(Lanes::load(&bad_at), Err(LoadError));

    let mut bad_kind = raw.clone();
    bad_kind[kind_offset] = 3;
    assert_eq!(Lanes::load(&bad_kind), Err(LoadError));
}
