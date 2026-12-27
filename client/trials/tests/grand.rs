//! 大地图：传送台认人，各区能在开着的世界里现搭。

mod served;

use mw_trials::{Step, Tour, MAP_ID};
use mw_worldgen::FLAT_SURFACE;
use served::Served;
use std::time::Duration;

fn ground(x: f64, z: f64) -> [f64; 3] {
    [x, FLAT_SURFACE as f64 + 1.05, z]
}

#[test]
fn a_pad_takes_you_after_standing_and_raises_once() {
    let mut tour = Tour::new();
    let second = Duration::from_secs(1);
    // 出生点不是台；第一排第一个台在西北方。
    assert!(matches!(tour.step(ground(0.5, 0.5), second), Step::Away));
    let first = ground(-14.5, -3.5);
    assert!(matches!(tour.step(first, second / 2), Step::Waiting(_)));
    let Step::Go(trip) = tour.step(first, second / 2) else {
        panic!("站够一秒应当出发");
    };
    assert!(trip.raise);
    assert!(trip.commands.iter().any(|c| c.starts_with("/tp ")));
    assert!(matches!(tour.step(first, second), Step::Away));
    tour.step(ground(0.5, 0.5), second);
    let Step::Go(again) = tour.step(first, second) else {
        panic!("走开再站回来应当再出发");
    };
    assert_eq!(again.to.id, trip.to.id);
    assert!(!again.raise);
}

/// 几种不同搭法的区挨个搭进同一个世界：小场景、样板厂房、重叠过的另一座厂房、整座厂区。
#[test]
fn zones_raise_into_one_open_world() {
    let served = Served::trial(MAP_ID);
    for id in ["storage", "alum", "copper", "car_campus"] {
        served.raise(id);
    }
}
