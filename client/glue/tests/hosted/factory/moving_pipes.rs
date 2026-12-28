//! 物品管两头接箱子和粉碎机，东西南北四个走向；传动轴加齿轮箱四个走向（#3699）。
use super::machine_kit::{order, window, CONFIGURE, FUEL, INSERT};
use super::moving_kit::{along, reopen, DIRS};
use crate::kit::{fill, held, run_ms};
use crate::world;

/// 箭头序号：+x、-x、+y、-y、+z、-z。
const ARROWS: [u32; 4] = [4, 1, 5, 0];

/// 机器、进料和出料；`electric` 时由发电机经电缆供电，否则挨着一台风轮。
struct Job {
    machine: &'static str,
    feed: (&'static str, u32),
    made: (&'static str, u32),
    electric: bool,
}

const CRUSH: Job = Job {
    machine: "crusher",
    feed: ("iron_ore", 8),
    made: ("iron_dust", 12),
    electric: false,
};
const ELECTRIC: Job = Job {
    electric: true,
    ..CRUSH
};

fn pipes(job: &Job, way: usize, reload: bool) {
    let mut w = world(7);
    let dir = DIRS[way];
    let b = &mut w.bench;
    let names = [
        "chest", "pipe_t0", "pipe_t0", "crusher", "pipe_t0", "pipe_t0", "chest",
    ];
    for (k, name) in (-3..).zip(names) {
        b.set(along(dir, k, 2, 2), &format!("base:{name}")).unwrap();
    }
    if job.electric {
        b.set(along(dir, 0, 3, 2), "base:cable").unwrap();
        b.set(along(dir, 0, 4, 2), "base:generator").unwrap();
        b.beats(5).unwrap();
        let p = along(dir, 0, 4, 2);
        let generator = b.at(p[0], p[1], p[2]);
        b.hold("coal", 8).unwrap();
        order(b, generator, FUEL, "coal", 8);
    } else {
        b.set(along(dir, 0, 3, 2), "base:wind_hub").unwrap();
        b.beats(5).unwrap();
    }
    // 出料那两节指向成品箱。
    for k in [1, 2] {
        let p = along(dir, k, 2, 2);
        let cell = b.at(p[0], p[1], p[2]);
        order(b, cell, CONFIGURE, &format!("arrow:{}", ARROWS[way]), 1);
    }
    let (a, z) = (along(dir, -3, 2, 2), along(dir, 3, 2, 2));
    let (from, to) = (b.at(a[0], a[1], a[2]), b.at(z[0], z[1], z[2]));
    fill(b, from, job.feed.0, job.feed.1);
    if reload {
        run_ms(b, 2_000);
        w = reopen(w);
    }
    let b = &mut w.bench;
    run_ms(b, 120_000);
    assert_eq!(held(b, from, job.feed.0), 0, "原料箱应当抽空");
    assert_eq!(held(b, to, job.made.0), job.made.1, "{}", job.machine);
}

#[test]
fn item_pipes_feed_and_empty_a_crusher_in_each_direction() {
    for way in 0..4 {
        pipes(&CRUSH, way, false);
    }
}
#[test]
fn reopened_item_pipes_keep_moving_in_each_direction() {
    for way in 0..4 {
        pipes(&CRUSH, way, true);
    }
}

#[test]
fn a_grid_powered_crusher_is_fed_and_emptied_in_each_direction() {
    for way in 0..4 {
        pipes(&ELECTRIC, way, false);
    }
}
#[test]
fn a_reopened_grid_crusher_keeps_working_in_each_direction() {
    for way in 0..4 {
        pipes(&ELECTRIC, way, true);
    }
}

/// 风轮经两节传动轴、一个拐弯的齿轮箱带动粉碎机。
fn shafts(way: usize, reload: bool) {
    let mut w = world(7);
    let dir = DIRS[way];
    let b = &mut w.bench;
    let side = if dir[0] == 0 { [1, 0] } else { [0, 1] };
    let hub = [side[0] * 2, 2, side[1] * 2];
    let step = |k: i32, turn: i32| {
        [
            hub[0] + dir[0] * k + side[0] * turn,
            2,
            hub[2] + dir[2] * k + side[1] * turn,
        ]
    };
    b.set(step(0, 0), "base:wind_hub").unwrap();
    let shaft = if dir[0] == 0 {
        "base:drive_shaft:z"
    } else {
        "base:drive_shaft:x"
    };
    b.set(step(1, 0), shaft).unwrap();
    b.set(step(2, 0), shaft).unwrap();
    b.set(step(3, 0), "base:gearbox").unwrap();
    let p = step(3, 1);
    b.set(p, "base:crusher").unwrap();
    b.beats(5).unwrap();
    let at = b.at(p[0], p[1], p[2]);
    b.hold("iron_ore", 8).unwrap();
    order(b, at, INSERT, "iron_ore", 8);
    if reload {
        w = reopen(w);
    }
    let b = &mut w.bench;
    run_ms(b, 120_000);
    let out = window(b, at).outputs;
    assert_eq!(out, vec![("iron_dust".to_owned(), 12)], "传动应当带得动");
}

#[test]
fn shafts_and_a_gearbox_drive_a_crusher_in_each_direction() {
    for way in 0..4 {
        shafts(way, false);
    }
}
#[test]
fn reopened_shafts_keep_driving_in_each_direction() {
    for way in 0..4 {
        shafts(way, true);
    }
}
