//! 大陆骨架。沿褶皱走向施加不对称隆起，叠加支脉和易蚀带。

use super::{Recipe, Shape, CELLS, SIDE};
use crate::hash::hash2_versioned;
use mw_world::Coord;

pub(super) const UNIT: i64 = 1024;

pub(super) fn blend(a: i64, b: i64, w: i64) -> i64 {
    a + ((b - a) * w + UNIT / 2).div_euclid(UNIT)
}

pub(super) fn ramp(v: i64, lo: i64, hi: i64) -> i64 {
    let t = ((v - lo) * UNIT / (hi - lo)).clamp(0, UNIT);
    t * t * (3 * UNIT - 2 * t) / (UNIT * UNIT)
}

/// 格点散列使用全位宽坐标。先求商再访问相邻格点，间距至少为 2。
pub(super) fn field(seed: i64, layer: u32, x: Coord, z: Coord, step: Coord) -> i64 {
    let value = |a, b| (hash2_versioned(3, seed, 0x1120 + layer, a, b) >> 53) as i64 - UNIT;
    let (a, b) = (x.div_euclid(step), z.div_euclid(step));
    let u = ramp(x.rem_euclid(step), 0, step);
    let v = ramp(z.rem_euclid(step), 0, step);
    blend(
        blend(value(a, b), value(a + 1, b), u),
        blend(value(a, b + 1), value(a + 1, b + 1), u),
        v,
    )
}

pub(super) fn ocean(seed: i64, x: Coord, z: Coord) -> Coord {
    -98 + field(seed, 0, x, z, 787) / 22
        + field(seed, 1, x, z, 127) / 64
        + field(seed, 2, x, z, 29) / 256
}

fn fold(t: i64, spacing: i64) -> i64 {
    let d = (t + spacing / 2).rem_euclid(spacing) - spacing / 2;
    (UNIT - d.abs() * 2 * UNIT / spacing).max(0)
}

fn mountain(seed: i64, r: Recipe, x: Coord, z: Coord) -> i64 {
    let spacing = r.spacing;
    // 转动地层，主脊受大尺度应力弯曲，斜向次脊控制鞍部高低。
    let (a, b) = [(3, 4), (4, 3), (5, 12), (12, 5)][seed as usize & 3];
    let length = if a + b == 7 { 5 } else { 13 };
    let b = if seed & 4 == 0 { b } else { -b };
    let u = (x * a + z * b) / length;
    let v = (z * a - x * b) / length;
    let buckle = field(seed, 4, u, v, spacing * 2 / 3);
    let phase = u + buckle * spacing / 2500 + field(seed, 5, x, z, spacing / 3) * spacing / 9200;
    let cross = v + u / 2 + field(seed, 6, x, z, spacing / 2) * spacing / 2900;
    let ridge = fold(phase, spacing);
    let spur = fold(cross, spacing * 2 / 3);
    let lift = field(seed, 7, x, z, spacing * 2);
    let fracture = field(seed, 8, x, z, spacing / 4).abs();
    let core = match r.shape {
        Shape::Alpine => 216 + ridge * 5 / 9 + spur * (ridge + UNIT) / 6100 + lift / 6,
        Shape::Fjord => 405 + ridge * 2 / 5 + spur / 5 + lift / 6,
        Shape::Karst => {
            // 裂隙中的溶蚀切穿软岩，坚硬的岩芯留下窄顶。
            let intact = ridge.min(spur) + lift / 6 - fracture * i64::from(r.erosion) / 600;
            95 + ramp(intact, 95, 660) * 4 / 5 + ridge / 9
        }
    };
    (core - fracture * i64::from(r.erosion) / 650).clamp(12, 1240)
}

// 正海面世界为基岩保留第零层，按可用深度等比例压缩水下地貌。
pub(super) fn absolute(sea: Coord, y: Coord) -> Coord {
    if (2..=168).contains(&sea) && y < 0 {
        sea - ((-y * (sea - 1) + 84) / 168).max(1)
    } else {
        sea + y
    }
}

pub(super) fn bed(seed: i64, r: Recipe, x: Coord, z: Coord) -> Coord {
    let radius = (x * x + z * z).isqrt() * 2048 / r.size;
    let coast = field(seed, 9, x, z, r.size / 4) / 7 + field(seed, 10, x, z, r.size / 11) / 16;
    let distance = radius + coast * ramp(radius, 280, 800) / UNIT;
    // 保留平缓的冲积平原。陆架边界一定比海床低，海床按全局坐标取样。
    let plain = 17 + field(seed, 11, x, z, r.size / 9) / 91;
    let base = blend(plain, -60, ramp(distance, 715, 916));
    let shelf = blend(base, -180, ramp(radius, 844, 960));
    let massif = ramp(distance, 673, 302);
    if massif == 0 {
        return shelf;
    }
    let uplift = mountain(seed, r, x, z);
    shelf + uplift * massif * r.relief / (UNIT * UNIT)
}

pub(super) fn uplift(seed: i64, r: Recipe) -> Vec<Coord> {
    let position = |i: usize| (i as Coord - CELLS as Coord / 2) * r.size / CELLS as Coord;
    (0..SIDE * SIDE)
        .map(|i| bed(seed, r, position(i % SIDE), position(i / SIDE)))
        .collect()
}
