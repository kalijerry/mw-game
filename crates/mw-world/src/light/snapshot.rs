//! 后台光照的只读输入。整区泛洪和增量补光都只沿六个面从范围外取光。

use std::sync::Arc;

use super::{chunk_at, compute_region, RegionLight};
use crate::{BlockRegistry, Chunk, ChunkPos, LightRows, SharedChunk, World};

#[cfg(test)]
mod tests;

/// 一次光照计算的快照，只供 [`Self::compute`] 使用。
pub struct LightSnapshot {
    center: ChunkPos,
    inner: Vec<SharedChunk>,
    boundary: Vec<Boundary>,
}

/// 外侧只看是否加载和已存光照，不参与写回校验或编辑比对。
struct Boundary {
    pos: ChunkPos,
    chunk: Arc<Chunk>,
    light: Option<Arc<LightRows>>,
}

impl World {
    /// 采集以 `center` 为中心的 3×3×3 区块和六个面外各 3×3 个邻块的共享句柄。
    /// 之后的编辑不影响快照。后台算完后用 [`super::apply_region`] 校验并写回。
    pub fn snapshot_light(&self, center: ChunkPos) -> LightSnapshot {
        let base = center.offset([-1; 3]);
        let mut inner = Vec::with_capacity(27);
        for n in 0..27 {
            let pos = chunk_at(base, n);
            if let Some(chunk) = self.chunk_arc(pos) {
                inner.push(SharedChunk {
                    pos,
                    chunk: Arc::clone(chunk),
                    light: self.light.get(&pos).cloned(),
                    light_revision: self.light_revision(pos),
                    lit: self.lit_chunk(pos).cloned(),
                    cuts: None,
                    waterlog: self.waterlog.get(&pos).cloned(),
                });
            }
        }

        // 只有一轴距中心为 2。缺失的上邻块提供满天光，已加载但尚未写光则全黑。
        let mut boundary = Vec::with_capacity(54);
        for side in [-2, 2] {
            for a in -1..=1 {
                for b in -1..=1 {
                    for offset in [[side, a, b], [a, side, b], [a, b, side]] {
                        let pos = center.offset(offset);
                        if let Some(chunk) = self.chunk_arc(pos) {
                            boundary.push(Boundary {
                                pos,
                                chunk: Arc::clone(chunk),
                                light: self.light.get(&pos).cloned(),
                            });
                        }
                    }
                }
            }
        }
        LightSnapshot {
            center,
            inner,
            boundary,
        }
    }
}

impl LightSnapshot {
    /// 在工作线程组装快照并计算光照，结果只包含内层 27 个区块。
    pub fn compute(self, registry: &dyn BlockRegistry) -> RegionLight {
        let center = self.center;
        compute_region(&self.into_world(), registry, center)
    }

    fn into_world(self) -> World {
        let mut world = World::from_shared(self.inner);
        world.chunks.reserve(self.boundary.len());
        world.light.reserve(self.boundary.len());
        for b in self.boundary {
            world.chunks.insert(b.pos, b.chunk);
            if let Some(light) = b.light {
                world.light.insert(b.pos, light);
            }
        }
        world
    }
}
