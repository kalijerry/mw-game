use std::collections::BTreeMap;

use mw_high_bay::{Bays, Pos, Spot, CELL, DOCK, PALLET};

const DESK: Pos = [0, 0, 0];
const IRON: u32 = 7;
const COAL: u32 = 9;

fn rack(n: u32) -> BTreeMap<Pos, Spot> {
    let spot = |i| Spot {
        along: i + 1,
        up: 0,
    };
    (0..n)
        .map(|i| ([1, 0, mw_coord::coord(i as i32)], spot(i)))
        .collect()
}

fn warehouse(cells: u32) -> Bays {
    let mut bays = Bays::default();
    bays.open(DESK);
    bays.set_racks(DESK, &rack(cells));
    bays.set_crane(DESK, true);
    bays.set_power(DESK, true);
    bays
}

/// 四处加起来，检验没丢没多。
fn everything(mut bays: Bays) -> BTreeMap<u32, u64> {
    bays.close(DESK)
}

#[test]
fn goods_go_in_and_come_back_out() {
    let mut bays = warehouse(4);
    assert_eq!(bays.deliver(DESK, IRON, 100), 100);
    bays.advance(60_000);
    assert_eq!(bays.stored(DESK), BTreeMap::from([(IRON, 100)]));
    assert_eq!(bays.cells(DESK), (4, 1));
    bays.set_order(DESK, Some(IRON));
    bays.advance(60_000);
    assert_eq!(bays.docks(DESK).unwrap().1[&IRON], 100);
    assert_eq!(bays.collect(DESK, IRON, 30), 30);
    assert_eq!(everything(bays), BTreeMap::from([(IRON, 70)]));
}

#[test]
fn each_item_is_in_one_place_whatever_the_step() {
    let mut a = warehouse(3);
    a.deliver(DESK, IRON, 200);
    a.deliver(DESK, COAL, 50);
    let mut b = a.clone();
    for i in 0..400 {
        a.advance(37);
        if i == 150 {
            a.set_order(DESK, Some(IRON));
        }
        let all = everything(a.clone());
        assert_eq!(all, BTreeMap::from([(IRON, 200), (COAL, 50)]));
    }
    b.advance(150 * 37 + 37);
    b.set_order(DESK, Some(IRON));
    b.advance(249 * 37);
    assert_eq!(a, b);
}

#[test]
fn a_full_warehouse_leaves_goods_at_the_dock() {
    let mut bays = warehouse(1);
    for _ in 0..6 {
        bays.deliver(DESK, IRON, DOCK);
        bays.advance(60_000);
    }
    assert_eq!(bays.stored(DESK)[&IRON], CELL);
    assert_eq!(bays.room(DESK), 0);
}

#[test]
fn removing_a_rack_hands_its_goods_back_and_a_trip_to_it_returns_the_load() {
    let mut bays = warehouse(1);
    bays.deliver(DESK, IRON, PALLET);
    bays.advance(50);
    assert_eq!(bays.crane(DESK).unwrap().load, Some((IRON, PALLET)));
    assert!(bays.set_racks(DESK, &BTreeMap::new()).is_empty());
    bays.advance(10_000);
    assert_eq!(bays.docks(DESK).unwrap().0[&IRON], PALLET);
    bays.set_racks(DESK, &rack(1));
    bays.advance(10_000);
    let spilled = bays.set_racks(DESK, &BTreeMap::new());
    assert_eq!(spilled, [([1, 0, 0], IRON, PALLET)]);
}

#[test]
fn no_power_stops_the_crane_and_a_save_round_trips_mid_trip() {
    let mut bays = warehouse(2);
    bays.deliver(DESK, IRON, 90);
    bays.advance(150);
    bays.set_power(DESK, false);
    let held = bays.clone();
    bays.advance(10_000);
    assert!(!bays.crane(DESK).unwrap().moving);
    assert_eq!(
        bays.crane(DESK).unwrap().left_ms,
        held.crane(DESK).unwrap().left_ms
    );
    bays.set_power(DESK, true);
    bays.advance(100);
    let mut read = Bays::load(&bays.save()).unwrap();
    assert_eq!(read, bays);
    read.advance(30_000);
    assert_eq!(read.stored(DESK)[&IRON], 90);
    assert!(Bays::load(&bays.save()[1..]).is_err());
}
