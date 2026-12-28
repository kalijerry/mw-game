//! 整块读出一个区块的方块和光照，供体素网格一类的缓存使用。

use crate::game::VoxelGame;
use mw_scene::voxel::world_view::WorldView;
use mw_world::{BlockId, BlockPos, ChunkPos};

impl VoxelGame {
    pub(crate) fn world_view(&self) -> WorldView<'_> {
        WorldView::new(self.dim.streamer.world(), self.registry())
    }

    /// 区块已加载，并且里面不全是空气。
    pub fn has_blocks(&self, chunk: ChunkPos) -> bool {
        self.world_view().has_blocks(chunk)
    }

    /// 依次给出区块里每一格的下标（`x + z*16 + y*256`）、方块和光照字节
    /// （高四位天光，低四位方块光，见 [`crate::unpack_light`]）。
    /// 光照还没算好的按露天算。区块没加载时返回 `false`，什么也不给。
    pub fn each_cell(&self, chunk: ChunkPos, each: impl FnMut(usize, BlockId, u8)) -> bool {
        self.world_view().each_cell(chunk, each)
    }

    /// 这一格的连接臂连着哪几个方向，第 `i` 位是 `Face::ALL[i]`。没有臂的方块为 0。
    pub fn links(&self, at: BlockPos) -> u8 {
        self.world_view().links(at)
    }
}
