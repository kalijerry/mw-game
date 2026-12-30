//! 生成阶段看到的区块：世界坐标读写，范围外的读返回 `None`、写被忽略。
//! 一个区块是 16 × 16 × 16，与体素世界核心一致。

use crate::palette::BlockId;
use mw_world::{BlockPos, Chunk, ChunkPos, Coord, LocalPos, AIR, CHUNK_SIZE};

pub const SIZE: i64 = CHUNK_SIZE as i64;

pub trait ChunkAccess {
    /// 区块最小角的世界坐标。
    fn origin(&self) -> (i64, i64, i64);
    fn get(&self, x: i64, y: i64, z: i64) -> Option<BlockId>;
    fn set(&mut self, x: i64, y: i64, z: i64, block: BlockId) -> bool;

    /// 依次写满区块，保留逐格写入的修订号。
    fn fill_cells(&mut self, block: BlockId) {
        let (ox, oy, oz) = self.origin();
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                for y in oy..oy + SIZE {
                    self.set(x, y, z, block);
                }
            }
        }
    }

    /// 当前区块是否可能含任一方块。自定义实现可保守地返回 true。
    fn may_contain(&self, _blocks: &[BlockId]) -> bool {
        true
    }
}

/// 带位置的区块，实现 [`ChunkAccess`]。
pub struct Slab {
    pub pos: ChunkPos,
    pub chunk: Chunk,
}

impl Slab {
    pub fn new(pos: ChunkPos, fill: BlockId) -> Self {
        Slab {
            pos,
            chunk: Chunk::filled(fill),
        }
    }

    fn local(&self, x: Coord, y: Coord, z: Coord) -> Option<LocalPos> {
        let (ox, oy, oz) = self.origin();
        let r = |v: i64, o: i64| (0..SIZE).contains(&(v - o)).then_some((v - o) as u8);
        Some(LocalPos::new(r(x, ox)?, r(y, oy)?, r(z, oz)?))
    }
}

impl ChunkAccess for Slab {
    fn origin(&self) -> (i64, i64, i64) {
        let o: BlockPos = self.pos.origin();
        (o.x, o.y, o.z)
    }

    fn get(&self, x: i64, y: i64, z: i64) -> Option<BlockId> {
        self.local(x, y, z).map(|p| self.chunk.get(p))
    }

    fn set(&mut self, x: i64, y: i64, z: i64, block: BlockId) -> bool {
        self.local(x, y, z)
            .map(|p| self.chunk.set(p, block))
            .is_some()
    }

    fn fill_cells(&mut self, block: BlockId) {
        if self.chunk.revision() == 0 && self.chunk.uniform() == Some(AIR) {
            self.chunk = Chunk::from_single_cell_value(block);
        } else {
            for z in 0..CHUNK_SIZE as u8 {
                for x in 0..CHUNK_SIZE as u8 {
                    for y in 0..CHUNK_SIZE as u8 {
                        self.chunk.set(LocalPos::new(x, y, z), block);
                    }
                }
            }
        }
    }

    fn may_contain(&self, blocks: &[BlockId]) -> bool {
        self.chunk.present().any(|block| blocks.contains(&block))
    }
}

/// 有序方块摘要（FNV-1a），用于比较两次生成是否一致。
pub fn digest(chunk: &Chunk) -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    for (_, id) in chunk.iter() {
        h = (h ^ u64::from(id.0)).wrapping_mul(0x0000_0100_0000_01B3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::AIR;

    #[test]
    fn set_get_and_bounds_with_negative_origin() {
        let mut s = Slab::new(ChunkPos::new(-1, 0, 0), AIR);
        assert!(s.set(-1, 5, 0, BlockId(3)));
        assert_eq!(s.get(-1, 5, 0), Some(BlockId(3)));
        assert!(!s.set(0, 5, 0, BlockId(3)));
        assert!(!s.set(-1, 16, 0, BlockId(3)));
        assert_eq!(s.get(-17, 0, 0), None);
        assert_eq!(s.origin(), (-16, 0, 0));
    }
}
