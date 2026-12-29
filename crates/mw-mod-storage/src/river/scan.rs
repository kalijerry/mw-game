//! 只读扫描：水位计旁的机组、坝体和上游水面。

use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World};
use std::collections::{BTreeSet, VecDeque};

const MAX_UNITS: usize = 8;
const MAX_WALL: usize = 256;
const MAX_WATER: usize = 4096;
const CELLS_PER_WALL: usize = 16;
const SIDES: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// 方块表里认得的方块。
pub(super) struct Blocks {
    pub gauge: Option<BlockId>,
    wall: Option<BlockId>,
    water: Option<BlockId>,
    turbine: Option<BlockId>,
}

impl Blocks {
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        Self {
            gauge: blocks.lookup("base:reservoir_gauge"),
            wall: blocks.lookup("base:dam_wall_block"),
            water: blocks.lookup("base:water"),
            turbine: blocks.lookup("base:turbine_unit_t2"),
        }
    }

    /// 这个方块的增删会不会改变某座站。
    pub fn matters(&self, b: BlockId) -> bool {
        [self.gauge, self.wall, self.water, self.turbine].contains(&Some(b))
    }

    /// 登记为电网端子的机组方块。
    pub(super) fn turbine_blocks(&self) -> Vec<BlockId> {
        self.turbine.into_iter().collect()
    }

    /// 从 `from` 沿 `kind` 方块走到的所有格子（不含起点），最多 `most` 个。
    fn chain(&self, world: &World, from: BlockPos, kind: BlockId, most: usize) -> Vec<BlockPos> {
        let mut found = Vec::new();
        let mut seen = BTreeSet::from([from]);
        let mut queue = VecDeque::from([from]);
        while let Some(at) = queue.pop_front() {
            for side in SIDES {
                let p = at.offset(side);
                if found.len() < most && world.block(p) == Some(kind) && seen.insert(p) {
                    found.push(p);
                    queue.push_back(p);
                }
            }
        }
        found
    }

    pub fn turbines(&self, world: &World, gauge: BlockPos) -> Vec<BlockPos> {
        self.turbine
            .map_or_else(Vec::new, |b| self.chain(world, gauge, b, MAX_UNITS))
    }

    /// 可用库容的水格数。没有坝体、没有水或碰到未加载区块时为 `None`。
    pub fn water_cells(&self, world: &World, gauge: BlockPos) -> Option<u64> {
        let water = self.water?;
        let walls = self.chain(world, gauge, self.wall?, MAX_WALL);
        let limit = (walls.len() * CELLS_PER_WALL).min(MAX_WATER);
        let mut seen = BTreeSet::new();
        let mut queue: VecDeque<BlockPos> = walls.iter().copied().chain([gauge]).collect();
        while let Some(at) = queue.pop_front() {
            for side in SIDES {
                let p = at.offset(side);
                if p.y < gauge.y || seen.len() >= limit || seen.contains(&p) {
                    continue;
                }
                if world.block(p)? == water {
                    seen.insert(p);
                    queue.push_back(p);
                }
            }
        }
        (!seen.is_empty()).then_some(seen.len() as u64)
    }
}
