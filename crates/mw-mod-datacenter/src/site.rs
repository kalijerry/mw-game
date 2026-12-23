//! 世界里见过的交换机柜和服务器机柜，以及它们合出来的算力。

use std::collections::{BTreeMap, BTreeSet};

use mw_world::{BlockId, BlockPos, BlockRegistry, WorldEvent};

/// 一个在跑的机柜给多少算力（暂定）。
pub const UNITS_PER_RACK: u32 = 2;
/// 几个在跑的机柜多给一路订单调度（暂定）。
pub const SLOT_RACKS: u32 = 4;

/// 宿主对厂房的查询。
pub trait Halls {
    /// `pos` 这个方块所在的机房终端。
    fn hall_of(&self, pos: BlockPos) -> Option<BlockPos>;
    /// 这台机柜此刻在不在干活。
    fn running(&self, rack: BlockPos) -> bool;
    /// 这间机房是不是供电不足。
    fn starved(&self, terminal: BlockPos) -> bool;
}

/// 一间机房的账。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    /// 在跑的机柜数。
    pub running: u32,
    /// 机柜总数。
    pub racks: u32,
    /// 给库网的算力份数。
    pub units: u32,
    /// 给库网的订单调度路数。
    pub slots: u32,
}

/// 一台交换机柜给库网的来源。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Source {
    /// 交换机柜。
    pub at: BlockPos,
    /// 同一间机房的几台共用一个组键，库网只计一次。
    pub group: BlockPos,
    /// 整间机房的账。
    pub tally: Tally,
}

/// 见过的方块。
#[derive(Debug, Default)]
pub struct DataSite {
    switch_ids: BTreeSet<BlockId>,
    rack_ids: BTreeSet<BlockId>,
    pub(crate) switches: BTreeSet<BlockPos>,
    pub(crate) racks: BTreeSet<BlockPos>,
}

impl DataSite {
    /// 按方块表认出两种方块；名字不带 `base:`，没有的就认不出。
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

    /// 每间机房的账。没有机柜在成形机房里的不列。
    pub fn tallies(&self, halls: &dyn Halls) -> BTreeMap<BlockPos, Tally> {
        let mut out: BTreeMap<BlockPos, Tally> = BTreeMap::new();
        for &rack in &self.racks {
            let Some(hall) = halls.hall_of(rack) else {
                continue;
            };
            let tally = out.entry(hall).or_default();
            tally.racks += 1;
            tally.running += u32::from(halls.running(rack));
        }
        for (&hall, t) in &mut out {
            // 缺电时整间机房一起降速，算力减半。
            let halved = u32::from(halls.starved(hall)) + 1;
            t.units = t.running * UNITS_PER_RACK / halved;
            t.slots = t.running / SLOT_RACKS / halved;
        }
        out
    }

    /// 所有交换机柜给库网的来源。
    pub fn sources(&self, halls: &dyn Halls) -> Vec<Source> {
        if self.switches.is_empty() {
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

    /// `pos` 是不是见过的交换机柜。
    pub fn is_switch(&self, pos: BlockPos) -> bool {
        self.switches.contains(&pos)
    }
}
