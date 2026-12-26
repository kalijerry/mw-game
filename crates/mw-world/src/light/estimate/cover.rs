//! 网格快照上方能影响直射天光的区块。只取方块，不带光照和连接断面。

use super::{estimate, BlockRegistry, Chunk, ChunkPos, Coord, SharedChunk, World};
use mw_coord::coord;
use std::sync::Arc;

/// 网格邻域上方的遮挡快照，由 [`World::sky_cover`] 取得。
#[derive(Default)]
pub struct SkyCover {
    chunks: Vec<(ChunkPos, Arc<Chunk>)>,
}

impl SkyCover {
    /// 实际取到的上方区块数。
    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    /// 用收集遮挡时的同一份邻域快照估算天光，保留其中更亮的旧光照。
    pub fn estimate(self, parts: &mut [SharedChunk], registry: &dyn BlockRegistry) {
        estimate(parts, self.chunks, registry);
    }
}

/// 每层九列各占一位。从下向上，待估的列只有穿过连续加载的区块才能到达顶层。
fn columns(center: ChunkPos, parts: &[SharedChunk]) -> u16 {
    let mut loaded = [0u16; 3];
    let mut pending = [0u16; 3];
    for p in parts {
        let dx = p.pos.x.saturating_sub(center.x);
        let dy = p.pos.y.saturating_sub(center.y);
        let dz = p.pos.z.saturating_sub(center.z);
        if ![dx, dy, dz].iter().all(|d| (-1..=1).contains(d)) {
            continue;
        }
        let layer = (dy + 1) as usize;
        let bit = 1u16 << ((dz + 1) * 3 + dx + 1);
        loaded[layer] |= bit;
        if p.lit.is_none() {
            pending[layer] |= bit;
        }
    }
    (0..3).fold(0, |below, y| (below & loaded[y]) | pending[y])
}

impl World {
    /// 收集网格邻域上方的遮挡。`parts` 是 [`World::share_around`] 以 `center` 为中心、
    /// 半径为一取得的快照，需要重新估光的区块应先将 `lit` 置空。
    ///
    /// `top` 是加载顶端的区块高度，包含卸载滞后。保持原来每次取三层的最高边界，
    /// 这样顶端附近额外加载的区块对天光的影响不变。
    pub fn sky_cover(&self, center: ChunkPos, parts: &[SharedChunk], top: Coord) -> SkyCover {
        let mut cover = SkyCover::default();
        if parts.iter().all(|p| p.lit.is_some()) || top < center.y + 2 {
            return cover;
        }
        let needed = columns(center, parts);
        let heights = (center.y + 3..=top + 1)
            .step_by(3)
            .flat_map(|y| y - 1..=y + 1);
        for i in 0..9 {
            if needed & (1 << i) == 0 {
                continue;
            }
            let x = center.x + coord(i % 3 - 1);
            let z = center.z + coord(i / 3 - 1);
            for y in heights.clone() {
                let pos = ChunkPos::new(x, y, z);
                // 缺块处重新从开阔天空开始估算，再往上的遮挡不影响此列。
                let Some(chunk) = self.chunk_arc(pos) else {
                    break;
                };
                cover.chunks.push((pos, Arc::clone(chunk)));
            }
        }
        cover
    }
}
