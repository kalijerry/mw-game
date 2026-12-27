//! 闭塞和会让：单线、会让站、复线的通过能力，以及长线路的耗时。

mod kit;

use kit::*;
use mw_railway::{Pos, Railway, TrainMark};

/// 两条线路对开，共用中间一段：西头两座站在 z=-4 和 z=4，经支线并到 z=0。
/// `loop_at` 在中点给一个会让站，`double` 整段修成复线。
struct Shared {
    r: Railway,
    ends: [[Pos; 2]; 2],
}

const LENGTH: i64 = 300;

fn shared(looped: bool, double: bool) -> Shared {
    let mut r = Railway::new(RULES);
    // 两端：两股到发线，各自出站信号之后在咽喉汇合。
    for (from, to) in [(0, 20), (LENGTH - 20, LENGTH)] {
        lay(&mut r, from..=to, 0);
    }
    lay(&mut r, 0..=20, 2);
    lay(&mut r, LENGTH - 20..=LENGTH, 2);
    lay(&mut r, 21..=LENGTH - 21, 0);
    for x in [19, 21, LENGTH - 21, LENGTH - 19] {
        r.set_rail([x, 0, 0], SIGNAL);
    }
    for x in [20, LENGTH - 20] {
        r.set_rail([x, 0, 1], SIGNAL);
    }
    let second = if double {
        Some((24, LENGTH - 24))
    } else if looped {
        Some((LENGTH / 2 - 20, LENGTH / 2 + 20))
    } else {
        None
    };
    if let Some((west, east)) = second {
        lay(&mut r, west..=east, 2);
        for x in [west, east] {
            r.set_rail([x, 0, 1], BEDDED);
        }
        for z in [0, 2] {
            r.set_rail([west + 2, 0, z], SIGNAL);
            r.set_rail([east - 2, 0, z], SIGNAL);
            r.set_rail([LENGTH / 2, 0, z], SIDING);
        }
    }
    let west = station(&mut r, 4, 0, 1);
    let east = station(&mut r, LENGTH - 4, 0, 1);
    let west2 = station(&mut r, 8, 4, 2);
    let east2 = station(&mut r, LENGTH - 8, 4, 2);
    Shared {
        r,
        ends: [[west, east], [east2, west2]],
    }
}

fn delivered(mut s: Shared) -> [u64; 2] {
    let mut yard = Yard::default();
    for [from, _] in s.ends {
        yard.steam_train(from, BULK, 2);
        yard.fuel(from);
        yard.give(from, ORE, 1_000_000);
    }
    run(&mut s.r, &mut yard, 1800);
    s.ends.map(|[_, to]| yard.got(to, ORE))
}

#[test]
fn a_loop_and_double_track_raise_throughput() {
    let single = delivered(shared(false, false));
    let looped = delivered(shared(true, false));
    let double = delivered(shared(false, true));
    println!("单线 {single:?} 会让站 {looped:?} 复线 {double:?}");
    let sum = |v: [u64; 2]| v[0] + v[1];
    assert!(single.iter().all(|&n| n > 0), "单线也能走：{single:?}");
    assert!(looped.iter().all(|&n| n > 0), "会让站不能堵死：{looped:?}");
    assert!(sum(looped) > sum(single));
    assert!(sum(double) >= sum(looped));
}

#[test]
fn marks_move_along_the_track_between_updates() {
    let mut s = shared(false, false);
    let mut yard = Yard::default();
    let from = s.ends[0][0];
    yard.steam_train(from, BULK, 2);
    yard.fuel(from);
    yard.give(from, ORE, 1000);
    run(&mut s.r, &mut yard, 20);
    let marks: Vec<TrainMark> = s.r.marks(from, 400);
    let mark = marks
        .iter()
        .find(|m| m.speed > 0)
        .expect("车在路上")
        .clone();
    let before = mark.pose(0).0[0];
    let after = mark.clone().after(1000).pose(0).0[0];
    assert!((after - before - mark.speed as f64 / 1000.0).abs() < 0.01);
    assert!(mark.pose(2).0[0] < before);
    assert!(s.r.marks([9000, 0, 9000], 100).is_empty());
}

#[test]
#[ignore = "手动量耗时"]
fn ten_thousand_cells_of_track() {
    let mut r = Railway::new(RULES);
    let mut yard = Yard::default();
    for i in 0..10_i64 {
        let z = i * 40;
        lay(&mut r, 0..=1000, z);
        let a = station(&mut r, 0, z, i as u16 + 1);
        station(&mut r, 1000, z, i as u16 + 1);
        yard.steam_train(a, BULK, 8);
        yard.fuel(a);
        yard.give(a, ORE, 1_000_000);
    }
    let start = std::time::Instant::now();
    run(&mut r, &mut yard, 3600);
    let bytes = r.save().len();
    println!(
        "一小时游戏时间用了 {:?}，存档 {bytes} 字节",
        start.elapsed()
    );
}

#[test]
fn trains_that_wait_at_a_loop_are_counted_as_meets() {
    let mut s = shared(true, false);
    let mut yard = Yard::default();
    for [from, _] in s.ends {
        yard.steam_train(from, BULK, 2);
        yard.fuel(from);
        yard.give(from, ORE, 1_000_000);
    }
    run(&mut s.r, &mut yard, 1800);
    let events = s.r.take_delivered().events;
    assert!(events.get(&mw_railway::Event::Meet).is_some_and(|&n| n > 0));
}
