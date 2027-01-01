use std::collections::BTreeMap;

use mw_high_bay::{
    travel_ms, Bays, LoadError, Pos, Spot, Stock, CELL, DOCK, HANDLE_MS, LEVEL_MS, PALLET, STEP_MS,
    TICK_MS,
};

const DESK_FAR: Pos = [5_000_000_000, -3_000_000_000, 9_000_000_000];
const DESK_NEG: Pos = [-7_500_000_000, 2, -4_200_000_000];
const ITEM_ORE: u32 = 11;
const ITEM_BAR: u32 = 23;

fn cell_pos(desk: Pos, dx: mw_coord::Coord, dy: mw_coord::Coord, dz: mw_coord::Coord) -> Pos {
    [desk[0] + dx, desk[1] + dy, desk[2] + dz]
}

fn setup_bay(bays: &mut Bays, desk: Pos, racks: &BTreeMap<Pos, Spot>) {
    bays.open(desk);
    assert!(bays.set_racks(desk, racks).is_empty());
    bays.set_crane(desk, true);
    bays.set_power(desk, true);
}

fn bay_total(bays: &Bays, desk: Pos) -> Stock {
    bays.clone().close(desk)
}

#[test]
fn multi_bay_isolation_and_large_coord_desks() {
    let racks_a = BTreeMap::from([(cell_pos(DESK_FAR, 1, 0, 0), Spot { along: 1, up: 0 })]);
    let racks_b = BTreeMap::from([(cell_pos(DESK_NEG, -1, 1, 0), Spot { along: 2, up: 1 })]);

    let mut bays = Bays::default();
    setup_bay(&mut bays, DESK_FAR, &racks_a);
    setup_bay(&mut bays, DESK_NEG, &racks_b);
    assert_eq!(bays.desks().collect::<Vec<_>>(), vec![DESK_NEG, DESK_FAR]);

    assert_eq!(bays.deliver(DESK_FAR, ITEM_ORE, 80), 80);
    assert_eq!(bays.deliver(DESK_NEG, ITEM_BAR, 45), 45);
    bays.set_order(DESK_FAR, Some(ITEM_ORE));
    bays.set_power(DESK_NEG, false);
    bays.advance(20_000);

    assert_eq!(bays.order(DESK_FAR), Some(ITEM_ORE));
    assert_eq!(bays.order(DESK_NEG), None);
    assert_eq!(bays.docks(DESK_FAR).unwrap().1.get(&ITEM_ORE), Some(&80));
    assert_eq!(bays.docks(DESK_NEG).unwrap().0.get(&ITEM_BAR), Some(&45));
    assert!(!bays.crane(DESK_NEG).unwrap().moving);

    let closed_a = bays.close(DESK_FAR);
    assert_eq!(closed_a, BTreeMap::from([(ITEM_ORE, 80)]));
    assert!(bays.close(DESK_FAR).is_empty());
    assert_eq!(bays.desks().collect::<Vec<_>>(), vec![DESK_NEG]);
    assert_eq!(bay_total(&bays, DESK_NEG), BTreeMap::from([(ITEM_BAR, 45)]));
}

#[test]
fn unknown_desk_and_boundary_clamping() {
    let missing: Pos = [42_000_000_000, 0, -42_000_000_000];
    let mut bays = Bays::default();
    assert!(!bays.set_order(missing, Some(ITEM_ORE)));
    assert_eq!(bays.room(missing), 0);
    assert_eq!(bays.deliver(missing, ITEM_ORE, 10), 0);
    assert_eq!(bays.collect(missing, ITEM_ORE, 10), 0);
    assert!(bays.docks(missing).is_none());
    assert!(bays.crane(missing).is_none());
    assert!(bays.order(missing).is_none());
    assert_eq!(bays.cells(missing), (0, 0));
    assert!(bays.stored(missing).is_empty());
    assert_eq!(bays.racks(missing).count(), 0);
    assert!(bays
        .set_racks(missing, &BTreeMap::from([(DESK_FAR, Spot::default())]))
        .is_empty());

    let racks = BTreeMap::from([(cell_pos(DESK_FAR, 1, 0, 0), Spot { along: 1, up: 0 })]);
    setup_bay(&mut bays, DESK_FAR, &racks);
    assert_eq!(bays.deliver(DESK_FAR, ITEM_ORE, 0), 0);
    assert!(bays.docks(DESK_FAR).unwrap().0.is_empty());
    assert_eq!(bays.deliver(DESK_FAR, ITEM_ORE, DOCK + 99), DOCK);
    assert_eq!(bays.room(DESK_FAR), 0);
    assert_eq!(bays.collect(DESK_FAR, ITEM_ORE, 10), 0);

    // Re-opening an existing desk must not clear its stock, racks, or order.
    assert!(bays.set_order(DESK_FAR, Some(ITEM_ORE)));
    bays.open(DESK_FAR);
    assert_eq!(bays.order(DESK_FAR), Some(ITEM_ORE));
    assert_eq!(bays.cells(DESK_FAR), (1, 0));
    assert_eq!(
        bay_total(&bays, DESK_FAR),
        BTreeMap::from([(ITEM_ORE, DOCK)])
    );
    assert_eq!(bays.collect(DESK_FAR, ITEM_BAR, 5), 0);
}

#[test]
fn travel_time_and_slot_selection_prefer_matching_then_nearest() {
    let s_flat = Spot { along: 3, up: 1 };
    let s_high = Spot { along: 1, up: 2 };
    assert_eq!(travel_ms(s_flat), 3 * STEP_MS + HANDLE_MS / 2);
    assert_eq!(travel_ms(s_high), 2 * LEVEL_MS + HANDLE_MS / 2);

    let near_empty = cell_pos(DESK_FAR, 1, 0, 0);
    let far_same = cell_pos(DESK_FAR, 4, 0, 0);
    let far_spot = Spot { along: 4, up: 0 };
    let near_spot = Spot { along: 1, up: 0 };

    let mut bays = Bays::default();
    setup_bay(&mut bays, DESK_FAR, &BTreeMap::from([(far_same, far_spot)]));
    assert_eq!(bays.deliver(DESK_FAR, ITEM_ORE, 20), 20);
    bays.advance(TICK_MS);
    let crane = bays.crane(DESK_FAR).unwrap();
    let expected_leg = travel_ms(far_spot).next_multiple_of(TICK_MS);
    assert_eq!(crane.total_ms, expected_leg);
    assert_eq!(crane.left_ms, expected_leg - TICK_MS);
    assert_eq!(crane.spot, far_spot);
    assert!(!crane.back);
    bays.advance(10_000);

    // Add a closer empty cell; next store of ITEM_ORE must still target far_same.
    let both = BTreeMap::from([(far_same, far_spot), (near_empty, near_spot)]);
    assert!(bays.set_racks(DESK_FAR, &both).is_empty());
    assert_eq!(bays.deliver(DESK_FAR, ITEM_ORE, 10), 10);
    bays.advance(TICK_MS);
    assert_eq!(bays.crane(DESK_FAR).unwrap().spot, far_spot);
    bays.advance(10_000);
    assert_eq!(bays.cells(DESK_FAR), (2, 1));
    assert_eq!(bays.stored(DESK_FAR), BTreeMap::from([(ITEM_ORE, 30)]));

    // Different item must pick the closer empty cell.
    assert_eq!(bays.deliver(DESK_FAR, ITEM_BAR, 15), 15);
    bays.advance(TICK_MS);
    assert_eq!(bays.crane(DESK_FAR).unwrap().spot, near_spot);
    bays.advance(10_000);
    assert_eq!(bays.cells(DESK_FAR), (2, 2));
}

#[test]
fn outbound_cap_blocks_fetch_and_changing_order_mid_trip_conserves_goods() {
    let cell = cell_pos(DESK_FAR, 1, 0, 0);
    let spot = Spot { along: 1, up: 0 };
    let mut bays = Bays::default();
    setup_bay(&mut bays, DESK_FAR, &BTreeMap::from([(cell, spot)]));

    // Fill rack with CELL items of ITEM_ORE.
    assert_eq!(bays.deliver(DESK_FAR, ITEM_ORE, CELL), CELL);
    bays.advance(60_000);
    assert_eq!(bays.stored(DESK_FAR)[&ITEM_ORE], CELL);

    // Fetch until outbound reaches DOCK; verify no overfill occurs.
    assert!(bays.set_order(DESK_FAR, Some(ITEM_ORE)));
    bays.advance(60_000);
    assert_eq!(bays.docks(DESK_FAR).unwrap().1[&ITEM_ORE], DOCK);
    assert!(bays.stored(DESK_FAR).is_empty());

    // Refill rack and saturate outbound to DOCK - PALLET + 1 so next fetch must wait.
    assert_eq!(bays.deliver(DESK_FAR, ITEM_ORE, PALLET), PALLET);
    bays.advance(10_000);
    let drain = PALLET - 1;
    assert_eq!(bays.collect(DESK_FAR, ITEM_ORE, drain), drain);
    let remaining_outbound = DOCK - drain;
    bays.advance(10_000);
    assert_eq!(
        bays.docks(DESK_FAR).unwrap().1[&ITEM_ORE],
        remaining_outbound
    );
    assert_eq!(bays.stored(DESK_FAR)[&ITEM_ORE], PALLET);

    // Collecting 1 more frees exactly one PALLET of space; fetch starts and changes order mid-leg.
    assert_eq!(bays.collect(DESK_FAR, ITEM_ORE, 1), 1);
    bays.advance(TICK_MS);
    assert_eq!(bays.crane(DESK_FAR).unwrap().spot, spot);
    assert!(bays.set_order(DESK_FAR, Some(ITEM_BAR)));
    bays.advance(10_000);
    assert_eq!(bays.stored(DESK_FAR)[&ITEM_ORE], PALLET);
    assert_eq!(
        bay_total(&bays, DESK_FAR),
        BTreeMap::from([(ITEM_ORE, remaining_outbound - 1 + PALLET)])
    );
}

#[test]
fn crane_toggle_rack_relocation_and_mid_fetch_removal() {
    let cell_a = cell_pos(DESK_FAR, 1, 0, 0);
    let cell_b = cell_pos(DESK_FAR, 2, 0, 0);
    let spot_near = Spot { along: 1, up: 0 };
    let spot_moved = Spot { along: 3, up: 1 };

    let mut bays = Bays::default();
    setup_bay(&mut bays, DESK_FAR, &BTreeMap::from([(cell_a, spot_near)]));
    assert_eq!(bays.deliver(DESK_FAR, ITEM_ORE, 40), 40);
    bays.advance(10_000);

    // Relocating a rack preserves its stored goods and updates its reported spot.
    let moved = BTreeMap::from([(cell_a, spot_moved), (cell_b, spot_near)]);
    assert!(bays.set_racks(DESK_FAR, &moved).is_empty());
    assert_eq!(bays.racks(DESK_FAR).collect::<BTreeMap<_, _>>(), moved);
    assert_eq!(bays.stored(DESK_FAR)[&ITEM_ORE], 40);

    // Unmanning hides crane and freezes progress.
    assert!(bays.set_order(DESK_FAR, Some(ITEM_ORE)));
    bays.advance(TICK_MS);
    let left_before = bays.crane(DESK_FAR).unwrap().left_ms;
    bays.set_crane(DESK_FAR, false);
    assert!(bays.crane(DESK_FAR).is_none());
    bays.advance(5_000);
    bays.set_crane(DESK_FAR, true);
    assert_eq!(bays.crane(DESK_FAR).unwrap().left_ms, left_before);

    // Removing the target cell mid-Fetch spills its goods and crane returns empty.
    let spilled = bays.set_racks(DESK_FAR, &BTreeMap::from([(cell_b, spot_near)]));
    assert_eq!(spilled, vec![(cell_a, ITEM_ORE, 40)]);
    bays.advance(10_000);
    assert!(bays.crane(DESK_FAR).unwrap().load.is_none());
    assert!(bays.stored(DESK_FAR).is_empty());
    assert!(bays.docks(DESK_FAR).unwrap().1.is_empty());
}

#[test]
fn sub_tick_determinism_and_save_load_round_trip() {
    let racks = BTreeMap::from([
        (cell_pos(DESK_NEG, 1, 0, 0), Spot { along: 2, up: 0 }),
        (cell_pos(DESK_NEG, 2, 0, 0), Spot { along: 3, up: 0 }),
    ]);

    let mut a = Bays::default();
    setup_bay(&mut a, DESK_NEG, &racks);
    a.deliver(DESK_NEG, ITEM_ORE, 64);
    a.deliver(DESK_NEG, ITEM_BAR, 12);
    a.set_order(DESK_NEG, Some(ITEM_ORE));
    let mut b = a.clone();
    // Advance by sub-tick steps that do not divide TICK_MS evenly.
    for step in [0, 13, 19, 18, 41, 29, 30] {
        a.advance(step);
    }
    b.advance(150);
    assert_eq!(a, b);
    assert_eq!(a.save(), b.save());
    // Round-trip mid-flight with non-zero sub-tick remainder.
    a.advance(17);
    let mut loaded = Bays::load(&a.save()).unwrap();
    assert_eq!(loaded, a);
    loaded.advance(33);
    a.advance(33);
    assert_eq!(loaded.save(), a.save());
    // Round-trip during Fetch return leg with goods on the crane.
    loaded.advance(20_000);
    loaded.deliver(DESK_NEG, ITEM_ORE, 20);
    let _ = loaded.set_order(DESK_NEG, Some(ITEM_ORE));
    let mut seen_fetch_back = false;
    for _ in 0..200 {
        loaded.advance(TICK_MS);
        let c = loaded.crane(DESK_NEG).unwrap();
        if c.back && c.load.is_some() {
            seen_fetch_back = true;
            let mid = Bays::load(&loaded.save()).unwrap();
            assert_eq!(mid, loaded);
            break;
        }
    }
    assert!(seen_fetch_back);
    assert_eq!(
        bay_total(&loaded, DESK_NEG),
        BTreeMap::from([(ITEM_ORE, 84), (ITEM_BAR, 12)])
    );
}

#[test]
fn save_rejects_corrupted_payloads_and_error_formats() {
    let err = Bays::load(&[]).unwrap_err();
    assert_eq!(err, LoadError);
    assert!(!err.to_string().is_empty());
    let _: &dyn std::error::Error = &err;

    let racks = BTreeMap::from([(cell_pos(DESK_FAR, 1, 0, 0), Spot { along: 1, up: 0 })]);
    let mut bays = Bays::default();
    setup_bay(&mut bays, DESK_FAR, &racks);
    bays.deliver(DESK_FAR, ITEM_ORE, 32);
    bays.advance(17);
    let good = bays.save();

    for len in 0..good.len() {
        assert!(Bays::load(&good[..len]).is_err(), "len={len}");
    }
    let mut bad_ver = good.clone();
    bad_ver[0] = 99;
    assert!(Bays::load(&bad_ver).is_err());
    let mut trailing = good.clone();
    trailing.push(0);
    assert!(Bays::load(&trailing).is_err());
    let mut bad_rest = good.clone();
    bad_rest[1..9].copy_from_slice(&TICK_MS.to_le_bytes());
    assert!(Bays::load(&bad_rest).is_err());
    let mut pos_bytes = Vec::new();
    mw_coord::put3(&mut pos_bytes, DESK_FAR);
    let mut bad_flag = good.clone();
    bad_flag[1 + 8 + 8 + pos_bytes.len()] = 2;
    assert!(Bays::load(&bad_flag).is_err());
}
