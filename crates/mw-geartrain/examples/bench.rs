//! 量一千个齿轮连成一串时解一次要多久。
use mw_geartrain::{solve, Axis, Part};
use std::collections::BTreeMap;
use std::time::Instant;

fn main() {
    let mut parts = BTreeMap::new();
    let c = |x: i64, y: i64, z: i64| [x.into(), y.into(), z.into()];
    parts.insert(
        c(0, 0, 1),
        Part::Source {
            rpm: 16.0,
            capacity: 512.0,
        },
    );
    // 蛇形排 1000 个小齿轮。
    for n in 0..1000i64 {
        let row = n / 40;
        let col = if row % 2 == 0 { n % 40 } else { 39 - n % 40 };
        let y = row * 2;
        parts.insert(c(col, y, 0), Part::Small(Axis::Z));
        if n % 40 == 39 {
            parts.insert(c(col, y + 1, 0), Part::Small(Axis::Z));
        }
    }
    let start = Instant::now();
    let mut turning = 0;
    for _ in 0..100 {
        turning = solve(&parts).cells.len();
    }
    println!(
        "{} parts, {turning} turning, {:.3} ms per solve",
        parts.len(),
        start.elapsed().as_secs_f64() * 10.0
    );
}
