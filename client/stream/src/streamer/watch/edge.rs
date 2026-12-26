//! 水平平移一列时，原保留圆柱的每一横排只有最后一列会移出。

use super::{ChunkPos, ChunkStreamer};
use mw_coord::coord;
use std::cmp::Reverse;

#[cfg(test)]
mod tests;

impl ChunkStreamer {
    /// 必须在本次规划开始前验证上次完整规划的标记。step 保证只水平走了一格，
    /// 视距、观察点、保留集合和票据都没变，原圆柱以外的额外保留项仍然有效。
    pub(in crate::streamer) fn unload_edge(&self, step: bool, from: ChunkPos) -> Option<ChunkPos> {
        if !step || self.has_watch() || !self.plan_gate.complete.as_ref()?.matches(&self.world) {
            return None;
        }
        let (rh, rv) = (self.loader.radius_h, self.loader.radius_v);
        // 小范围直接顺序扫描，避免分散查表反而更慢。
        if rh < 8 || rv < 0 {
            return None;
        }
        Some(from)
    }

    pub(super) fn departing_chunks(&self, from: ChunkPos) -> Vec<ChunkPos> {
        let slack = self.loader.hysteresis;
        let r = coord(self.loader.radius_h + slack);
        let height = coord(self.loader.radius_v + slack);
        let dx = from.x - self.center.x;
        let dz = from.z - self.center.z;
        let mut list = Vec::new();
        for side in -r..=r {
            // 固定垂直于移动方向的偏移，旧圆盘的这一排是 [-end, end]。
            // 向前平移一格后，只有后端点不再落在新圆盘里。
            let end = (r * r - side * side).isqrt();
            let x = from.x + dx * end + dz * side;
            let z = from.z + dz * end + dx * side;
            for y in from.y - height..=from.y + height {
                let pos = ChunkPos::new(x, y, z);
                if self.world.is_loaded(pos) {
                    list.push(pos);
                }
            }
        }
        // 与完整规划同序，坐标唯一，等距也没有平局。
        list.sort_unstable_by_key(|&p| (Reverse(p.dist_sq(self.center)), p));
        list
    }
}
