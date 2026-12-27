//! 取海水的条件：挨着海平面上的水面，而且附近没有排水口（排出去的水会被原样抽回来）。

use std::collections::BTreeSet;

use mw_world::{BlockAccess, BlockId, BlockPos, Coord, WorldEvent};

use crate::entities::BlockEntities;
use crate::factory::Factory;
use crate::world_input::{is_water_surface, WorldInput, FACES};

/// 海平面高度；高出它的水是河和塘。和世界生成的海平面一致。
const SEA_LEVEL: Coord = 62;
/// 取水口和排水口在每个方向上至少隔开这么多格。
pub const OUTFALL_CLEARANCE: u64 = 8;

/// 哪些方块是排水口，以及它们放在了哪。
#[derive(Default)]
pub(crate) struct Outfalls {
    blocks: BTreeSet<BlockId>,
    at: BTreeSet<BlockPos>,
}

impl BlockEntities {
    /// 把机器方块登记为排水口。
    pub fn set_outfall(&mut self, block: BlockId) {
        self.outfalls.blocks.insert(block);
    }

    pub(crate) fn track_outfall(&mut self, pos: BlockPos, block: BlockId) {
        if self.outfalls.blocks.contains(&block) && self.outfalls.at.insert(pos) {
            self.pending_world
                .extend(self.water_machines.iter().copied());
        }
    }

    pub(crate) fn untrack_outfall(&mut self, pos: BlockPos) {
        if self.outfalls.at.remove(&pos) {
            self.pending_world
                .extend(self.water_machines.iter().copied());
        }
    }

    fn fouled(&self, pos: BlockPos) -> bool {
        self.outfalls.at.iter().any(|o| {
            [(o.x, pos.x), (o.y, pos.y), (o.z, pos.z)]
                .into_iter()
                .all(|(a, b): (Coord, Coord)| a.abs_diff(b) <= OUTFALL_CLEARANCE)
        })
    }
}

impl Factory {
    /// `pos` 上的取水口现在抽不抽得到海水。
    pub(crate) fn sea_open(&self, world: &dyn BlockAccess, pos: BlockPos) -> bool {
        let liquids = self.power.liquids();
        let sea = FACES.into_iter().any(|d| {
            let p = pos.offset(d);
            p.y <= SEA_LEVEL && is_water_surface(world, liquids, p)
        });
        sea && !self.machines.fouled(pos)
    }

    /// 取水口抽不到海水的原因是不是旁边有排水口。
    pub fn intake_fouled(&self, pos: BlockPos) -> bool {
        self.machines
            .machine_at(pos)
            .is_some_and(|id| self.plant.machine(id).world_input() == Some(WorldInput::Sea))
            && self.machines.fouled(pos)
    }
}

/// 这条世界事件会不会改变 `pos` 旁边有没有水面。
pub(crate) fn touches_water_surface(pos: BlockPos, event: &WorldEvent) -> bool {
    match *event {
        WorldEvent::BlockChanged { pos: p, .. } => {
            (p.x - pos.x).abs() <= 1
                && (p.z - pos.z).abs() <= 1
                && p.y >= pos.y - 1
                && p.y <= pos.y + 2
        }
        WorldEvent::ChunkLoaded(c) => {
            let here = pos.chunk();
            (c.x - here.x).abs() <= 1 && (c.y - here.y).abs() <= 1 && (c.z - here.z).abs() <= 1
        }
        WorldEvent::ChunkUnloaded(_) => false,
    }
}
