//! Closing a tie switch between two live grids: they must be in phase. The
//! phase rule is `mw_power::restart`; the slip comes from the two frequencies.
//! Nothing here is saved: the answer depends only on the network and the game
//! second.

use crate::factory::Factory;
use mw_power::restart::{in_sync, next_sync, SYNC_WINDOW};
use mw_world::BlockPos;

/// Phase two sets slip past each other per second even at equal frequency.
const BASE_SLIP: u64 = 40;

/// Whether the open switch at some place may be closed now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tie {
    /// At most one side has a running generator: close at any time.
    Free,
    /// Two live grids in phase, for this many more seconds.
    Ready { seconds: u64 },
    /// Two live grids out of phase; in phase after this many seconds.
    Wait { seconds: u64 },
    /// The frequencies are too far apart to ever line up.
    TooFar,
}

impl Factory {
    /// What closing the open switch at `pos` would meet at game second `second`.
    pub fn tie_at(&self, pos: BlockPos, second: u64) -> Tie {
        if !self.cables.is_switch_at(pos) || !self.cables.switch_open(pos) {
            return Tie::Free;
        }
        let live = self.live_grids_beside(pos);
        let [a, b, ..] = live[..] else {
            return Tie::Free;
        };
        let (a, b) = (self.health_of(a), self.health_of(b));
        let slip = BASE_SLIP + a.frequency().abs_diff(b.frequency());
        if slip > SYNC_WINDOW {
            return Tie::TooFar;
        }
        let start = phase_of(pos);
        if in_sync(start, slip, second) {
            let held = (second..).take_while(|&s| in_sync(start, slip, s));
            return Tie::Ready {
                seconds: held.count() as u64,
            };
        }
        match next_sync(start, slip, second) {
            Some(at) => Tie::Wait {
                seconds: at - second,
            },
            None => Tie::TooFar,
        }
    }

    /// One node of every separate grid touching `pos` that has a fuel
    /// generator with fuel in it.
    fn live_grids_beside(&self, pos: BlockPos) -> Vec<usize> {
        let sides = crate::world_input::FACES
            .into_iter()
            .filter_map(|d| self.cable_node(pos.offset(d)));
        let mut parent = self.grid_roots();
        let nodes = parent.len();
        let grid = self.plant.grid();
        let live: std::collections::BTreeSet<usize> = self
            .power
            .burners()
            .filter(|&(_, source)| grid.fuel(source) > 0)
            .filter_map(|(at, _)| self.terminal_node(at))
            .filter(|&n| n < nodes)
            .map(|n| crate::cables::health::root(&mut parent, n))
            .collect();
        let mut seen = std::collections::BTreeSet::new();
        sides
            .filter(|&n| n < nodes)
            .filter(|&n| {
                let r = crate::cables::health::root(&mut parent, n);
                live.contains(&r) && seen.insert(r)
            })
            .collect()
    }
}

/// Where the two sides of the switch at `pos` stand at second zero.
fn phase_of(pos: BlockPos) -> u64 {
    let mixed = i128::from(pos.x) * 1009 + i128::from(pos.y) * 9176 + i128::from(pos.z) * 3571;
    mixed.rem_euclid(i128::from(mw_power::restart::TURN)) as u64
}
