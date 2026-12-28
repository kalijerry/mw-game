//! 从进货格到出货格：散货直达、燃料、坡度、编组、电气化和存档。

mod kit;

use kit::*;
use mw_railway::{Cargo, Equipment, Loco, Pos, Railway, Stall};

fn straight(length: i64) -> (Railway, Pos, Pos) {
    let mut r = Railway::new(RULES);
    lay(&mut r, 0..=length, 0);
    let a = station(&mut r, 0, 0, 1);
    let b = station(&mut r, length, 0, 1);
    (r, a, b)
}

/// 各处库存和车上的某件货加起来。
fn total(r: &Railway, yard: &Yard, item: u32) -> u64 {
    let stored = yard.input.iter().chain(&yard.output);
    let stored: u64 = stored
        .filter(|(k, _)| k.1 == Cargo::Item(item))
        .map(|(_, n)| n)
        .sum();
    let riding: u64 = r
        .clone()
        .remove_station([0, 0, -1])
        .iter()
        .filter(|(c, _)| *c == Cargo::Item(item))
        .map(|(_, n)| n)
        .sum();
    stored + riding
}

#[test]
fn a_block_train_carries_ore_and_drops_ash() {
    let (mut r, a, b) = straight(200);
    let mut yard = Yard::default();
    yard.steam_train(a, BULK, 3);
    yard.fuel(a);
    yard.give(a, ORE, 3000);
    run(&mut r, &mut yard, 400);
    assert_eq!(yard.got(b, ORE), 3000);
    assert_eq!(total(&r, &yard, ORE), 3000);
    assert!(yard.got(b, ASH) > 0, "蒸汽机车到站要卸灰渣");
    assert_eq!(r.view(a).unwrap().train.unwrap().0, Loco::Steam);
}

#[test]
fn only_long_hauls_are_counted_as_delivered() {
    for (length, counted) in [(200, 3000), (100, 0)] {
        let (mut r, a, _) = straight(length);
        let mut yard = Yard::default();
        yard.steam_train(a, BULK, 3);
        yard.fuel(a);
        yard.give(a, ORE, 3000);
        run(&mut r, &mut yard, 400);
        let got = r.take_delivered();
        assert_eq!(
            got.cargo.get(&Cargo::Item(ORE)).copied().unwrap_or(0),
            counted,
            "{length} 格"
        );
        assert_eq!(got.trips[0] > 0, counted > 0);
        assert_eq!(got.trips[1..], [0, 0]);
        assert_eq!(r.take_delivered(), Default::default(), "取过就清");
    }
}

#[test]
fn any_step_size_gives_the_same_state() {
    let build = || {
        let (r, a, _) = straight(150);
        let mut yard = Yard::default();
        yard.steam_train(a, BULK, 3);
        yard.fuel(a);
        yard.give(a, ORE, 2000);
        (r, yard)
    };
    let (mut r1, mut y1) = build();
    let (mut r2, mut y2) = build();
    for _ in 0..600 {
        r1.advance(200, &mut y1);
    }
    for _ in 0..120 {
        r2.advance(970, &mut y2);
    }
    r2.advance(120_000 - 970 * 120, &mut y2);
    assert_eq!(r1.save(), r2.save());
    assert_eq!(y1, y2);
}

#[test]
fn a_climb_cuts_the_load_of_every_trip() {
    let delivered = |rise: bool| {
        let mut r = Railway::new(RULES);
        for x in 0..=120_i64 {
            let y = if rise { (x - 40).clamp(0, 12) } else { 0 };
            r.set_rail([x, y, 0], BEDDED);
        }
        let a = station(&mut r, 0, 0, 1);
        let b = [120, if rise { 12 } else { 0 }, -1];
        r.add_station(b);
        assert!(r.set_line(b, 1));
        r.add_equipment([119, b[1], -2], Equipment::Tippler);
        let mut yard = Yard::default();
        yard.steam_train(a, BULK, 3);
        yard.fuel(a);
        yard.give(a, ORE, 100_000);
        run(&mut r, &mut yard, 300);
        yard.got(b, ORE)
    };
    let (flat, hill) = (delivered(false), delivered(true));
    assert!(hill > 0 && hill * 3 < flat * 2, "平 {flat} 坡 {hill}");
}

#[test]
fn mixed_loads_need_a_marshalling_yard() {
    let (mut r, a, b) = straight(100);
    r.add_equipment([2, 0, -3], Equipment::ColdDock);
    r.add_equipment([98, 0, -3], Equipment::ColdDock);
    let mut yard = Yard::default();
    yard.steam_train(a, BULK, 1);
    yard.give(a, COLD, 1);
    yard.fuel(a);
    yard.give(a, ORE, 500);
    yard.give(a, FOOD, 100);
    run(&mut r, &mut yard, 60);
    assert_eq!(r.view(a).unwrap().stall, Some(Stall::NoYard));
    assert_eq!(yard.got(b, ORE), 0);
    for z in [2, 4] {
        lay(&mut r, 0..=12, z);
    }
    run(&mut r, &mut yard, 120);
    assert_eq!((yard.got(b, ORE), yard.got(b, FOOD)), (500, 100));
}

#[test]
fn electric_locomotives_need_wire_and_power() {
    let (mut r, a, b) = straight(100);
    let mut yard = Yard::default();
    yard.give(a, ELECTRIC, 1);
    yard.give(a, BULK, 2);
    yard.give(a, ORE, 100);
    run(&mut r, &mut yard, 30);
    assert_eq!(r.view(a).unwrap().stall, Some(Stall::NoWire));
    for x in 0..=100 {
        let mut rail = BEDDED;
        rail.wired = true;
        r.set_rail([x, 0, 0], rail);
    }
    run(&mut r, &mut yard, 3);
    assert_eq!(r.view(a).unwrap().stall, Some(Stall::NoPower));
    r.add_substation([50, 0, 3]);
    r.set_powered([50, 0, 3], true);
    run(&mut r, &mut yard, 60);
    assert_eq!(yard.got(b, ORE), 100);
}

#[test]
fn missing_parts_are_named() {
    let (mut r, a, _) = straight(100);
    let mut yard = Yard::default();
    run(&mut r, &mut yard, 3);
    assert_eq!(r.view(a).unwrap().stall, Some(Stall::NoTrain));
    yard.steam_train(a, BULK, 1);
    yard.give(a, ORE, 100);
    run(&mut r, &mut yard, 20);
    assert_eq!(r.view(a).unwrap().stall, Some(Stall::NoFuel));
    yard.fuel(a);
    r.remove_rail([50, 0, 0]);
    run(&mut r, &mut yard, 3);
    assert_eq!(r.view(a).unwrap().stall, Some(Stall::NoPath));
}

#[test]
fn a_torn_up_rail_stops_the_train_until_it_is_relaid() {
    let (mut r, a, b) = straight(200);
    let mut yard = Yard::default();
    yard.steam_train(a, BULK, 2);
    yard.fuel(a);
    yard.give(a, ORE, 600);
    run(&mut r, &mut yard, 25);
    assert!(r.view(a).unwrap().running);
    r.remove_rail([150, 0, 0]);
    run(&mut r, &mut yard, 120);
    assert_eq!(yard.got(b, ORE), 0);
    r.set_rail([150, 0, 0], BEDDED);
    run(&mut r, &mut yard, 60);
    assert_eq!(yard.got(b, ORE), 600);
}

#[test]
fn save_and_load_in_mid_journey_changes_nothing() {
    let (mut r, a, _) = straight(200);
    let mut yard = Yard::default();
    yard.steam_train(a, BULK, 3);
    yard.fuel(a);
    yard.give(a, ORE, 3000);
    run(&mut r, &mut yard, 17);
    let mut back = Railway::load(RULES, &r.save()).unwrap();
    let mut other = yard.clone();
    run(&mut r, &mut yard, 100);
    run(&mut back, &mut other, 100);
    assert_eq!(r.save(), back.save());
    assert_eq!(yard, other);
    assert!(Railway::load(RULES, &r.save()[1..]).is_err());
}

#[test]
fn stopping_a_line_returns_the_empty_train() {
    let (mut r, a, _) = straight(100);
    let mut yard = Yard::default();
    yard.steam_train(a, BULK, 2);
    run(&mut r, &mut yard, 3);
    assert!(r.set_line(a, 0));
    run(&mut r, &mut yard, 5);
    assert_eq!((yard.got(a, STEAM), yard.got(a, BULK)), (1, 2));
    assert!(r.view(a).unwrap().train.is_none());
}

#[test]
fn a_parked_train_is_drawn_stretched_along_the_track() {
    let (mut r, a, _) = straight(200);
    let mut yard = Yard::default();
    yard.steam_train(a, BULK, 3);
    run(&mut r, &mut yard, 1);
    let mark = r.marks(a, 400).remove(0);
    let cars: Vec<_> = (0..=mark.cars.len()).map(|c| mark.pose(c).0).collect();
    assert_eq!(cars.len(), 4);
    for pair in cars.windows(2) {
        assert_eq!(
            (pair[0][0] - pair[1][0]).abs(),
            1.0,
            "车厢一节挨一节：{cars:?}"
        );
    }
}
