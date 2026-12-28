//! 按目的地分线和按缺货量发车。

mod kit;

use kit::*;
use mw_railway::{Equipment, Event, Pos, Railway};

/// 起点站在西头，两个目的地在中间和东头。
fn three() -> (Railway, Yard, Pos, Pos, Pos) {
    let mut r = Railway::new(RULES);
    lay(&mut r, 0..=400, 0);
    let home = station(&mut r, 0, 0, 1);
    let near = station(&mut r, 200, 0, 1);
    let far = station(&mut r, 400, 0, 1);
    for (at, x) in [(home, 0), (near, 200), (far, 400)] {
        r.add_equipment([x + 2, 0, at[2] - 1], Equipment::BoxCrane);
    }
    let mut yard = Yard::default();
    yard.steam_train(home, BULK, 2);
    yard.fuel(home);
    (r, yard, home, near, far)
}

#[test]
fn a_train_takes_turns_between_destinations() {
    let (mut r, mut yard, home, near, far) = three();
    yard.give(home, ORE, 2000);
    run(&mut r, &mut yard, 900);
    assert!(yard.got(near, ORE) > 0 && yard.got(far, ORE) > 0);
    let events = r.take_delivered().events;
    assert!(events.get(&Event::Split).is_some_and(|&n| n >= 2));
    assert_eq!(r.view(home).map(|v| v.stops), Some(3));
}

#[test]
fn a_destination_only_gets_the_kinds_it_takes() {
    let (mut r, mut yard, home, near, far) = three();
    // 近处只收集装箱货，远处什么都收：矿石只能去远处。
    assert!(r.set_takes(near, 4));
    assert!(!r.set_takes(near, 6));
    yard.give(home, ORE, 500);
    run(&mut r, &mut yard, 600);
    assert_eq!(yard.got(near, ORE), 0);
    assert!(yard.got(far, ORE) > 0);
}

#[test]
fn a_need_stops_shipments_once_the_destination_is_stocked() {
    let (mut r, mut yard, home, near, far) = three();
    assert!(r.set_need(near, 64));
    assert!(r.set_need(far, 32));
    yard.give(home, ORE, 1000);
    run(&mut r, &mut yard, 1200);
    assert_eq!((yard.got(near, ORE), yard.got(far, ORE)), (64, 32));
    assert_eq!(yard.input[&(home, mw_railway::Cargo::Item(ORE))], 904);
    // 取走一部分，再补到缺货量。
    yard.output.insert((near, mw_railway::Cargo::Item(ORE)), 14);
    run(&mut r, &mut yard, 900);
    assert_eq!(yard.got(near, ORE), 64);
    assert!(r.take_delivered().events.contains_key(&Event::Demand));
}

#[test]
fn settings_and_the_chosen_destination_survive_a_reload() {
    let (mut r, mut yard, home, near, far) = three();
    assert!(r.set_takes(near, 4));
    assert!(r.set_need(far, 128));
    yard.give(home, ORE, 500);
    run(&mut r, &mut yard, 40);
    let back = Railway::load(RULES, &r.save()).expect("reads back");
    for at in [home, near, far] {
        assert_eq!(back.view(at).map(|v| (v.takes, v.need, v.partner)), {
            r.view(at).map(|v| (v.takes, v.need, v.partner))
        });
    }
    assert_eq!(r.view(home).and_then(|v| v.partner), Some(far));
}

#[test]
fn removing_an_idle_destination_keeps_the_train() {
    let (mut r, mut yard, home, near, far) = three();
    run(&mut r, &mut yard, 3);
    assert_eq!(r.view(home).and_then(|v| v.partner), Some(near));
    assert!(r.remove_station(far).is_empty());
    assert!(r.view(home).is_some_and(|v| v.train.is_some()));
    // 只剩一对时拆掉任一头，整列车退回。
    let back = r.remove_station(near);
    assert!(!back.is_empty());
    assert!(r.view(home).is_some_and(|v| v.train.is_none()));
}
