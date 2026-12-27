//! 世界里见过的交换机柜和神经机架，以及它们按机房合出来的算力。

use std::collections::{BTreeMap, BTreeSet};

use mw_bioprocess::{tally, Pos, Tally};
use mw_world::{BlockId, BlockPos, BlockRegistry, WorldEvent};

/// 宿主对厂房的查询。
pub trait Halls {
    /// `pos` 这个方块所在的机房终端。
    fn hall_of(&self, pos: BlockPos) -> Option<BlockPos>;
    /// 这台机架此刻在不在干活。
    fn running(&self, rack: BlockPos) -> bool;
    /// 这间机房是不是供电不足。
    fn starved(&self, terminal: BlockPos) -> bool;
}

/// 一台交换机柜给库网的来源。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Source {
    /// 交换机柜。
    pub at: BlockPos,
    /// 同一间机房的几台共用一个组键，库网只计一次。
    pub group: BlockPos,
    /// 整间机房神经机架的账。
    pub tally: Tally,
}

/// 见过的方块。
#[derive(Debug, Default)]
pub struct NeuralSite {
    switch_ids: BTreeSet<BlockId>,
    rack_ids: BTreeSet<BlockId>,
    pub(crate) switches: BTreeSet<BlockPos>,
    pub(crate) racks: BTreeSet<BlockPos>,
}

fn pos(p: BlockPos) -> Pos {
    [p.x, p.y, p.z]
}

impl NeuralSite {
    /// 按方块表认出交换机柜和神经机架；名字不带 `base:`，没有的就认不出。
    pub fn new(blocks: &dyn BlockRegistry, switch: &str, rack: &str) -> Self {
        let all = |name: &str| {
            let first = blocks.lookup(&format!("base:{name}"));
            first.into_iter().flat_map(|first| {
                let n = blocks.state(first).map_or(1, |s| s.kind.variants());
                (0..n).map(move |i| BlockId(first.0 + u32::from(i)))
            })
        };
        Self {
            switch_ids: all(switch).collect(),
            rack_ids: all(rack).collect(),
            ..Self::default()
        }
    }

    /// 跟着世界事件记下放置和拆除。
    pub fn apply(&mut self, events: &[WorldEvent]) {
        for event in events {
            let WorldEvent::BlockChanged { pos, new, .. } = *event else {
                continue;
            };
            let known = [
                (&self.switch_ids, &mut self.switches),
                (&self.rack_ids, &mut self.racks),
            ];
            for (ids, placed) in known {
                if ids.contains(&new) {
                    placed.insert(pos);
                } else {
                    placed.remove(&pos);
                }
            }
        }
    }

    /// 每间有神经机架的机房的账。
    pub fn tallies(&self, halls: &dyn Halls) -> BTreeMap<BlockPos, Tally> {
        let mut rooms: BTreeMap<BlockPos, BTreeSet<Pos>> = BTreeMap::new();
        for &rack in &self.racks {
            if let Some(hall) = halls.hall_of(rack) {
                rooms.entry(hall).or_default().insert(pos(rack));
            }
        }
        let rooms = rooms.into_iter().map(|(hall, racks)| {
            let switches = self.switches.iter().copied();
            let switches = switches.filter(|&s| halls.hall_of(s) == Some(hall));
            let switches = switches.map(pos).collect();
            let mut t = tally(&switches, &racks, |[x, y, z]| {
                halls.running(BlockPos::new(x, y, z))
            });
            // 缺电时整间机房一起降速，算力和调度都减半。
            if halls.starved(hall) {
                t.units /= 2;
                t.slots /= 2;
            }
            (hall, t)
        });
        rooms.collect()
    }

    /// 所在机房有神经机架的交换机柜给库网的来源。
    pub fn sources(&self, halls: &dyn Halls) -> Vec<Source> {
        if self.racks.is_empty() {
            return Vec::new();
        }
        let tallies = self.tallies(halls);
        let source = |&at: &BlockPos| {
            let group = halls.hall_of(at)?;
            let tally = *tallies.get(&group)?;
            Some(Source { at, group, tally })
        };
        self.switches.iter().filter_map(source).collect()
    }
}
