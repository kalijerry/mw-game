//! 把已知的建造格转成普通空间网格，不调地形生成或照明引擎。

use mw_scene::voxel::ChunkMesh;
use mw_stream::{mesh_part, SlotMap};
use mw_world::{
    BlockAccess, BlockId, BlockPos, BlockRegistry, Chunk, ChunkMesher, ChunkPos, LocalPos,
    LodMesher, AIR,
};
use std::collections::BTreeMap;

const ORIGIN: ChunkPos = ChunkPos::new(0, 0, 0);

struct Shell(Chunk);

impl BlockAccess for Shell {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        Some(
            self.chunk_ref(pos.chunk())
                .map_or(AIR, |c| c.get(pos.local())),
        )
    }

    fn chunk_ref(&self, pos: ChunkPos) -> Option<&Chunk> {
        (pos == ORIGIN).then_some(&self.0)
    }

    fn is_uniform_air(&self, pos: ChunkPos) -> bool {
        pos != ORIGIN || self.0.is_empty()
    }
}

pub(super) fn build(
    cells: &BTreeMap<usize, BlockId>,
    registry: &dyn BlockRegistry,
    slots: &SlotMap,
    revision: u64,
) -> ChunkMesh {
    let mut chunk = Chunk::default();
    for (&index, &id) in cells {
        chunk.set(LocalPos::from_index(index), id);
    }
    // 远景按合并平面画。保留一格厚的墙、柱等，不做会丢掉稀疏方块的占据率降采样。
    let mesh = LodMesher::new(1).mesh(&Shell(chunk), registry, ORIGIN);
    ChunkMesh {
        key: [0; 3],
        revision,
        opaque: mesh_part(&mesh.opaque, &**slots, None),
        translucent: mesh_part(&mesh.translucent, &**slots, None),
        lamps: Vec::new(),
    }
}
