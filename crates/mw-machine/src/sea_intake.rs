//! 取海水的条件：挨着海平面上的水面，而且附近没有排水口（排出去的水会被原样抽回来）。

use std::collections::{BTreeSet, HashSet};

use mw_world::{BlockAccess, BlockId, BlockPos, ChunkPos, Coord, WorldEvent};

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

/// 批量筛出本批事件可能影响水面条件的取水机，避免按机器数×事件数逐对扫描。
pub(crate) fn touched_water_machines(
    machines: &[BlockPos],
    events: &[WorldEvent],
) -> Vec<BlockPos> {
    let loaded: HashSet<ChunkPos> = events
        .iter()
        .filter_map(|e| match *e {
            WorldEvent::ChunkLoaded(c) => Some(c),
            _ => None,
        })
        .collect();
    let near_loaded = |pos: BlockPos| {
        if loaded.is_empty() {
            return false;
        }
        let here = pos.chunk();
        (-1i64..=1).any(|dx| {
            let Some(x) = here.x.checked_add(dx) else {
                return false;
            };
            (-1i64..=1).any(|dy| {
                let Some(y) = here.y.checked_add(dy) else {
                    return false;
                };
                (-1i64..=1).any(|dz| {
                    here.z
                        .checked_add(dz)
                        .is_some_and(|z| loaded.contains(&ChunkPos::new(x, y, z)))
                })
            })
        })
    };
    let mut changed: Option<HashSet<BlockPos>> = None;
    let mut out = Vec::new();
    for &pos in machines {
        if near_loaded(pos) {
            out.push(pos);
            continue;
        }
        let set = changed.get_or_insert_with(|| {
            events
                .iter()
                .filter_map(|e| match *e {
                    WorldEvent::BlockChanged { pos, .. } => Some(pos),
                    _ => None,
                })
                .collect()
        });
        if set.is_empty() {
            continue;
        }
        let hit = (-1i64..=1).any(|dx| {
            let Some(x) = pos.x.checked_add(dx) else {
                return false;
            };
            (-1i64..=2).any(|dy| {
                let Some(y) = pos.y.checked_add(dy) else {
                    return false;
                };
                (-1i64..=1).any(|dz| {
                    pos.z
                        .checked_add(dz)
                        .is_some_and(|z| set.contains(&BlockPos::new(x, y, z)))
                })
            })
        });
        if hit {
            out.push(pos);
        }
    }
    out
}
