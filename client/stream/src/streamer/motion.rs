//! 快速移动时保护脚下，并沿玩家将经过的路线补齐区块。
//!
//! 只改先后，不改范围：要加载和保留的区块仍以玩家所在区块为中心。

use super::ChunkStreamer;
use mw_world::{ChunkPos, CHUNK_SIZE};
use std::time::Instant;

/// 低于这个速度（方块每秒）照旧从脚下向外加载。
const MIN_SPEED: f32 = 30.0;
/// 往前看多少秒。
const LOOK_AHEAD: f32 = 0.75;
/// 一帧内任一轴挪动超过这么多区块时，丢弃原来的速度前瞻。
const JUMP: u64 = 4;
/// 传送后把加载优先点往视线方向挪几个区块，看得见的那一侧先出来。
const GAZE: f32 = 2.0;
/// 脚下和周围一圈。中心区块的网格需要这圈作为邻域。
const NEAR_SQ: u64 = 3;
/// 把一个生成名额留给持续被转向重排的候选，每八次有名额的派工最多用一次。
const SWEEP_EVERY: u8 = 8;
/// 补缺轮每次向外最多检查的偏移数量。
pub(super) const SWEEP_SCAN: usize = 128;

impl ChunkStreamer {
    /// 玩家当前速度，方块每秒。每帧在 [`Self::update`] 前设。
    pub fn set_motion(&mut self, velocity: [f32; 3]) {
        let limit = [self.cfg.radius_h / 2, self.cfg.radius_v / 2];
        self.lead = lead_chunks(velocity, limit[0], limit[1]);
        if self.lead == [0; 3] && self.depth.rushing() {
            self.lead = self.gaze_lead();
        }
    }

    /// 玩家一下子到了远处（传送、复活、回城）：主线程进入赶工；该载的都交出去了就收工。
    pub(super) fn pace_jump(&mut self, from: ChunkPos, now: Instant) {
        self.settle_rush();
        let jumped = from.x.abs_diff(self.center.x) > JUMP
            || from.y.abs_diff(self.center.y) > JUMP
            || from.z.abs_diff(self.center.z) > JUMP;
        if jumped {
            self.offset_cache.reset_sweep();
            if self.world.loaded().next().is_some() {
                self.depth.rush(now);
            }
            self.lead = self.gaze_lead();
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

    fn gaze_lead(&self) -> [i32; 3] {
        let [x, z] = self.facing.map(|v| (v * GAZE).round() as i32);
        [x, 0, z]
    }

    pub(super) fn view_priority(&self) -> ViewPriority {
        ViewPriority::new(self.center, self.lead)
    }
}

/// 速度换成优先点偏移（区块），水平与竖直分别不超过给定值。
fn lead_chunks(v: [f32; 3], max_h: i32, max_v: i32) -> [i32; 3] {
    let speed = v.iter().map(|c| c * c).sum::<f32>().sqrt();
    if !speed.is_finite() || speed < MIN_SPEED {
        return [0; 3];
    }
    let to =
        |c: f32, max: i32| ((c * LOOK_AHEAD / CHUNK_SIZE as f32).round() as i32).clamp(-max, max);
    [to(v[0], max_h), to(v[1], max_v), to(v[2], max_h)]
}

#[derive(Clone, Copy, PartialEq)]
struct FlightPath {
    lead: [f64; 3],
    inverse_len_sq: f64,
}

impl FlightPath {
    fn new(lead: [i32; 3]) -> Self {
        let lead = lead.map(f64::from);
        let len_sq = squared(lead);
        Self {
            lead,
            inverse_len_sq: if len_sq > 0.0 { len_sq.recip() } else { 0.0 },
        }
    }

    fn distance(self, offset: [f64; 3]) -> u64 {
        let center_sq = squared(offset);
        if center_sq <= NEAR_SQ as f64 || self.inverse_len_sq == 0.0 {
            return center_sq as u64;
        }

        // 离预计飞过的线段越远，代价越高。连成一线的缺块从脚下向前补，
        // 避免优先生成终点却在即将穿越的位置留洞。
        let dot = offset[0] * self.lead[0] + offset[1] * self.lead[1] + offset[2] * self.lead[2];
        let t = (dot * self.inverse_len_sq).clamp(0.0, 1.0);
        let lateral_sq = squared(std::array::from_fn(|i| offset[i] - t * self.lead[i]));
        ((center_sq + 3.0 * lateral_sq).round() as u64).saturating_add(NEAR_SQ + 1)
    }
}

fn squared(v: [f64; 3]) -> f64 {
    v[0] * v[0] + v[1] * v[1] + v[2] * v[2]
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct ViewPriority {
    center: ChunkPos,
    path: FlightPath,
}

impl ViewPriority {
    pub(super) fn new(center: ChunkPos, lead: [i32; 3]) -> Self {
        Self {
            center,
            path: FlightPath::new(lead),
        }
    }

    pub(super) fn distance(self, pos: ChunkPos) -> u64 {
        if self.path.inverse_len_sq == 0.0 {
            return pos.dist_sq(self.center) as u64;
        }
        self.path.distance([
            pos.x.saturating_sub(self.center.x) as f64,
            pos.y.saturating_sub(self.center.y) as f64,
            pos.z.saturating_sub(self.center.z) as f64,
        ])
    }
}

/// 首次前瞻才保存中心顺序。同距时始终沿用中心距离、x、y、z 的顺序。
#[derive(Default)]
pub(super) struct OffsetCache {
    base: Vec<[i32; 3]>,
    starts: Vec<usize>,
    sweep_at: usize,
    until_sweep: u8,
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
            self.reset_sweep();
        }

        // 路线包含原点，因此到线段的距离平方不会超过到原点的距离平方。
        // 桶数超过偏移数就回退，避免在细长视距下用掉过多空间。
        let extent_sq = |radius: i32| u64::from(radius.unsigned_abs()).pow(2);
        let bins = (2 * extent_sq(h) + extent_sq(v))
            .saturating_mul(4)
            .saturating_add(NEAR_SQ + 2);
        let path = FlightPath::new(lead);
        let distance = |p: &[i32; 3]| path.distance(p.map(f64::from));
        if bins > out.len() as u64 {
            out.copy_from_slice(&self.base);
            out.sort_by_cached_key(distance);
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

    pub(super) fn protected_prefix(&self) -> usize {
        self.base
            .partition_point(|&p| squared(p.map(f64::from)) <= NEAR_SQ as f64)
    }

    pub(super) fn sweep_due(&mut self) -> bool {
        if self.until_sweep == 0 {
            self.until_sweep = SWEEP_EVERY - 1;
            true
        } else {
            self.until_sweep -= 1;
            false
        }
    }

    pub(super) fn next_sweep(&mut self) -> [i32; 3] {
        let offset = self.base[self.sweep_at];
        self.sweep_at = (self.sweep_at + 1) % self.base.len();
        offset
    }

    pub(super) fn reset_sweep(&mut self) {
        self.sweep_at = 0;
        self.until_sweep = SWEEP_EVERY - 1;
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
        let mut offsets = vec![[-2, 0, 0], [0, 0, 0], [3, 0, 0]];
        OffsetCache::default().order(&mut offsets, (4, 0), [5, 0, 0]);
        assert_eq!(offsets, vec![[0, 0, 0], [3, 0, 0], [-2, 0, 0]]);
    }
}
