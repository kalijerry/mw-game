//! 防护额度：带什么部件决定能在外域待多久。

use mw_voyage::capsule::SHIPS;
use mw_voyage::protect::{suit_from, Event, Gauge, RECHARGE_UNITS};
use mw_worldgen::world_region_environments::Place;

/// 户外一直走到送回为止，返回秒数。
fn stay(region: &str, parts: &[&str]) -> u64 {
    let ship = SHIPS.iter().find(|s| s.region == region).unwrap();
    let suit = suit_from(|key| parts.contains(&key));
    let mut gauge = Gauge::default();
    (1..2000)
        .find(|_| gauge.step(&ship.env, &suit, Place::Outdoors, 1000) == Event::Recall)
        .unwrap()
}

#[test]
fn parts_stretch_the_stay_in_each_land() {
    let full = [
        "suit_core",
        "suit_insulation",
        "suit_seal",
        "suit_shield_t3",
    ];
    assert_eq!(stay("near", &[]), 200);
    assert_eq!(stay("far", &[]), 150);
    assert_eq!(stay("deep", &[]), 100);
    for region in ["near", "far", "deep"] {
        assert_eq!(stay(region, &full), 600);
    }
    // 没有核心，部件不起作用。
    assert_eq!(stay("deep", &full[1..]), 100);
}

#[test]
fn shelter_recovers_and_warnings_come_once_per_quarter() {
    let env = SHIPS[0].env;
    let suit = suit_from(|_| false);
    let mut gauge = Gauge::default();
    let said: Vec<Event> = (0..190)
        .map(|_| gauge.step(&env, &suit, Place::Outdoors, 1000))
        .filter(|e| *e != Event::Quiet)
        .collect();
    assert_eq!(said, [Event::Below(75), Event::Below(50), Event::Below(25)]);
    assert!(gauge.wants_recharge());
    let low = gauge.units();
    gauge.recharge(&env, &suit);
    assert_eq!(gauge.units(), low + RECHARGE_UNITS);
    gauge.step(&env, &suit, Place::Shelter, 60_000);
    assert_eq!(gauge.units(), 600);
}
