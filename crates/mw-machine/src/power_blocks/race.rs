//! Wheels on a water race. The race is read from the world as a table of cells and
//! handed to [`mw_millrace::solve`]; this only follows the blocks and sets outputs.

use super::{PowerBlocks, Terminal};
use crate::solar::FreeModel;
use mw_millrace::{downstream, Cell, Pos};
use mw_power::Grid;
use mw_world::{BlockAccess, BlockId, BlockPos, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};

/// Longest race followed from one wheel, in cells.
const MAX_CELLS: usize = 256;

#[derive(Default)]
pub(super) struct Races {
    /// Race blocks, and whether each is lined.
    blocks: BTreeMap<BlockId, bool>,
    /// Cells whose change can alter some wheel's supply, as of the last read.
    watch: BTreeSet<Pos>,
}

fn block_pos([x, y, z]: Pos) -> BlockPos {
    BlockPos { x, y, z }
}

/// The cells water could move to or from `p`.
fn touching(p: Pos) -> impl Iterator<Item = Pos> {
    let above = downstream(p).map(|q| [q[0], 2 * p[1] - q[1], q[2]]);
    downstream(p).into_iter().chain(above)
}

impl PowerBlocks {
    /// Count this block as a water race cell; `lined` races do not seep.
    pub fn register_race(&mut self, block: BlockId, lined: bool) {
        self.races.blocks.insert(block, lined);
    }

    fn race_wheels(&self) -> BTreeMap<Pos, usize> {
        self.at
            .iter()
            .filter_map(|(p, t)| match *t {
                Terminal::Source(i, b) => {
                    let free = self.generators.get(&b)?.free;
                    (free == Some(FreeModel::Race)).then_some(([p.x, p.y, p.z], i))
                }
                _ => None,
            })
            .collect()
    }

    /// Read every race again if one of `events` can matter to it.
    pub(super) fn refresh_races(
        &mut self,
        grid: &mut Grid,
        world: &dyn BlockAccess,
        events: &[WorldEvent],
    ) {
        let wheels = self.race_wheels();
        if wheels.is_empty() {
            self.races.watch.clear();
            return;
        }
        let touched = events.iter().any(|e| match *e {
            WorldEvent::ChunkLoaded(_) => true,
            WorldEvent::BlockChanged { pos, .. } => {
                let p = [pos.x, pos.y, pos.z];
                wheels.contains_key(&p) || self.races.watch.contains(&p)
            }
            WorldEvent::ChunkUnloaded(_) => false,
        });
        if !touched {
            return;
        }
        let mut cells = BTreeMap::new();
        let mut watch = BTreeSet::new();
        for &wheel in wheels.keys() {
            if cells.contains_key(&wheel) {
                continue;
            }
            cells.insert(wheel, Cell::Wheel);
            let mut queue = vec![wheel];
            let mut left = MAX_CELLS;
            while let Some(p) = queue.pop() {
                for q in touching(p) {
                    watch.insert(q);
                    if left == 0 || cells.contains_key(&q) {
                        continue;
                    }
                    let cell = if wheels.contains_key(&q) {
                        Cell::Wheel
                    } else {
                        let block = world.block(block_pos(q));
                        let Some(&lined) = block.and_then(|b| self.races.blocks.get(&b)) else {
                            continue;
                        };
                        let springs = self.springs(world, q, &mut watch);
                        match lined {
                            true => Cell::Lined { springs },
                            false => Cell::Earth { springs },
                        }
                    };
                    cells.insert(q, cell);
                    queue.push(q);
                    left -= 1;
                }
            }
        }
        let supply = mw_millrace::solve(&cells);
        for (p, i) in wheels {
            let out = supply.get(&p).map_or(0, |s| s.output());
            if grid.free_output(i) != out {
                grid.set_free_output(i, out);
            }
        }
        self.races.watch = watch;
    }

    /// Water blocks beside or above the race cell at `p`.
    fn springs(&self, world: &dyn BlockAccess, p: Pos, watch: &mut BTreeSet<Pos>) -> u8 {
        let [x, y, z] = p;
        let around = [
            [x + 1, y, z],
            [x - 1, y, z],
            [x, y, z + 1],
            [x, y, z - 1],
            [x, y + 1, z],
        ];
        watch.extend(around);
        around
            .iter()
            .filter(|&&q| {
                world
                    .block(block_pos(q))
                    .is_some_and(|b| self.liquids.contains(&b))
            })
            .count()
            .min(usize::from(mw_millrace::MAX_SPRINGS)) as u8
    }
}
