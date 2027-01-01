//! 独立方块数组直接承接每个阶段。绕过生成器的列缓存、区块存储和批次派发。
use mw_world::{BlockId, ChunkPos, Coord, AIR};
use mw_worldgen::{ChunkAccess, WorldGen};

pub struct Grid {
    corner: (Coord, Coord, Coord),
    pub cells: [BlockId; 4096],
}

impl Grid {
    pub fn draw(world: &WorldGen, pos: ChunkPos) -> Self {
        let mut grid = Self {
            corner: (pos.x * 16, pos.y * 16, pos.z * 16),
            cells: [AIR; 4096],
        };
        for stage in &world.stages {
            stage.apply(&world.ctx(), &mut grid);
        }
        grid
    }

    fn index(&self, x: Coord, y: Coord, z: Coord) -> Option<usize> {
        let (ox, oy, oz) = self.corner;
        let local = [x - ox, y - oy, z - oz];
        local
            .iter()
            .all(|a| (0..16).contains(a))
            .then(|| (local[0] + 16 * local[2] + 256 * local[1]) as usize)
    }
}

impl ChunkAccess for Grid {
    fn origin(&self) -> (Coord, Coord, Coord) {
        self.corner
    }

    fn get(&self, x: Coord, y: Coord, z: Coord) -> Option<BlockId> {
        self.index(x, y, z).map(|i| self.cells[i])
    }

    fn set(&mut self, x: Coord, y: Coord, z: Coord, block: BlockId) -> bool {
        if let Some(index) = self.index(x, y, z) {
            self.cells[index] = block;
            true
        } else {
            false
        }
    }
}
