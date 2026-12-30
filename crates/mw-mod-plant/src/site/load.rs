//! 从 `site` 拆出：区块加载时的厂房部件扫描。

use super::{BlockAccess, BlockPos, PlantSite};
use mw_world::{chunk_may_have, ChunkPos, CHUNK_SIZE};

impl PlantSite {
    pub(super) fn scan_loaded<W: BlockAccess + ?Sized>(
        &mut self,
        world: &W,
        c: ChunkPos,
    ) -> Vec<BlockPos> {
        let (o, mut found) = (c.origin(), Vec::new());
        let ours = |b| self.catalog.part(b).is_some();
        if let Some(chunk) = world.chunk_ref(c) {
            chunk.for_each_matching(ours, |l, b| {
                found.push((o.offset([l.x.into(), l.y.into(), l.z.into()]), b));
            });
        } else if chunk_may_have(world, c, ours) {
            for x in 0..CHUNK_SIZE {
                for y in 0..CHUNK_SIZE {
                    for z in 0..CHUNK_SIZE {
                        let pos = o.offset([x, y, z]);
                        if let Some(b) = world.block(pos).filter(|&b| ours(b)) {
                            found.push((pos, b));
                        }
                    }
                }
            }
        }
        let mut parts = Vec::with_capacity(found.len());
        for (pos, b) in found {
            self.observe_part(world, pos, b);
            parts.push(pos);
        }
        parts
    }
}
