//! 在当前已加载集合里核对距离有序的生成候选，跳过已齐全的近处区块。

use super::ChunkStreamer;
use mw_coord::gap_sq;

#[cfg(test)]
mod tests;

impl ChunkStreamer {
    /// 只在本次派发前使用。世界坐标各不相同，落在目标区域内的数量等于该区
    /// 偏移数，就能证明没有缺块。视距外保留的区块、空回复和在途请求都不计入。
    pub(super) fn covered_prefix(&self) -> usize {
        let (rh, rv) = self.offsets_radii;
        if rh < 8 || rv < 0 || self.offsets_lead != [0; 3] {
            return 0;
        }

        // 水平走过一个区块时，半径减一的球仍在旧视野内。偏移表按三维距离
        // 排过序，球与竖直范围的交集正好是一个前缀。初次加载通常还远未凑齐。
        let near = i64::from(rh - 1).pow(2);
        let prefix = self.load_offsets.partition_point(|&[x, y, z]| {
            i64::from(x).pow(2) + i64::from(y).pow(2) + i64::from(z).pow(2) <= near
        });
        if self.world.loaded_count() < prefix {
            return 0;
        }

        let outer = i64::from(rh).pow(2);
        let c = self.center;
        let mut inside = 0;
        let mut close = 0;
        for p in self.world.loaded() {
            let dy = p.y.abs_diff(c.y);
            if dy > rv as u64 {
                continue;
            }
            let flat = gap_sq(p.x, c.x) + gap_sq(p.z, c.z);
            inside += usize::from(flat <= outer);
            close += usize::from(flat + (dy * dy) as i64 <= near);
        }
        if inside == self.load_offsets.len() {
            inside
        } else if close == prefix {
            prefix
        } else {
            0
        }
    }
}
