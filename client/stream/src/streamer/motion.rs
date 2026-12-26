//! 快速移动时的加载优先级：生成和网格从玩家即将到达的地方排起。
//!
//! 只改先后，不改范围：要加载和保留的区块仍以玩家所在区块为中心。

use super::ChunkStreamer;
use mw_world::{ChunkPos, CHUNK_SIZE};
use std::time::Instant;

/// 低于这个速度（方块每秒）照旧从脚下向外加载。
const MIN_SPEED: f32 = 30.0;
/// 往前看多少秒。
const LOOK_AHEAD: f32 = 0.75;
/// 一帧里水平挪动超过这么多区块算传送：走路和飞行远到不了。
const JUMP: i32 = 4;
/// 传送后把加载优先点往视线方向挪几个区块，看得见的那一侧先出来。
const GAZE: f32 = 2.0;

impl ChunkStreamer {
    /// 玩家当前速度，方块每秒。每帧在 [`Self::update`] 前设。
    pub fn set_motion(&mut self, velocity: [f32; 3]) {
        let limit = [self.cfg.radius_h / 2, self.cfg.radius_v / 2];
        self.lead = lead_chunks(velocity, limit[0], limit[1]);
        if self.lead == [0; 3] && self.depth.rushing() {
            let [x, z] = self.facing.map(|v| (v * GAZE).round() as i32);
            self.lead = [x, 0, z];
        }
    }

    /// 玩家一下子到了远处（传送、复活、回城）：主线程进入赶工；该载的都交出去了就收工。
    pub(super) fn pace_jump(&mut self, from: ChunkPos, now: Instant) {
        self.settle_rush();
        let moved = |a: mw_coord::Coord, b: mw_coord::Coord| (a - b).abs() > mw_coord::coord(JUMP);
        let jumped = moved(from.x, self.center.x) || moved(from.z, self.center.z);
        if jumped && self.world.loaded().next().is_some() {
            self.depth.rush(now);
        }
    }

    fn settle_rush(&mut self) {
        if self.depth.rushing()
            && self.load_cursor >= self.load_offsets.len()
            && self.generating.is_empty()
            && self.arrived.is_empty()
            && self.wanting_mesh.is_empty()
        {
            self.depth.calm();
        }
    }

    /// 排队时当作中心的区块。
    pub(super) fn focus(&self) -> ChunkPos {
        self.center.offset(self.lead)
    }
}

/// 速度换成优先点偏移（区块），水平与竖直分别不超过给定值。
fn lead_chunks(v: [f32; 3], max_h: i32, max_v: i32) -> [i32; 3] {
    let speed = v.iter().map(|c| c * c).sum::<f32>().sqrt();
    if speed < MIN_SPEED {
        return [0; 3];
    }
    let to =
        |c: f32, max: i32| ((c * LOOK_AHEAD / CHUNK_SIZE as f32).round() as i32).clamp(-max, max);
    [to(v[0], max_h), to(v[1], max_v), to(v[2], max_h)]
}

/// 首次前瞻才保存中心顺序。同距时始终沿用中心距离、x、y、z 的顺序。
#[derive(Default)]
pub(super) struct OffsetCache {
    base: Vec<[i32; 3]>,
    starts: Vec<usize>,
    #[cfg(test)]
    pub(super) bucket_passes: usize,
}

impl OffsetCache {
    pub(super) fn order(&mut self, out: &mut [[i32; 3]], (h, v): (i32, i32), lead: [i32; 3]) {
        if lead == [0; 3] {
            if !self.base.is_empty() {
                out.copy_from_slice(&self.base);
            }
            return;
        }
        if self.base.is_empty() {
            self.base.extend_from_slice(out);
        }

        // 用包围盒最远角给距离平方定上界。缩小视距后仍可能带着旧前瞻点，
        // 细长范围也可能很稀疏。桶数超过偏移数时回退，避免超线性空间。
        let mut bins = 1_u64;
        for (radius, shift) in [h, v, h].into_iter().zip(lead) {
            let extent = radius.max(0) as u64 + u64::from(shift.unsigned_abs());
            bins = bins.saturating_add(extent * extent);
        }
        let distance = |p: &[i32; 3]| {
            (0..3)
                .map(|i| (i64::from(p[i]) - i64::from(lead[i])).unsigned_abs().pow(2))
                .sum::<u64>()
        };
        if bins > out.len() as u64 {
            out.copy_from_slice(&self.base);
            out.sort_by_key(distance);
            return;
        }

        #[cfg(test)]
        {
            self.bucket_passes += 1;
        }
        let starts = &mut self.starts;
        starts.clear();
        starts.resize(bins as usize, 0);
        for p in &self.base {
            starts[distance(p) as usize] += 1;
        }
        let mut next = 0;
        for count in &mut *starts {
            let size = *count;
            *count = next;
            next += size;
        }
        for p in &self.base {
            let slot = &mut starts[distance(p) as usize];
            out[*slot] = *p;
            *slot += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walking_keeps_the_player_first_and_flying_looks_ahead() {
        assert_eq!(lead_chunks([5.6, 0.0, 0.0], 6, 3), [0; 3]);
        assert_eq!(lead_chunks([100.0, 0.0, 0.0], 6, 3), [5, 0, 0]);
        assert_eq!(lead_chunks([0.0, -200.0, 0.0], 6, 3), [0, -3, 0]);
        let mut offsets = vec![[-2, 0, 0], [0, 0, 0], [4, 0, 0]];
        OffsetCache::default().order(&mut offsets, (4, 0), [5, 0, 0]);
        assert_eq!(offsets, vec![[4, 0, 0], [0, 0, 0], [-2, 0, 0]]);
    }
}
