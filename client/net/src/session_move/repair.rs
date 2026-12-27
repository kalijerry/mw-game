//! 只在碰撞回退时补齐脚下和身边的权威地形。

use mw_world::{BlockPos, ChunkPos, Coord};
use std::collections::{btree_map::Entry, BTreeMap};
use std::time::{Duration, Instant};

// 起点和被拒的第一步各有 8 个角。按真实时间限制下载，虚拟时钟快进也不会放大流量。
const LIMIT: usize = 2 * 8;
const WINDOW: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(super) struct Budget {
    issued: BTreeMap<ChunkPos, Instant>,
}

impl Budget {
    pub(super) fn take(
        &mut self,
        now: Instant,
        feet: [f64; 3],
        target: Option<[f64; 3]>,
    ) -> Vec<ChunkPos> {
        self.issued.retain(|_, at| now.duration_since(*at) < WINDOW);
        let mut chunks = Vec::new();
        for [x, y, z] in std::iter::once(feet).chain(target) {
            // 范围覆盖脚下支撑格和站立体积，跨水平角点、上下层边界时取笛卡尔积。
            for dx in [-0.3, 0.3] {
                for dz in [-0.3, 0.3] {
                    for dy in [-1.0, 1.8] {
                        let [i, j, k] = [x + dx, y + dy, z + dz].map(|v| v.floor() as Coord);
                        let pos = BlockPos::new(i, j, k).chunk();
                        if self.issued.len() == LIMIT {
                            return chunks;
                        }
                        if let Entry::Vacant(slot) = self.issued.entry(pos) {
                            slot.insert(now);
                            chunks.push(pos);
                        }
                    }
                }
            }
        }
        chunks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repair_covers_both_endpoints_and_never_scans_the_gap() {
        let mut budget = Budget::default();
        let now = Instant::now();
        let from = [0.0, 16.05, 0.0];
        let to = Some([-64.0, -32.0, -64.0]);
        let chunks = budget.take(now, from, to);
        assert_eq!(chunks.len(), 16);
        assert!(chunks.contains(&ChunkPos::new(-1, 0, -1)));
        assert!(chunks.contains(&ChunkPos::new(-5, -3, -5)));
        assert!(budget.take(now, [48.0; 3], None).is_empty());
        assert!(budget.take(now, from, to).is_empty());
        assert_eq!(budget.take(now + WINDOW, from, to), chunks);
    }
}
