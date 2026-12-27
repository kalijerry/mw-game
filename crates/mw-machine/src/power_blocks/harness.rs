//! Draught wheels: they turn while an animal stands close by. Animals are not
//! terrain, so the host reports where they are; nothing needs feeding here.

use super::{PowerBlocks, Terminal};
use crate::solar::FreeModel;
use mw_power::Grid;
use mw_world::{coord, BlockPos};

/// How far to the side an animal can stand and still walk the wheel.
pub const HARNESS_REACH: i32 = 3;

impl PowerBlocks {
    /// Turn every draught wheel with one of `animals` (the cells they stand in)
    /// within [`HARNESS_REACH`] to the side and one block up or down, and stop
    /// the others. The last report holds until the next one.
    pub fn refresh_harness(&mut self, grid: &mut Grid, animals: &[BlockPos]) {
        let mut changes = Vec::new();
        for (&pos, terminal) in &self.at {
            let Terminal::Source(i, block) = *terminal else {
                continue;
            };
            let Some(g) = self.generators.get(&block) else {
                continue;
            };
            if g.free != Some(FreeModel::Harness) {
                continue;
            }
            let near = animals.iter().any(|a| {
                (a.x - pos.x).abs() <= coord(HARNESS_REACH)
                    && (a.z - pos.z).abs() <= coord(HARNESS_REACH)
                    && (a.y - pos.y).abs() <= coord(1)
            });
            changes.push((pos, i, if near { g.max_output } else { 0 }));
        }
        for (pos, i, natural) in changes {
            let power = self.drive.note(pos, natural);
            if grid.free_output(i) != power {
                grid.set_free_output(i, power);
            }
        }
    }
}
