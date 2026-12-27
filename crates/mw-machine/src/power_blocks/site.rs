//! Generators whose output follows the terrain around them: water wheels read the
//! liquid next to them, geothermal wells the lava. The output is set
//! when the block appears and whenever a block changes nearby or terrain loads, so
//! it depends on the world and never on how often the caller updates.

use super::{PowerBlocks, Terminal};
use crate::solar::FreeModel;
use mw_power::{Grid, Power};
use mw_world::{coord, BlockAccess, BlockId, BlockPos, WorldEvent};

/// How far from a source a changed block can matter.
const REACH: i32 = 1;
/// How far above or below sea level a tidal turbine still works.
const TIDE_REACH: i32 = 2;

impl PowerBlocks {
    /// Count this block as flowing liquid for [`FreeModel::Flow`] sources.
    pub fn register_liquid(&mut self, block: BlockId) {
        self.liquids.insert(block);
    }

    /// Count this block as a heat source for [`FreeModel::Heat`] sources.
    pub fn register_heat(&mut self, block: BlockId) {
        self.heat.insert(block);
    }

    /// Count this block as a natural steam vent: hotter than lava, but it scales up.
    pub fn register_vent(&mut self, block: BlockId) {
        self.vents.insert(block);
    }

    /// Blocks registered as flowing liquid.
    pub(crate) fn liquids(&self) -> &std::collections::BTreeSet<BlockId> {
        &self.liquids
    }

    /// Whether any terrain-driven generator kind exists, so callers can skip the
    /// grid when nothing could change.
    pub fn has_site_sources(&self) -> bool {
        self.generators.values().any(|g| {
            matches!(
                g.free,
                Some(
                    FreeModel::Flow { .. }
                        | FreeModel::Heat { .. }
                        | FreeModel::Tide { .. }
                        | FreeModel::Race
                )
            )
        })
    }

    /// Recompute the terrain-driven sources the events touch. Call after sync.
    pub fn refresh_site(
        &mut self,
        grid: &mut Grid,
        world: &dyn BlockAccess,
        events: &[WorldEvent],
    ) {
        // Called every tick, mostly with nothing to look at. Do not walk every generator then.
        let matters = |e: &WorldEvent| !matches!(e, WorldEvent::ChunkUnloaded(_));
        if !events.iter().any(matters) || !self.has_site_sources() {
            return;
        }
        self.refresh_races(grid, world, events);
        let mut changes = Vec::new();
        let mut tides = Vec::new();
        for (&pos, terminal) in &self.at {
            let Terminal::Source(i, block) = *terminal else {
                continue;
            };
            let Some(g) = self.generators.get(&block) else {
                continue;
            };
            let near = |p: BlockPos| {
                (p.x - pos.x).abs() <= coord(REACH)
                    && (p.y - pos.y).abs() <= coord(REACH)
                    && (p.z - pos.z).abs() <= coord(REACH)
            };
            let touched = |e: &WorldEvent| match *e {
                WorldEvent::ChunkLoaded(c) => {
                    let here = pos.chunk();
                    (c.x - here.x).abs() <= 1
                        && (c.y - here.y).abs() <= 1
                        && (c.z - here.z).abs() <= 1
                }
                WorldEvent::BlockChanged { pos: p, .. } => near(p),
                WorldEvent::ChunkUnloaded(_) => false,
            };
            if !events.iter().any(touched) {
                continue;
            }
            let count = |cells| cells_around(world, pos, cells);
            let share = |n: u64, num: u32, den: u32| n * u64::from(num) / u64::from(den.max(1));
            let out: Power = match g.free {
                Some(FreeModel::Flow { num, den }) => share(count(&self.liquids), num, den),
                Some(FreeModel::Heat { num, den }) => {
                    let lava = share(count(&self.heat), num, den);
                    let vents = count(&self.vents);
                    if vents == 0 {
                        lava.min(g.max_output / 2)
                    } else {
                        // 喷气孔的热水会结垢：没有回灌水时只剩六成。
                        let scaled = if count(&self.liquids) > 0 { 10 } else { 6 };
                        lava + share(vents * 2, num, den) * scaled / 10
                    }
                }
                Some(FreeModel::Tide { sea, num, den }) => {
                    let level = (pos.y - coord(sea)).abs() <= coord(TIDE_REACH);
                    let cap = if level {
                        share(count(&self.liquids), num, den).min(g.max_output)
                    } else {
                        0
                    };
                    tides.push((pos, cap));
                    continue;
                }
                _ => continue,
            };
            changes.push((pos, i, out.min(g.max_output)));
        }
        for (pos, cap) in tides {
            self.tides.insert(pos, cap);
        }
        for (pos, i, out) in changes {
            let out = self.drive.note(pos, out);
            grid.set_free_output(i, out);
        }
    }
}

/// How many of the 26 cells around `pos` hold one of `blocks`.
fn cells_around(
    world: &dyn BlockAccess,
    pos: BlockPos,
    blocks: &std::collections::BTreeSet<BlockId>,
) -> u64 {
    let mut n = 0;
    for dx in -REACH..=REACH {
        for dy in -REACH..=REACH {
            for dz in -REACH..=REACH {
                if (dx, dy, dz) == (0, 0, 0) {
                    continue;
                }
                let p = BlockPos::new(pos.x + coord(dx), pos.y + coord(dy), pos.z + coord(dz));
                n += u64::from(world.block(p).is_some_and(|b| blocks.contains(&b)));
            }
        }
    }
    n
}
