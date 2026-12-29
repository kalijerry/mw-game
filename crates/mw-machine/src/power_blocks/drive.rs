//! Wheels that drive a machine directly. Mechanical drive only knows turning or
//! not: a driven wheel with any output gives each machine a full port of the
//! machine's tier, up to what the wheel can carry. Running `mw-geartrain` trains
//! allocate pooled virtual free sources for extra loads so one wheel can power
//! multiple machines up to its torque capacity; any fault detaches the train.

use super::{GeneratorKind, PowerBlocks, Terminal};
use crate::cables::{DrivenTrain, Network, BASE_CAPACITY, BASE_RPM};
use crate::solar::FreeModel;
use mw_power::{rated_power, Grid, Power};
use mw_world::{BlockId, BlockPos};
use std::collections::{BTreeMap, BTreeSet};

/// The tier of machine every wheel and wind hub can run directly.
pub(super) const DRIVE_TIER: u8 = 1;
/// The tier a metal water wheel reaches.
const METAL_WHEEL_TIER: u8 = 2;

/// The highest machine tier a source of this kind drives: water wheels above the
/// wooden one reach further than wind hubs.
pub(super) fn drive_cap(g: &GeneratorKind) -> u8 {
    let water = matches!(g.free, Some(FreeModel::Flow { .. }));
    if water && g.tier >= DRIVE_TIER {
        METAL_WHEEL_TIER
    } else {
        DRIVE_TIER
    }
}

pub(super) struct ActiveTrain {
    pub(super) sources: Vec<(BlockPos, f64)>,
    pub(super) demand: f64,
    pub(super) tier: u8,
    pub(super) extras: Vec<usize>,
}

#[derive(Default)]
pub(super) struct Driven {
    /// Driving sources, with the tier each one runs its machine at.
    pub(super) at: BTreeMap<BlockPos, u8>,
    /// What terrain alone gives each water wheel, driven or not.
    pub(super) natural: BTreeMap<BlockPos, Power>,
    /// Pending running gear trains handed in by `Factory::connect_cables`.
    pub(super) pending: Vec<DrivenTrain>,
    /// Active multi-load gear trains after `rebind_driven`.
    pub(super) trains: Vec<ActiveTrain>,
    /// Maps each real source in an active gear train to its index in `trains`.
    pub(super) train_of: BTreeMap<BlockPos, usize>,
    /// Retired pooled virtual `Free` source indices reused across rebuilds.
    pub(super) pool: Vec<usize>,
    /// Last wind/sky liveness observed by `free_changes` for gear-train sky sources.
    pub(super) last_sky: std::sync::Mutex<BTreeMap<BlockPos, bool>>,
}

impl Driven {
    /// The output to hand the grid for a source giving `natural` on its own.
    pub(super) fn boost(&self, pos: BlockPos, natural: Power) -> Power {
        match self.at.get(&pos) {
            Some(&tier) if natural > 0 => rated_power(tier),
            _ => natural,
        }
    }
}

impl PowerBlocks {
    /// Whether `block` stores power.
    pub(crate) fn is_storage(&self, block: BlockId) -> bool {
        self.storages.contains_key(&block)
    }

    /// Terminals that only give power out: generator blocks and host sources.
    pub(crate) fn feed_positions(&self) -> BTreeSet<BlockPos> {
        let blocks = self.at.iter();
        let blocks = blocks.filter(|(_, t)| matches!(t, Terminal::Source(..)));
        let sites = self.site.positions();
        let sites = sites.filter(|&p| self.site_source(p).is_some());
        blocks.map(|(&p, _)| p).chain(sites).collect()
    }

    /// Storage terminals (batteries and host stores): never boosted by drives.
    pub(crate) fn store_positions(&self) -> BTreeSet<BlockPos> {
        let blocks = self
            .at
            .iter()
            .filter(|(_, t)| matches!(t, Terminal::Store(..)))
            .map(|(&p, _)| p);
        let sites = self
            .site
            .positions()
            .filter(|&p| self.site_store(p).is_some());
        blocks.chain(sites).collect()
    }

    /// `(rpm, capacity)` of every generator block for `mw-geartrain` solving.
    pub(crate) fn drive_source_specs(&self) -> BTreeMap<BlockPos, (f64, f64)> {
        self.at
            .iter()
            .filter_map(|(&pos, t)| {
                let Terminal::Source(_, block) = *t else {
                    return None;
                };
                let g = self.generators.get(&block)?;
                let cap = BASE_CAPACITY * f64::from(g.tier.saturating_add(1));
                Some((pos, (BASE_RPM, cap)))
            })
            .collect()
    }

    /// Hand the latest running gear trains from `Factory::connect_cables` to `bind`.
    pub(crate) fn set_driven_trains(&mut self, trains: Vec<DrivenTrain>) {
        self.drive.pending = trains;
    }

    /// Whether the source at `pos` turns: a wind hub under open sky, or a water
    /// wheel the terrain is feeding. Read from the terrain alone, not from the
    /// output at this second, so it does not depend on how time is sliced.
    pub fn is_turning(&self, grid: &Grid, pos: BlockPos) -> bool {
        let Some(&Terminal::Source(i, _)) = self.at.get(&pos) else {
            return false;
        };
        match self.sky.mask(pos) {
            Some(shade) => shade == 0,
            None => grid.free_output(i) > 0,
        }
    }

    /// Take over which wheels drive a machine after the network was rebuilt.
    /// `tiers` holds the tier of the machine on each grid node; other devices
    /// count as tier 1. A node with a battery on it is not a direct drive, or the
    /// battery would charge from the boosted output.
    pub(super) fn rebind_driven(
        &mut self,
        grid: &mut Grid,
        net: &Network,
        tiers: &BTreeMap<usize, u8>,
    ) {
        let stores: BTreeSet<usize> = self
            .at
            .iter()
            .filter(|(_, t)| matches!(t, Terminal::Store(..)))
            .filter_map(|(p, _)| net.attach.get(p).copied())
            .collect();
        let mut next = self.rebind_gear_trains(grid, &stores, tiers);
        for &p in &net.driven {
            if self.drive.train_of.contains_key(&p) {
                continue;
            }
            let Some(&node) = net.attach.get(&p) else {
                continue;
            };
            let Some(&Terminal::Source(_, block)) = self.at.get(&p) else {
                continue;
            };
            let Some(g) = self.generators.get(&block) else {
                continue;
            };
            if stores.contains(&node) {
                continue;
            }
            let machine = tiers.get(&node).copied().unwrap_or(DRIVE_TIER);
            next.insert(p, machine.clamp(DRIVE_TIER, drive_cap(g)));
        }
        let at = &self.at;
        self.drive.natural.retain(|p, _| at.contains_key(p));
        self.drive
            .last_sky
            .get_mut()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|p, _| at.contains_key(p));
        let touched: BTreeSet<BlockPos> =
            self.drive.at.keys().chain(next.keys()).copied().collect();
        self.drive.at = next;
        for pos in touched {
            let Some(&Terminal::Source(i, block)) = self.at.get(&pos) else {
                continue;
            };
            let Some(g) = self.generators.get(&block) else {
                continue;
            };
            let (tier, max_output) = match self.drive.at.get(&pos) {
                Some(&drive) => (drive, g.max_output.max(rated_power(drive))),
                None => (g.tier, g.max_output),
            };
            grid.set_source_rating(i, tier, max_output);
            if !self.drive.train_of.contains_key(&pos) {
                if let Some(&natural) = self.drive.natural.get(&pos) {
                    grid.set_free_output(i, self.drive.boost(pos, natural));
                }
            }
        }
        for idx in 0..self.drive.trains.len() {
            self.sync_train_outputs(grid, idx);
        }
    }
}
