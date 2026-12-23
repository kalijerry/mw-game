//! 测量 200 只生物同时站在会动的平板甲板与旋转大环上的每帧耗时（手动跑，`--release`）。
//!
//! 运行：`cargo test --release --locked -p mw-passengers --test bench_deck -- --ignored --nocapture`
mod scene;

use mw_motion::{Pose, Quat};
use mw_passengers::{Deck, Passengers, Stage, Walker};
use mw_physics::PhysicsRegistry;
use mw_player::{Bend, CellVec, Medium, VoxelView};
use mw_ring::{Cell, RingShape, Zone};
use mw_space::{Grid, Mover, Placed};
use mw_space_store::SpaceKey;
use scene::{place, Plate, Scene, DT};
use std::time::Instant;

const WARMUP: usize = 30;
const FRAMES: usize = 240;

struct Stats {
    avg_us: f64,
    p50_us: f64,
    p95_us: f64,
    p99_us: f64,
    max_us: f64,
}

fn summarize(mut samples_us: Vec<f64>) -> Stats {
    samples_us.sort_by(f64::total_cmp);
    let n = samples_us.len();
    let pick = |num: usize, den: usize| samples_us[(n.saturating_sub(1) * num) / den];
    let avg_us = samples_us.iter().sum::<f64>() / n as f64;
    Stats {
        avg_us,
        p50_us: pick(50, 100),
        p95_us: pick(95, 100),
        p99_us: pick(99, 100),
        max_us: samples_us[n - 1],
    }
}

fn grid_walkers(count: usize, speed_mm_s: i64, vel: [f64; 3]) -> Vec<Walker> {
    let side = (count as f64).sqrt().ceil() as usize;
    let half = (side / 2) as f64;
    (0..count)
        .map(|i| {
            let x = (i % side) as f64 - half + 0.5;
            let z = (i / side) as f64 - half + 0.5;
            let mut w = scene::walker(i as u64 + 1, [x * 1.5, 1.01, z * 1.5], vel);
            w.speed_mm_s = speed_mm_s;
            w
        })
        .collect()
}

fn bench_flat(count: usize, speed_mm_s: i64, steps: u32) -> Stats {
    let mut s = Scene::flat(40, "base:plain");
    s.steps = steps;
    s.pose.velocity = [6.0, 0.0, 2.0];
    let mut walkers = grid_walkers(count, speed_mm_s, s.pose.velocity);
    let world = Plate {
        half: 100_000,
        top: -100_000,
        material: "base:plain".into(),
    };
    let edge = f64::from(s.plate.half) + 3.0;
    let mut done = 0u64;
    let mut times = Vec::with_capacity(FRAMES);
    for frame in 0..(WARMUP + FRAMES) {
        s.go([0.5, 0.0, 0.0]);
        done += u64::from(steps);
        let deck = Deck {
            key: SpaceKey(1),
            view: &s.plate,
            placed: place(&s.pose),
            reach: ([-edge, -2.0, -edge], [edge, 6.0, edge]),
            gravity: s.gravity,
        };
        let decks = [deck];
        let stage = Stage {
            decks: &decks,
            world: &world,
            materials: &s.materials,
            gravity: s.gravity,
            now_ms: done * 25 / 3,
            steps,
        };
        let t0 = Instant::now();
        let moved = s.crew.step(&stage, &walkers);
        let us = t0.elapsed().as_secs_f64() * 1_000_000.0;
        for m in moved {
            if let Some(w) = walkers.get_mut((m.id - 1) as usize) {
                w.place = m.place;
            }
        }
        if frame >= WARMUP {
            times.push(us);
        }
    }
    summarize(times)
}

struct RingHull(RingShape);

impl VoxelView for RingHull {
    fn medium(&self, c: CellVec) -> Medium {
        let cell = Cell {
            u: mw_coord::delta(c.x, 0),
            h: mw_coord::delta(c.y, 0),
            s: mw_coord::delta(c.z, 0),
        };
        if cell.h < 0 || self.0.is_frame(cell) {
            Medium::Solid
        } else {
            Medium::Air
        }
    }

    fn bend(&self) -> Option<&dyn Bend> {
        None
    }
}

struct Void;

impl VoxelView for Void {
    fn medium(&self, _: CellVec) -> Medium {
        Medium::Air
    }
}

fn bench_ring(count: usize, speed_mm_s: i64, steps: u32) -> Stats {
    let shape = (200..480)
        .filter_map(|along| RingShape::for_dimensions(along, 80))
        .min_by(|a, b| {
            let off = |r: &RingShape| (r.inner_deck_radius() - 50.0).abs();
            off(a).total_cmp(&off(b))
        })
        .unwrap();
    let omega = 0.2;
    let mut angle = 0.0;
    let placed_at = |a: f64| Placed {
        grid: Grid::Ring(shape),
        pose: Pose {
            turn: Quat::about([0.0, 0.0, 1.0], a),
            spin: [0.0, 0.0, omega],
            ..Pose::REST
        },
    };
    let s_mid = (0..80)
        .map(|s| f64::from(s) + 0.5)
        .filter(|&s| shape.zone(s) == Zone::Inner)
        .nth(5)
        .unwrap();
    let p0 = placed_at(0.0);
    let mut walkers: Vec<Walker> = (0..count)
        .map(|i| {
            let u = (i % 40) as f64 * 1.5;
            let s = s_mid + ((i / 40) as f64 - 2.0) * 1.5;
            let spot = p0.leave(Mover {
                at: [u, 0.01, s],
                velocity: [0.0; 3],
            });
            let mut w = scene::walker(i as u64 + 1, spot.at, spot.velocity);
            w.speed_mm_s = speed_mm_s;
            w
        })
        .collect();
    let hull = RingHull(shape);
    let materials = PhysicsRegistry::with_defaults();
    let mut crew = Passengers::new(7);
    let mut done = 0u64;
    let far = f64::INFINITY;
    let mut times = Vec::with_capacity(FRAMES);
    for frame in 0..(WARMUP + FRAMES) {
        angle += omega * DT * f64::from(steps);
        done += u64::from(steps);
        let deck = Deck {
            key: SpaceKey(4),
            view: &hull,
            placed: placed_at(angle),
            reach: ([-far, -1.0, -far], [far, shape.field_leave(), far]),
            gravity: [0.0; 3],
        };
        let decks = [deck];
        let stage = Stage {
            decks: &decks,
            world: &Void,
            materials: &materials,
            gravity: [0.0; 3],
            now_ms: done * 25 / 3,
            steps,
        };
        let t0 = Instant::now();
        let moved = crew.step(&stage, &walkers);
        let us = t0.elapsed().as_secs_f64() * 1_000_000.0;
        for m in moved {
            if let Some(w) = walkers.get_mut((m.id - 1) as usize) {
                w.place = m.place;
            }
        }
        if frame >= WARMUP {
            times.push(us);
        }
    }
    summarize(times)
}

fn report(label: &str, st: &Stats) {
    println!(
        "{label:<36} avg {:7.1} us | p50 {:7.1} us | p95 {:7.1} us | p99 {:7.1} us | max {:7.1} us",
        st.avg_us, st.p50_us, st.p95_us, st.p99_us, st.max_us
    );
}

#[test]
#[ignore]
fn bench_200_creatures_on_deck() {
    for &(count, label_n) in &[(200, "200"), (500, "500")] {
        report(
            &format!("flat {label_n} still (120Hz, steps=1)"),
            &bench_flat(count, 0, 1),
        );
        report(
            &format!("flat {label_n} still (60Hz, steps=2)"),
            &bench_flat(count, 0, 2),
        );
        report(
            &format!("flat {label_n} stroll (60Hz, steps=2)"),
            &bench_flat(count, 1_400, 2),
        );
        report(
            &format!("ring {label_n} still (60Hz, steps=2)"),
            &bench_ring(count, 0, 2),
        );
        report(
            &format!("ring {label_n} stroll (60Hz, steps=2)"),
            &bench_ring(count, 1_400, 2),
        );
    }
}
