//! 以相机附近的区块划分受光区域。每个区域保留八个一字节灯号，零表示结束。
//! 主画面和倒影用同一份世界分区。相机移动时边界仍对齐区块，避免灯光随镜头晃动。

use super::{Entry, Table, LIMIT};
use bytemuck::Zeroable;
use glam::Vec3;

#[cfg(test)]
mod tests;

const EDGE: f32 = 16.;
const SIDE: usize = 8;
const PER_CELL: usize = 8;

struct Candidate {
    score: f32,
    id: u64,
    lamp: Entry,
}

pub(super) struct Builder {
    eye: Vec3,
    selected: Vec<Candidate>,
}

impl Builder {
    pub fn new(eye: Vec3) -> Self {
        Self {
            eye,
            selected: Vec::new(),
        }
    }

    // 优先留住贴近玩家、亮且范围大的灯。平分时按来源编号和位置排，摆放顺序不影响结果。
    pub fn offer(&mut self, lamp: Entry, id: u64) {
        let at = Vec3::from_slice(&lamp.at);
        let distance = at.distance(self.eye);
        if distance >= 56. + lamp.at[3] {
            return;
        }
        let power = Vec3::from_slice(&lamp.power).max_element();
        let score = power / (1. + distance * distance / lamp.at[3]);
        let i = self.selected.partition_point(|other| {
            other.score > score
                || (other.score == score && (other.id, other.lamp.at) < (id, lamp.at))
        });
        if i < LIMIT {
            if self.selected.len() == LIMIT {
                self.selected.pop();
            }
            self.selected.insert(i, Candidate { score, id, lamp });
        }
    }

    pub fn finish(self) -> Option<([f32; 4], Table)> {
        if self.selected.is_empty() {
            return None;
        }
        let start = ((self.eye / EDGE).round() - Vec3::splat(4.)) * EDGE;
        let mut table = Table::zeroed();
        let count = self.selected.len();
        let mut masks = [0_u128; SIDE * SIDE * SIDE];
        for (i, candidate) in self.selected.into_iter().enumerate() {
            let lamp = candidate.lamp;
            table.sources[i] = lamp;
            let pos = (Vec3::from_slice(&lamp.at) - start) / EDGE;
            let radius = lamp.at[3] / EDGE;
            let low = (pos - Vec3::splat(radius))
                .max(Vec3::ZERO)
                .floor()
                .as_uvec3();
            let high = (pos + Vec3::splat(radius)).floor().as_uvec3();
            let span = |axis: usize| low[axis] as usize..=(high[axis] as usize).min(SIDE - 1);
            for z in span(2) {
                for y in span(1) {
                    for x in span(0) {
                        masks[x + SIDE * (y + SIDE * z)] |= 1_u128 << i;
                    }
                }
            }
        }
        table.divide(start, &masks);
        Some((start.extend(count as f32).into(), table))
    }
}

fn coords(i: usize, side: usize) -> Vec3 {
    Vec3::new(
        (i % side) as f32,
        (i / side % side) as f32,
        (i / (side * side)) as f32,
    )
}

impl Table {
    // 为超过八盏灯的区块预留 256 个子区。灯最密的区域优先细分，
    // 名额用完仍能靠区块自己的列表照明。灯号不超过 128，故 255 可用来标记索引。
    fn divide(&mut self, start: Vec3, masks: &[u128]) {
        // 稀疏格直接写入。密格等名额确定后只写子表入口或粗格灯号。
        let mut dense = Vec::new();
        for (i, &mask) in masks.iter().enumerate().filter(|(_, m)| **m != 0) {
            if mask.count_ones() > PER_CELL as u32 {
                dense.push(i);
                continue;
            }
            self.coarse(start, i, mask);
        }
        dense.sort_unstable_by_key(|&i| (std::cmp::Reverse(masks[i].count_ones()), i));
        let mut next = 0;
        for (rank, &i) in dense.iter().enumerate() {
            let left = 2 * self.fine.len() - next;
            if left < 8 {
                self.coarse(start, i, masks[i]);
                continue;
            }
            let side = if left >= 64 + 8 * (dense.len() - rank - 1) {
                4
            } else {
                2
            };
            let j = 2 * (i % 2);
            self.cells[i / 2][j] = 255 | ((side as u32) << 8);
            self.cells[i / 2][j + 1] = (next + masks.len()) as u32;
            let corner = start + coords(i, SIDE) * EDGE;
            let width = EDGE / side as f32;
            for sub in 0..side * side * side {
                let centre = corner + (coords(sub, side) + Vec3::splat(0.5)) * width;
                let ids = self.nearest(centre, width * 0.5, masks[i]);
                let k = 2 * (next % 2);
                self.fine[next / 2][k..k + 2].copy_from_slice(&ids);
                next += 1;
            }
        }
    }

    fn coarse(&mut self, start: Vec3, i: usize, mask: u128) {
        let centre = start + (coords(i, SIDE) + Vec3::splat(0.5)) * EDGE;
        let ids = self.nearest(centre, EDGE * 0.5, mask);
        let j = 2 * (i % 2);
        self.cells[i / 2][j..j + 2].copy_from_slice(&ids);
    }

    fn nearest(&self, centre: Vec3, half: f32, mut mask: u128) -> [u32; 2] {
        #[cfg(test)]
        tests::record(mask);
        let mut best = Cell::default();
        while mask != 0 {
            let i = mask.trailing_zeros() as usize;
            mask &= mask - 1;
            let lamp = self.sources[i];
            let delta = centre - Vec3::from_slice(&lamp.at);
            let gap = (delta.abs() - Vec3::splat(half)).max(Vec3::ZERO);
            if gap.length_squared() >= lamp.at[3] * lamp.at[3] {
                continue;
            }
            // 与立方体外接球也不相交的光锥不占名额。
            if lamp.axis[3] >= 0. {
                let along = delta.dot(Vec3::from_slice(&lamp.axis));
                let lateral = (delta.length_squared() - along * along).max(0.).sqrt();
                let sin = (1. - lamp.axis[3].powi(2)).sqrt();
                let radius = half * 3_f32.sqrt();
                if along < -radius || lateral * lamp.axis[3] - along * sin > radius {
                    continue;
                }
            }
            let power = Vec3::from_slice(&lamp.power).max_element();
            let score =
                power / (1. + (gap.length_squared() + delta.length_squared() / 16.) / lamp.at[3]);
            best.offer(score, (i + 1) as u8);
        }
        best.packed()
    }
}

#[derive(Clone, Copy, Default)]
struct Cell {
    weights: [f32; PER_CELL],
    indices: [u8; PER_CELL],
}

impl Cell {
    fn offer(&mut self, score: f32, index: u8) {
        let i = self.weights.partition_point(|&s| s >= score);
        if i < PER_CELL {
            self.weights[i..].rotate_right(1);
            self.indices[i..].rotate_right(1);
            self.weights[i] = score;
            self.indices[i] = index;
        }
    }

    fn packed(&self) -> [u32; 2] {
        let [a, b, c, d, e, f, g, h] = self.indices;
        [
            u32::from_le_bytes([a, b, c, d]),
            u32::from_le_bytes([e, f, g, h]),
        ]
    }
}
