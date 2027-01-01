//! 从吸引点生长阔叶枝条，从分层轮生枝条构造针叶冠。只在树的局部格坐标中运算。

use super::{MAX_HEIGHT, MAX_REACH};
use crate::hash::{below, hash2};
use mw_world::Coord;
use std::collections::BTreeSet;

type Point = [Coord; 3];

/// 树干正下方的土块为原点。木材和叶片的坐标互不重叠。
#[derive(Debug, PartialEq, Eq)]
pub struct Model {
    /// 主干高度，分枝可能比主干更高。
    pub trunk: Coord,
    /// 主干和枝条。
    pub wood: Vec<Point>,
    /// 叶片。
    pub leaves: Vec<Point>,
    pub(super) low: Coord,
    pub(super) high: Coord,
}

#[derive(Default)]
struct Growth {
    wood: BTreeSet<Point>,
    leaves: BTreeSet<Point>,
}

impl Growth {
    fn tuft(&mut self, [x, y, z]: Point, radius: Coord) {
        for dx in -radius..=radius {
            for dz in -radius..=radius {
                for dy in -1..=1 {
                    if dx * dx + dz * dz + dy * dy * radius <= radius * radius + 1 {
                        self.leaves.insert([x + dx, y + dy, z + dz]);
                    }
                }
            }
        }
    }

    // 吸引点只影响最近的一根枝条。每次向合力最大的轴延伸一格，避免斜枝悬空。
    fn broad(&mut self, seed: i64, trunk: Coord, dense: bool) {
        let width = if dense { 3 } else { 5 };
        let rise = if dense { 6 } else { 3 };
        let mut points = Vec::new();
        for i in 0..88 {
            let h = hash2(seed, 0x3501, i, trunk);
            let span = |v| below(v, (2 * width + 1) as u64) as Coord - width;
            let x = span(h);
            let z = span(h.rotate_left(32));
            let dy = below(h.rotate_left(16), (rise + 3) as u64) as Coord - 2;
            if x * x + z * z <= width * width && dy >= (x * x + z * z) / 7 - 2 {
                points.push([x, trunk + dy, z]);
            }
        }
        let mut nodes = vec![[0, trunk, 0], [0, trunk - 1, 0], [0, trunk - 2, 0]];
        let mut tips = vec![true; nodes.len()];
        for _ in 0..14 {
            let mut forces = vec![[0; 3]; nodes.len()];
            points.retain(|p| {
                let (index, dist) = nodes
                    .iter()
                    .enumerate()
                    .map(|(n, q)| {
                        let d = (0..3).map(|a| (p[a] - q[a]).pow(2)).sum::<Coord>();
                        (n, d)
                    })
                    .min_by_key(|&(_, d)| d)
                    .unwrap();
                if dist <= 2 {
                    return false;
                }
                let len = dist.isqrt().max(1);
                for a in 0..3 {
                    forces[index][a] += (p[a] - nodes[index][a]) * 32 / len;
                }
                true
            });
            let before = nodes.len();
            for (i, force) in forces.into_iter().enumerate() {
                let mut axes = [1, 0, 2];
                axes.sort_by_key(|&a| -force[a].abs());
                for axis in axes {
                    if force[axis] == 0 {
                        continue;
                    }
                    let mut next = nodes[i];
                    next[axis] += force[axis].signum();
                    if self.wood.insert(next) {
                        nodes.push(next);
                        tips[i] = false;
                        tips.push(true);
                        break;
                    }
                }
            }
            if nodes.len() == before {
                break;
            }
        }
        for (tip, leaf) in nodes.into_iter().zip(tips) {
            if leaf {
                self.tuft(tip, if dense { 1 } else { 2 });
            }
        }
        self.tuft([0, trunk + 1, 0], 2);
    }

    // 针叶树各轮交替偏转，每轮四至六枝，越靠近树梢越短。
    fn conifer(&mut self, seed: i64, trunk: Coord, dense: bool) {
        let dirs = [
            (1, 0),
            (1, 1),
            (0, 1),
            (-1, 1),
            (-1, 0),
            (-1, -1),
            (0, -1),
            (1, -1),
        ];
        let base = if dense { trunk / 2 } else { 3 };
        for y in (base..trunk).step_by(2) {
            let h = hash2(seed, 0x3502, y, trunk);
            let count = 4 + below(h, 3) as usize;
            let len = (1 + (trunk - y) / 3).min(if dense { 3 } else { 4 });
            for i in 0..count {
                let (dx, dz) = dirs[(i * 8 / count + (h as usize & 7)) % 8];
                let reach = (len - ((h >> (i + 6)) & 1) as Coord).max(1);
                for j in 1..=reach {
                    let point = [j * dx, y, j * dz];
                    if dx != 0 && dz != 0 {
                        self.wood.insert([j * dx, y, (j - 1) * dz]);
                    }
                    self.wood.insert(point);
                    self.tuft(point, 1);
                }
            }
        }
        self.tuft([0, trunk, 0], 1);
        self.leaves.insert([0, trunk + 2, 0]);
    }
}

pub(super) fn grow(seed: i64, pine: bool, dense: bool) -> Model {
    let trunk = match (pine, dense) {
        (true, true) => 17,
        (true, false) => 11,
        (false, true) => 11,
        (false, false) => 6,
    } + below(hash2(seed, 0x3503, 0, 0), 4) as Coord;
    let mut growth = Growth::default();
    growth.wood.extend((1..=trunk).map(|y| [0, y, 0]));
    if pine {
        growth.conifer(seed, trunk, dense);
    } else {
        growth.broad(seed, trunk, dense);
    }
    growth.leaves.retain(|p| !growth.wood.contains(p));
    let low = growth.leaves.iter().map(|p| p[1]).min().unwrap();
    let high = growth.leaves.iter().map(|p| p[1]).max().unwrap();
    debug_assert!(growth
        .wood
        .iter()
        .chain(&growth.leaves)
        .all(|&[x, y, z]| x.abs() <= MAX_REACH
            && z.abs() <= MAX_REACH
            && (1..=MAX_HEIGHT).contains(&y)));
    Model {
        trunk,
        wood: growth.wood.into_iter().collect(),
        leaves: growth.leaves.into_iter().collect(),
        low,
        high,
    }
}
