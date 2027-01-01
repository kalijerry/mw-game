//! 沿灯的方向寻找足够宽的轴对齐实心屏障，控制方向缓存的启用成本。

#[derive(PartialEq, Eq)]
pub(super) struct Key {
    pub(super) eye: [i32; 3],
    lights: [[i32; 4]; 4],
}

impl Key {
    pub(super) fn new(eye: [f32; 3], lights: impl Iterator<Item = [f32; 4]>) -> Self {
        let quantize = |v: f32| (v * 2.).floor() as i32;
        let mut positions = [[0; 4]; 4];
        for (to, lamp) in positions.iter_mut().zip(lights) {
            *to = lamp.map(quantize);
        }
        positions.sort_unstable();
        Self {
            eye: eye.map(quantize),
            lights: positions,
        }
    }
}

pub(super) fn enough_walls(
    eye: [f32; 3],
    lights: impl Iterator<Item = [f32; 4]>,
    mut solid: impl FnMut([i32; 3]) -> bool,
) -> bool {
    lights
        .filter(|&lamp| wall_between(eye, lamp, &mut solid))
        .take(2)
        .count()
        == 2
}

fn wall_between(eye: [f32; 3], lamp: [f32; 4], solid: &mut impl FnMut([i32; 3]) -> bool) -> bool {
    let d: [f32; 3] = std::array::from_fn(|axis| lamp[axis] - eye[axis]);
    let reach = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    let range = lamp[3].min(40.);
    if !(144. ..=range * range).contains(&reach) || d[1] * d[1] > 0.09 * reach {
        return false;
    }
    let (forward, across) = if d[0].abs() >= d[2].abs() {
        (0, 2)
    } else {
        (2, 0)
    };
    let start = eye[forward].floor() as i32;
    let sign = if d[forward] > 0. { 1 } else { -1 };
    let inv = 1. / d[forward];
    for off in 2..(d[forward].abs() as i32 - 1) {
        let plane = start + off * sign;
        let t = (plane as f32 + 0.5 - eye[forward]) * inv;
        let mut at = [
            (eye[0] + d[0] * t).floor() as i32,
            (eye[1] + d[1] * t).floor() as i32,
            (eye[2] + d[2] * t).floor() as i32,
        ];
        at[forward] = plane;
        // 光线擦过墙缘时，连续墙身可以全在这一侧。
        if [0, -1, 1].into_iter().any(|offset| {
            let mut column = at;
            column[across] += offset;
            solid(column)
                && [-1, 1]
                    .into_iter()
                    .any(|dy| strip(column, across, dy, solid))
        }) {
            return true;
        }
    }
    false
}

fn strip(at: [i32; 3], across: usize, dy: i32, solid: &mut impl FnMut([i32; 3]) -> bool) -> bool {
    let mut full = |offset| {
        let mut low = at;
        low[across] += offset;
        let mut high = low;
        high[1] += dy;
        solid(high) && (offset == 0 || solid(low))
    };
    if !full(0) {
        return false;
    }
    let left = (1..=4).take_while(|&i| full(-i)).count();
    left == 4 || (1..=4 - left).all(|i| full(i as i32))
}

use super::{EDGE, GridKey, Scene};
use crate::ray_lamps::cube_cache::Lights;
use glam::Vec3;

impl Scene {
    /// 仅在局部至少两盏中程灯隔着连续实心屏障时准备方向缓存。
    pub(crate) fn worth_caching(&mut self, eye: Vec3, lights: Lights) -> bool {
        if self.failed || lights.count() < 2 || !eye.is_finite() || eye.abs().max_element() > 32768.
        {
            return false;
        }
        let key = Key::new(eye.to_array(), lights.positions());
        if let Some((_, worth)) = self
            .cache_gate
            .as_ref()
            .filter(|(previous, _)| *previous == key)
        {
            return *worth;
        }
        // 连续的探测通常还在同一区块，逐格检查时复用查找结果。
        let mut previous = None;
        let mut chunk = None;
        let worth = enough_walls(eye.to_array(), lights.positions(), |voxel| {
            let key = voxel.map(|v| v.div_euclid(EDGE));
            if previous != Some(key) {
                previous = Some(key);
                chunk = self.chunks.get(&key);
            }
            chunk.is_some_and(|chunk| {
                chunk
                    .cover
                    .solid(voxel.map(|v| v.rem_euclid(EDGE) as usize))
            })
        });
        self.cache_gate = Some((key, worth));
        worth
    }

    pub(super) fn invalidate_gate(&mut self, chunk: GridKey) {
        if self.cache_gate.as_ref().is_some_and(|(key, _)| {
            key.eye
                .into_iter()
                .zip(chunk)
                .all(|(eye, c)| eye.div_euclid(2 * EDGE).abs_diff(c) <= 3)
        }) {
            self.cache_gate = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wall_gate_requires_two_lights_and_contiguous_solid_rows() {
        let eye = [0.25, 1.6, 0.25];
        let lamps = [
            [14.75, 1.85, -3.95, 32.],
            [15.05, 2.10, -6.65, 32.],
            [15.35, 2.35, -9.35, 32.],
        ];
        let wall = |[x, y, z]: [i32; 3]| x == 6 && (0..=3).contains(&y) && (-14..=0).contains(&z);
        assert!(enough_walls(eye, lamps.into_iter(), wall));
        assert!(!enough_walls(eye, lamps.into_iter().take(1), wall));
        assert!(!enough_walls(eye, lamps.into_iter(), |[_, y, _]| y == 0));
        assert!(!enough_walls(eye, lamps.into_iter(), |p| {
            wall(p) && p[2] % 3 == 0
        }));
        assert!(enough_walls(eye, lamps.into_iter(), |[x, y, z]| {
            x == 6 && (0..=3).contains(&y) && (-2..=4).contains(&z)
        }));
        assert!(enough_walls(
            [eye[2], eye[1], -eye[0]],
            lamps.map(|[x, y, z, r]| [z, y, -x, r]).into_iter(),
            |[x, y, z]| wall([-z, y, x]),
        ));
    }
}
