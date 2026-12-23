//! 村民寻路与避障测试：隔墙绕行、避开深水、大坐标与五十位村民每帧耗时实测。

use super::*;
use mw_behavior::Cell;
use std::time::Instant;

const SOLID: Cell = Cell::whole(true, false);
const WATER: Cell = Cell::whole(false, true);
const AIR: Cell = Cell::whole(false, false);

fn flat_with(extra: impl Fn([Coord; 3]) -> Option<Cell>) -> impl Fn([Coord; 3]) -> Option<Cell> {
    move |p| {
        if let Some(c) = extra(p) {
            return Some(c);
        }
        Some(if p[1] < 5 { SOLID } else { AIR })
    }
}

fn dist_mm(a: [Coord; 3], home: [Coord; 3]) -> f64 {
    let dx = (a[0] - (home[0] * 1_000 + 500)) as f64;
    let dz = (a[2] - (home[2] * 1_000 + 500)) as f64;
    dx.hypot(dz)
}

#[test]
fn walks_around_a_wall_to_reach_home() {
    // 墙在 x = 4, z = 2..=8, y = 5..=6；起点在 (1, 5, 5)，落脚点在 (8, 5, 5)。
    let cells = flat_with(|p| {
        (p[0] == 4 && (2..=8).contains(&p[2]) && (5..=6).contains(&p[1])).then_some(SOLID)
    });
    let home = [8, 5, 5];
    let who = Walker { seed: 42, id: 1 };
    let mut pos = [1_500, 5_000, 5_500];
    let mut yaw = 90_000;
    for step in 1..=600 {
        let now = step * VILLAGER_STEP_MS;
        (pos, yaw) = walk_villager(who, home, now, VILLAGER_STEP_MS, pos, yaw, &cells);
        let cell = pos.map(|v| v.div_euclid(1_000));
        assert_ne!(cells(cell), Some(SOLID), "第 {step} 步穿进墙里：{pos:?}");
        if dist_mm(pos, home) <= VILLAGER_ROAM_MM as f64 {
            return;
        }
    }
    panic!("没能绕墙回到落脚点，停在：{pos:?}");
}

#[test]
fn avoids_deep_water_and_routes_over_dry_ground() {
    // 墙在 x = 4, z = 2..=8；南侧 z = 9..=12 是深水（只剩北侧 z <= 1 干路）。
    let cells = flat_with(|p| {
        if p[0] == 4 && (2..=8).contains(&p[2]) && (5..=6).contains(&p[1]) {
            return Some(SOLID);
        }
        if (9..=12).contains(&p[2]) && (1..=4).contains(&p[1]) {
            return Some(WATER);
        }
        None
    });
    let home = [8, 5, 5];
    let who = Walker { seed: 7, id: 2 };
    let mut pos = [1_500, 5_000, 5_500];
    let mut yaw = 90_000;
    let mut reached = false;
    for step in 1..=700 {
        let now = step * VILLAGER_STEP_MS;
        (pos, yaw) = walk_villager(who, home, now, VILLAGER_STEP_MS, pos, yaw, &cells);
        assert!(!wet(&cells, pos), "第 {step} 步走进深水：{pos:?}");
        if dist_mm(pos, home) <= VILLAGER_ROAM_MM as f64 {
            reached = true;
            break;
        }
    }
    assert!(reached, "没能走干路绕墙回到落脚点，停在：{pos:?}");
}

#[test]
fn does_not_step_into_deep_water_when_home_is_across_river() {
    // 宽深河横跨 x = 4..=6，没有桥。
    let cells =
        flat_with(|p| ((4..=6).contains(&p[0]) && (1..=4).contains(&p[1])).then_some(WATER));
    let home = [10, 5, 5];
    let who = Walker { seed: 11, id: 3 };
    let mut pos = [1_500, 5_000, 5_500];
    let mut yaw = 90_000;
    for step in 1..=300 {
        let now = step * VILLAGER_STEP_MS;
        (pos, yaw) = walk_villager(who, home, now, VILLAGER_STEP_MS, pos, yaw, &cells);
        assert!(!wet(&cells, pos), "第 {step} 步踏入河里：{pos:?}");
        assert!(pos[0] < 4_000, "越过了岸边：{pos:?}");
    }
}

#[test]
fn swims_out_when_placed_in_water() {
    let cells = flat_with(|p| (p[0] < 4 && (1..=4).contains(&p[1])).then_some(WATER));
    let home = [6, 5, 5];
    let who = Walker { seed: 13, id: 4 };
    let mut pos = [2_500, 4_500, 5_500];
    let mut yaw = 0;
    for step in 1..=200 {
        let now = step * VILLAGER_STEP_MS;
        (pos, yaw) = walk_villager(who, home, now, VILLAGER_STEP_MS, pos, yaw, &cells);
        if !wet(&cells, pos) {
            assert!(pos[0] >= 4_000, "上岸位置异常：{pos:?}");
            return;
        }
    }
    panic!("没能从水里游回岸上：{pos:?}");
}

#[test]
fn handles_large_64bit_world_coordinates() {
    let ox: Coord = 10_000_000_000;
    let oz: Coord = -10_000_000_000;
    let cells = flat_with(|p| {
        (p[0] == ox + 4 && (oz + 2..=oz + 8).contains(&p[2]) && (5..=6).contains(&p[1]))
            .then_some(SOLID)
    });
    let home = [ox + 8, 5, oz + 5];
    let who = Walker { seed: 99, id: 5 };
    let mut pos = [(ox + 1) * 1_000 + 500, 5_000, (oz + 5) * 1_000 + 500];
    let mut yaw = 90_000;
    for step in 1..=600 {
        let now = step * VILLAGER_STEP_MS;
        (pos, yaw) = walk_villager(who, home, now, VILLAGER_STEP_MS, pos, yaw, &cells);
        assert!(!wet(&cells, pos));
        if dist_mm(pos, home) <= VILLAGER_ROAM_MM as f64 {
            return;
        }
    }
    panic!("大坐标下没能绕墙回到落脚点：{pos:?}");
}

#[test]
fn bench_fifty_villagers_per_frame_is_deterministic_and_fast() {
    let walled = flat_with(|p| {
        (p[0] == 4 && (2..=8).contains(&p[2]) && (5..=6).contains(&p[1])).then_some(SOLID)
    });
    let open = flat_with(|_| None);
    let home = [8, 5, 5];
    let count = 50_usize;
    let frames = 20_u64;

    let run = |cells: &Cells<'_>, start_x: Coord| {
        let mut state: Vec<([Coord; 3], i32)> = (0..count)
            .map(|i| {
                (
                    [
                        start_x * 1_000 + 500,
                        5_000,
                        (3 + (i % 5) as Coord) * 1_000 + 500,
                    ],
                    90_000,
                )
            })
            .collect();
        let t0 = Instant::now();
        for f in 1..=frames {
            let now = f * VILLAGER_STEP_MS;
            for (i, (pos, yaw)) in state.iter_mut().enumerate() {
                let who = Walker {
                    seed: 42,
                    id: i as u64 + 1,
                };
                (*pos, *yaw) = walk_villager(who, home, now, VILLAGER_STEP_MS, *pos, *yaw, cells);
            }
        }
        (state, t0.elapsed())
    };

    let (open_a, open_dt) = run(&open, 6);
    let (open_b, _) = run(&open, 6);
    assert_eq!(open_a, open_b, "平地推进必须确定性一致");

    let (wall_a, wall_dt) = run(&walled, 1);
    let (wall_b, _) = run(&walled, 1);
    assert_eq!(wall_a, wall_b, "隔墙绕行必须确定性一致");

    eprintln!(
        "50 villagers x {frames} frames: open={:.3} ms/frame, walled={:.3} ms/frame",
        open_dt.as_secs_f64() * 1_000.0 / frames as f64,
        wall_dt.as_secs_f64() * 1_000.0 / frames as f64,
    );
}
