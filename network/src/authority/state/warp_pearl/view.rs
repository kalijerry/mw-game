//! `warp_pearl` 的只读地形视图适配器，同时识别显式气泡柱方块与魂土/魂沙上的真实水源气泡柱。

use mw_player::mobility::{bubble_column_kind, BubbleColumn};
use mw_player::{CellVec, Medium, VoxelView};
use mw_world::{
    is_soul_base, BlockPos, BlockRegistry, Chunk, ChunkPos, FluidClass, Registry, MAGMA_BLOCK,
    MAX_BUBBLE_COLUMN_HEIGHT,
};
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

    fn is_water_source(&self, pos: BlockPos) -> bool {
        let Some(name) = self.name_at(CellVec::new(pos.x, pos.y, pos.z)) else {
            return false;
        };
        let Some(id) = self.reg.lookup(name) else {
            return false;
        };
        self.reg.fluid_class(id) == Some(FluidClass::Water)
            && self.reg.fluid(id).is_some_and(|f| f.is_source())
    }

    /// 按方块名向上下扫描真实水源气泡柱，避免 `soul_sand`/`soul_soil` 未进精简参考表时漏判。
    fn named_bubble_column(&self, pos: BlockPos) -> BubbleColumn {
        if !self.is_water_source(pos) {
            return BubbleColumn::None;
        }
        let mut cursor = pos;
        for _ in 0..MAX_BUBBLE_COLUMN_HEIGHT {
            let Some(y) = cursor.y.checked_sub(1) else {
                return BubbleColumn::None;
            };
            let below = BlockPos::new(cursor.x, y, cursor.z);
            let Some(name) = self.name_at(CellVec::new(below.x, below.y, below.z)) else {
                return BubbleColumn::None;
            };
            if self.is_water_source(below) {
                cursor = below;
                continue;
            }
            if is_soul_base(name) {
                return BubbleColumn::Up;
            }
            if name == MAGMA_BLOCK {
                return BubbleColumn::Down;
            }
            return BubbleColumn::None;
        }
        BubbleColumn::None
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
        if let Some(name) = self.name_at(c) {
            let explicit = bubble_column_kind(name);
            if explicit != BubbleColumn::None {
                return explicit;
            }
        }
        self.named_bubble_column(BlockPos::new(c.x, c.y, c.z))
    }
}

pub(super) fn chunk_of_f64(pos: [f64; 3]) -> ChunkPos {
    let cell = pos.map(|v| v.floor() as mw_coord::Coord);
    BlockPos::new(cell[0], cell[1], cell[2]).chunk()
}
