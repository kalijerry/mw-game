//! `warp_pearl` 的只读地形视图适配器，避免将未登记的可选气泡柱方块误判为实心。

use mw_player::mobility::{bubble_column_kind, BubbleColumn};
use mw_player::{CellVec, Medium, VoxelView};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, FluidClass, Registry};
use std::collections::BTreeMap;

pub(super) struct ChunkTerrainView<'a> {
    pub(super) chunks: &'a BTreeMap<ChunkPos, Chunk>,
    pub(super) names: &'a [String],
    pub(super) reg: &'a Registry,
}

impl ChunkTerrainView<'_> {
    fn name_at(&self, c: CellVec) -> Option<&str> {
        let pos = BlockPos::new(c.x, c.y, c.z);
        let id = self.chunks.get(&pos.chunk())?.get(pos.local());
        self.names.get(id.0 as usize).map(String::as_str)
    }
}

impl VoxelView for ChunkTerrainView<'_> {
    fn medium(&self, c: CellVec) -> Medium {
        let Some(name) = self.name_at(c) else {
            return Medium::Solid;
        };
        if bubble_column_kind(name) != BubbleColumn::None {
            return Medium::Liquid;
        }
        let Some(id) = self.reg.lookup(name) else {
            return if name == "base:air" {
                Medium::Air
            } else {
                Medium::Solid
            };
        };
        if self.reg.is_solid(id) {
            Medium::Solid
        } else {
            match self.reg.fluid_class(id) {
                Some(FluidClass::Lava) => Medium::Lava,
                Some(FluidClass::Water) => Medium::Liquid,
                None => Medium::Air,
            }
        }
    }

    fn bubble_column(&self, c: CellVec) -> BubbleColumn {
        self.name_at(c)
            .map_or(BubbleColumn::None, bubble_column_kind)
    }
}

pub(super) fn chunk_of_f64(pos: [f64; 3]) -> ChunkPos {
    let cell = pos.map(|v| v.floor() as mw_coord::Coord);
    BlockPos::new(cell[0], cell[1], cell[2]).chunk()
}
