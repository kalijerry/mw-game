//! Wheels on a water race. The race is read from the world as a table of cells and
//! handed to [`mw_millrace::solve`]; this only follows the blocks and sets outputs.

use super::{PowerBlocks, Terminal};
use crate::solar::FreeModel;
use mw_millrace::{downstream, Cell, Drought, Pos, Supply};
use mw_power::Grid;
use mw_world::{BlockAccess, BlockId, BlockPos, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};

/// Longest race followed from one wheel, in cells.
const MAX_CELLS: usize = 256;

#[derive(Default)]
pub(super) struct Races {
    /// Race blocks and the kind of cell each makes.
    blocks: BTreeMap<BlockId, RaceBlock>,
    /// The dry-spell rule; without one the races never run low.
    drought: Option<Drought>,
    /// What each wheel got at the last read, by grid source.
    supply: BTreeMap<usize, Supply>,
    /// Game time since it last rained, and the time it was last counted.
    dry_ms: u64,
    seen_ms: Option<u64>,
    /// Cells whose change can alter some wheel's supply, as of the last read.
    watch: BTreeSet<Pos>,
}

/// What a race block is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RaceBlock {
    /// Plain dug channel; it seeps.
    Earth,
    /// Lined channel.
    Lined,
    /// Reservoir cell.
    Pond,
}

impl Races {
    fn output(&self, supply: Supply) -> u64 {
        match self.drought {
            Some(d) => d.output(supply, self.dry_ms),
            None => supply.output(),
        }
    }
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
    /// Count this block as a water race cell.
    pub fn register_race(&mut self, block: BlockId, kind: RaceBlock) {
        self.races.blocks.insert(block, kind);
    }

    /// Run races low after a long spell without rain.
    pub fn register_drought(&mut self, rule: Drought) {
        self.races.drought = Some(rule);
    }

    /// Whole minutes since it rained, for saving; `None` with no race wheel.
    pub fn race_dry_minutes(&self) -> Option<(BlockPos, u8)> {
        let (&[x, y, z], _) = self.race_wheels().iter().next()?;
        let minutes = u8::try_from(self.races.dry_ms / 60_000).unwrap_or(u8::MAX);
        Some((BlockPos { x, y, z }, minutes))
    }

    /// Restore what [`Self::race_dry_minutes`] saved.
    pub fn restore_race_dry(&mut self, minutes: u8) {
        self.races.dry_ms = u64::from(minutes) * 60_000;
    }

    /// True while some race can run low, so time has to be followed second by second.
    pub(crate) fn has_droughts(&self) -> bool {
        self.races.drought.is_some() && !self.races.supply.is_empty()
    }

    /// Count dry time up to `ms` and return the wheels whose output changes.
    pub(crate) fn drought_changes(
        &mut self,
        grid: &Grid,
        ms: u64,
    ) -> Vec<(usize, mw_power::Power)> {
        let since = self.races.seen_ms.replace(ms).unwrap_or(ms);
        if self.weather.precipitating() {
            self.races.dry_ms = 0;
        } else {
            self.races.dry_ms = self.races.dry_ms.saturating_add(ms.saturating_sub(since));
        }
        let races = &self.races;
        let changed = races.supply.iter().map(|(&i, &s)| (i, races.output(s)));
        changed
            .filter(|&(i, out)| grid.free_output(i) != out)
            .collect()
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
            self.races.supply.clear();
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
                        let Some(&kind) = block.and_then(|b| self.races.blocks.get(&b)) else {
                            continue;
                        };
                        let springs = self.springs(world, q, &mut watch);
                        match kind {
                            RaceBlock::Earth => Cell::Earth { springs },
                            RaceBlock::Lined => Cell::Lined { springs },
                            RaceBlock::Pond => Cell::Pond { springs },
                        }
                    };
                    cells.insert(q, cell);
                    queue.push(q);
                    left -= 1;
                }
            }
        }
        let supply = mw_millrace::solve(&cells);
        self.races.supply.clear();
        for (p, i) in wheels {
            let got = supply.get(&p).copied().unwrap_or_default();
            self.races.supply.insert(i, got);
            let out = self.races.output(got);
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
