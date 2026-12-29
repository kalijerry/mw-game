//! 海战区的“重来”：踩台走整区重搭，上一局的船不留下。

use mw_trials::{Step, Tour, MAP_ID};
use mw_world::Coord;
use served::Served;
use std::time::Duration;

mod served;

fn stand(tour: &mut Tour, feet: [f64; 3]) -> Step {
    tour.step([0.0; 3], Duration::ZERO);
    tour.step(feet, Duration::from_millis(1100))
}

/// 大厅里通往海战区的台和到场指令。
fn to_naval(tour: &mut Tour) -> (Vec<String>, [f64; 3]) {
    let ground = f64::from(mw_worldgen::FLAT_SURFACE as u32) + 1.05;
    for z in (-60..0).step_by(4) {
        for x in (-15..=15).step_by(3) {
            let feet = [f64::from(x) + 0.5, ground, f64::from(z) + 0.5];
            tour.step([0.0; 3], Duration::ZERO);
            if !matches!(tour.step(feet, Duration::ZERO), Step::Waiting(t) if t.id == "naval") {
                continue;
            }
            let Step::Go(trip) = stand(tour, feet) else {
                panic!("台上站够了没出发");
            };
            assert!(trip.raise);
            let tp = trip.commands.iter().find_map(|c| c.strip_prefix("/tp "));
            let v: Vec<f64> = tp
                .expect("没有落脚点")
                .split(' ')
                .map(|n| n.parse().unwrap())
                .collect();
            return (trip.commands, [v[0], v[1], v[2]]);
        }
    }
    panic!("大厅里没有海战区的传送台");
}

#[test]
fn the_red_pad_rebuilds_the_sea_with_three_ships() {
    let s = Served::trial(MAP_ID);
    let mut tour = Tour::new();
    let (first, [x, y, z]) = to_naval(&mut tour);
    assert!(!first.iter().any(|c| c == "/clear"));
    s.raise("naval");
    // 重来台在到场点东边 7 格、南边 2 格。
    let pad = [x + 7.0, y, z + 2.0];
    tour.step([0.0; 3], Duration::ZERO);
    assert!(
        matches!(tour.step(pad, Duration::ZERO), Step::Resetting(t) if t.id == "naval"),
        "重来台不在 {pad:?}"
    );
    let Step::Go(trip) = stand(&mut tour, pad) else {
        panic!("站够了没重来");
    };
    assert!(trip.raise);
    assert_eq!(trip.commands[0], "/clear");
    assert!(trip
        .commands
        .iter()
        .any(|c| c.starts_with("/give shell_heavy_ap")));
    s.raise("naval");
    // 拿掉两次搭出来还在的船：只该有后一次的三艘。
    let near = |v: f64| v.floor() as Coord;
    let (cx, cz) = (near(x), near(z));
    let left = s.stage(move |w| {
        w.scrap_craft([cx - 200, cz - 200], [cx + 200, cz + 200])
            .unwrap()
    });
    assert_eq!(left, 3);
}
