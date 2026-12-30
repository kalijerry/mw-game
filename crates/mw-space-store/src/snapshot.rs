//! 一个空间某一刻的方块。
use mw_world::{coord, BlockId, BlockPos, Chunk, ChunkPos, LocalPos, AIR, CHUNK_SIZE};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 一个空间某一刻的方块，见 [`crate::Space::snapshot`]。
pub struct Snapshot(pub(crate) BTreeMap<ChunkPos, Arc<Chunk>>);

impl Snapshot {
    /// 某格的方块，没有的地方是空气。坐标要在一圈以内，不替调用方绕圈。
    #[must_use]
    pub fn get(&self, p: BlockPos) -> BlockId {
        let chunk = self.0.get(&p.chunk());
        chunk.map_or(AIR, |c| c.get(p.local()))
    }

    /// 两份副本之间方块有没有动过。没动过的区块共用数据，只比指针，很快；
    /// 改了又改回来也算动过。
    #[must_use]
    pub fn same(&self, other: &Self) -> bool {
        self.0.len() == other.0.len()
            && (self.0.iter().zip(&other.0)).all(|(a, b)| a.0 == b.0 && Arc::ptr_eq(a.1, b.1))
    }

    /// 两份副本之间不一样的格子。只逐格比动过的区块，用时和空间多大几乎无关。
    #[must_use]
    pub fn changed(&self, other: &Self) -> Vec<BlockPos> {
        let gone = other.0.keys().filter(|k| !self.0.contains_key(k));
        let mut out = Vec::new();
        for &at in self.0.keys().chain(gone) {
            let (a, b) = (self.0.get(&at), other.0.get(&at));
            if a.zip(b).is_some_and(|(a, b)| Arc::ptr_eq(a, b)) {
                continue;
            }
            let origin = at.origin();
            for i in 0..(CHUNK_SIZE * CHUNK_SIZE * CHUNK_SIZE) as usize {
                let local = LocalPos::from_index(i);
                let block = |c: Option<&Arc<Chunk>>| c.map_or(AIR, |c| c.get(local));
                if block(a) != block(b) {
                    out.push(BlockPos::new(
                        origin.x + coord(i32::from(local.x)),
                        origin.y + coord(i32::from(local.y)),
                        origin.z + coord(i32::from(local.z)),
                    ));
                }
            }
        }
        out
    }
}
