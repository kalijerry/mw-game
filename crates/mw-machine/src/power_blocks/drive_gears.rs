//! 齿轮传动串的电网出力协同：复用池化虚拟自由源补足多负载端口容量，
//! 并在地形/天气变动时核对仍在出力的总容量是否足以带动整串负载。

use super::drive::{drive_cap, ActiveTrain, DRIVE_TIER};
use super::{PowerBlocks, Terminal};
use mw_geartrain::RPM_EPS;
use mw_power::{rated_power, Grid, Port, Power, Source, SourceKind};
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

impl PowerBlocks {
    pub(super) fn rebind_gear_trains(
        &mut self,
        grid: &mut Grid,
        stores: &BTreeSet<usize>,
        tiers: &BTreeMap<usize, u8>,
    ) -> BTreeMap<BlockPos, u8> {
        for old in self.drive.trains.drain(..) {
            for extra in old.extras {
                grid.retire_source(extra);
                self.drive.pool.push(extra);
            }
        }
        self.drive.train_of.clear();
        let pending = std::mem::take(&mut self.drive.pending);
        let mut next = BTreeMap::new();
        for train in pending {
            if stores.contains(&train.node) || train.sources.is_empty() || train.loads == 0 {
                continue;
            }
            let cap = train
                .sources
                .iter()
                .filter_map(|(p, _)| {
                    let &Terminal::Source(_, b) = self.at.get(p)? else {
                        return None;
                    };
                    Some(drive_cap(self.generators.get(&b)?))
                })
                .min()
                .unwrap_or(DRIVE_TIER);
            let tier = tiers
                .get(&train.node)
                .copied()
                .unwrap_or(DRIVE_TIER)
                .clamp(DRIVE_TIER, cap);
            let idx = self.drive.trains.len();
            for &(src, _) in &train.sources {
                if matches!(self.at.get(&src), Some(Terminal::Source(..))) {
                    next.insert(src, tier);
                    self.drive.train_of.insert(src, idx);
                }
            }
            let mut extras = Vec::new();
            for _ in 0..train.loads.saturating_sub(1) {
                let id = match self.drive.pool.pop() {
                    Some(reused) => {
                        grid.set_source_node(reused, train.node);
                        grid.set_source_rating(reused, tier, rated_power(tier));
                        reused
                    }
                    None => {
                        let seq = self.next_seq;
                        self.next_seq += 1;
                        grid.add_source(Source {
                            port: Port {
                                node: train.node,
                                tier,
                                width: 1,
                                seq,
                            },
                            kind: SourceKind::Free,
                            priority: 1,
                            max_output: rated_power(tier),
                        })
                    }
                };
                extras.push(id);
            }
            self.drive.trains.push(ActiveTrain {
                sources: train.sources,
                demand: train.demand,
                tier,
                extras,
            });
        }
        next
    }

    fn source_live(&self, pos: BlockPos) -> bool {
        match self.sky.mask(pos) {
            Some(shade) => {
                shade == 0
                    && self
                        .drive
                        .last_sky
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .get(&pos)
                        .copied()
                        .unwrap_or(true)
            }
            None => self.drive.natural.get(&pos).copied().unwrap_or(0) > 0,
        }
    }

    fn train_active(&self, train_idx: usize) -> bool {
        let Some(train) = self.drive.trains.get(train_idx) else {
            return false;
        };
        let mut active_sources = 0usize;
        let mut active_cap = 0.0;
        for &(src, cap) in &train.sources {
            if self.source_live(src) {
                active_sources += 1;
                active_cap += cap;
            }
        }
        active_sources > 0 && active_cap + RPM_EPS >= train.demand
    }

    /// 更新地形或畜力驱动的出力；若属于齿轮传动串则连同同串电源和虚拟端口一起同步。
    pub(super) fn update_drive_output(
        &mut self,
        grid: &mut Grid,
        pos: BlockPos,
        source: usize,
        natural: Power,
    ) {
        self.drive.natural.insert(pos, natural);
        if let Some(&idx) = self.drive.train_of.get(&pos) {
            self.sync_train_outputs(grid, idx);
            return;
        }
        let out = self.drive.boost(pos, natural);
        if grid.free_output(source) != out {
            grid.set_free_output(source, out);
        }
    }

    pub(super) fn sync_train_outputs(&self, grid: &mut Grid, train_idx: usize) {
        let Some(train) = self.drive.trains.get(train_idx) else {
            return;
        };
        let active = self.train_active(train_idx);
        let full = rated_power(train.tier);
        for &(src, _) in &train.sources {
            let Some(&Terminal::Source(i, _)) = self.at.get(&src) else {
                continue;
            };
            let out = if active && self.source_live(src) {
                full
            } else {
                0
            };
            if grid.free_output(i) != out {
                grid.set_free_output(i, out);
            }
        }
        let extra_out = if active { full } else { 0 };
        for &extra in &train.extras {
            if grid.free_output(extra) != extra_out {
                grid.set_free_output(extra, extra_out);
            }
        }
    }

    pub(super) fn in_gear_train(&self, pos: BlockPos) -> bool {
        self.drive.train_of.contains_key(&pos)
    }

    /// 含风力等天空电源的齿轮串在每秒更新时同步同串虚拟端口及失载停机。
    pub(super) fn apply_sky_train_changes(
        &self,
        grid: &Grid,
        sky_power: &BTreeMap<BlockPos, Power>,
        out: &mut Vec<(usize, Power)>,
    ) {
        {
            let mut last = self
                .drive
                .last_sky
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            for (&pos, &power) in sky_power {
                last.insert(pos, power > 0);
            }
        }
        let mut set_out = |id: usize, want: Power| {
            out.retain(|&(seen, _)| seen != id);
            if grid.free_output(id) != want {
                out.push((id, want));
            }
        };
        for train in &self.drive.trains {
            if !train.sources.iter().any(|(p, _)| sky_power.contains_key(p)) {
                continue;
            }
            let mut active_sources = 0usize;
            let mut active_cap = 0.0;
            for &(src, cap) in &train.sources {
                let live = sky_power
                    .get(&src)
                    .map_or_else(|| self.source_live(src), |&p| p > 0);
                if live {
                    active_sources += 1;
                    active_cap += cap;
                }
            }
            let active = active_sources > 0 && active_cap + RPM_EPS >= train.demand;
            let full = rated_power(train.tier);
            for &(src, _) in &train.sources {
                if let Some(&Terminal::Source(i, _)) = self.at.get(&src) {
                    let is_sky = sky_power.contains_key(&src);
                    if active && is_sky {
                        continue;
                    }
                    let want = if active && self.source_live(src) {
                        full
                    } else {
                        0
                    };
                    set_out(i, want);
                }
            }
            let want = if active { full } else { 0 };
            for &extra in &train.extras {
                set_out(extra, want);
            }
        }
    }
}
