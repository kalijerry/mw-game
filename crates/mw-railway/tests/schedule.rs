//! 运行图和调度：正点、装满才走、混编和运行记录。

mod kit;

use kit::*;
use mw_railway::{Event, Pos, Railway};

fn straight(length: i64) -> (Railway, Pos, Pos) {
    let mut r = Railway::new(RULES);
    lay(&mut r, 0..=length, 0);
    let a = station(&mut r, 0, 0, 1);
    let b = station(&mut r, length, 0, 1);
    (r, a, b)
}

fn loaded_yard(a: Pos, ore: u64) -> Yard {
    let mut yard = Yard::default();
    yard.steam_train(a, BULK, 2);
    yard.fuel(a);
    yard.give(a, ORE, ore);
    yard
}

fn count(r: &mut Railway, event: Event) -> u32 {
    r.take_delivered().events.get(&event).copied().unwrap_or(0)
}

#[test]
fn a_timetable_the_train_can_keep_counts_every_departure_on_time() {
    let (mut r, a, _) = straight(200);
    let mut yard = loaded_yard(a, 100_000);
    assert!(r.set_slot(a, 120));
    run(&mut r, &mut yard, 1500);
    let events = r.take_delivered().events;
    let on_time = events.get(&Event::OnTime).copied().unwrap_or(0);
    assert!(on_time >= 10, "{on_time}");
    assert_eq!(events.get(&Event::Fast), events.get(&Event::OnTime));
    assert_eq!(events.get(&Event::Streak).copied(), Some(on_time / 5));
    assert_eq!(r.view(a).unwrap().streak, u64::from(on_time));
}

#[test]
fn a_timetable_too_tight_for_the_round_trip_is_never_on_time() {
    let (mut r, a, _) = straight(200);
    let mut yard = loaded_yard(a, 100_000);
    assert!(r.set_slot(a, 20));
    run(&mut r, &mut yard, 1500);
    assert_eq!(count(&mut r, Event::OnTime), 0);
    assert_eq!(r.view(a).unwrap().streak, 0);
}

#[test]
fn waiting_for_a_full_load_holds_a_half_empty_train() {
    for (wait, delivered) in [(false, 100), (true, 0)] {
        let (mut r, a, b) = straight(200);
        let mut yard = loaded_yard(a, 100);
        assert!(r.set_wait_full(a, wait));
        run(&mut r, &mut yard, 600);
        assert_eq!(yard.got(b, ORE), delivered, "装满才走={wait}");
    }
    let (mut r, a, _) = straight(200);
    let mut yard = loaded_yard(a, 1024);
    assert!(r.set_wait_full(a, true));
    run(&mut r, &mut yard, 600);
    assert_eq!(count(&mut r, Event::Full), 1);
}

#[test]
fn timetable_and_station_rules_survive_a_save() {
    let (mut r, a, b) = straight(200);
    let mut yard = loaded_yard(a, 100_000);
    assert!(r.set_slot(a, 120) && r.set_wait_full(a, true) && r.set_priority(b, true));
    run(&mut r, &mut yard, 500);
    let loaded = Railway::load(RULES, &r.save()).unwrap();
    assert_eq!(loaded.view(a), r.view(a));
    assert_eq!(loaded.save(), r.save());
    assert!(loaded.view(b).unwrap().priority);
}
