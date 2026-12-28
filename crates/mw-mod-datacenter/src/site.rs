//! 世界里见过的交换机柜和服务器机柜，以及它们合出来的算力。

use std::collections::{BTreeMap, BTreeSet};

use mw_world::{BlockId, BlockPos, BlockRegistry, WorldEvent};

use crate::Model;

/// 一个在跑的机柜给多少算力（暂定）。
pub const UNITS_PER_RACK: u32 = 2;
/// 几个在跑的机柜多给一路订单调度（暂定）。
pub const SLOT_RACKS: u32 = 4;
/// 接上光纤的光互连机柜给多少算力（暂定）。没接上的和普通机柜一样。
pub const UNITS_PER_LINKED: u32 = 6;
/// 一根光纤跳线最长几格：两端方块坐标三轴距离之和（暂定）。
pub const FIBER_REACH: u64 = 4;
/// 一台交换机柜有几个光口，也就是最多带几台光互连机柜（暂定）。
pub const SWITCH_PORTS: usize = 8;

/// 机柜到本间交换机柜的网线最长几格（三轴距离之和），超了只给一半算力（暂定）。
pub const CABLE_REACH: u64 = 24;
/// 水平四面里挨着几台机柜就算没有过道：热风排不出去，只给一半算力（暂定）。
pub const CROWDED_SIDES: usize = 3;

/// 调度机柜给的算力份数（暂定），只有普通机柜的一半。
pub const UNITS_PER_SCHED: u32 = 1;
/// 一台调度机柜在订单调度上顶几台普通机柜（暂定）。
pub const SCHED_WEIGHT: u32 = 4;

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
    /// 光互连机柜总数。
    pub optical: u32,
    /// 调度机柜总数。
    pub sched: u32,
    /// 加速型机柜总数。
    pub accel: u32,
    /// 风冷机柜总数。
    pub air: u32,
    /// 接上了光纤的光互连机柜数。
    pub linked: u32,
    /// 在跑但摆得不好（挤在一起或网线太长）而只给一半算力的机柜数。
    pub throttled: u32,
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
    model_ids: BTreeMap<BlockId, Model>,
    optical_ids: BTreeSet<BlockId>,
    pub(crate) optical: BTreeSet<BlockPos>,
    pub(crate) switches: BTreeSet<BlockPos>,
    pub(crate) racks: BTreeSet<BlockPos>,
    /// 分型机柜：同时记在 `racks` 里，这里只记型号。由方块事件和存档认出。
    pub(crate) models: BTreeMap<BlockPos, Model>,
}

impl DataSite {
    /// 按方块表认出交换机柜、服务器机柜和光互连机柜；名字不带 `base:`，没有的就认不出。
    pub fn new(blocks: &dyn BlockRegistry, switch: &str, rack: &str, optical: &str) -> Self {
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
            optical_ids: all(optical).collect(),
            ..Self::default()
        }
    }

    /// 再认一种按普通机柜算的方块。
    pub fn also_rack(mut self, blocks: &dyn BlockRegistry, rack: &str) -> Self {
        if let Some(first) = blocks.lookup(&format!("base:{rack}")) {
            let n = blocks.state(first).map_or(1, |s| s.kind.variants());
            let ids = (0..n).map(|i| BlockId(first.0 + u32::from(i)));
            self.rack_ids.extend(ids);
        }
        self
    }

    /// 认一种分型机柜。
    pub fn also_model(mut self, blocks: &dyn BlockRegistry, rack: &str, model: Model) -> Self {
        if let Some(first) = blocks.lookup(&format!("base:{rack}")) {
            let n = blocks.state(first).map_or(1, |s| s.kind.variants());
            for i in 0..n {
                let id = BlockId(first.0 + u32::from(i));
                self.rack_ids.insert(id);
                self.model_ids.insert(id, model);
            }
        }
        self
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
                (&self.optical_ids, &mut self.optical),
            ];
            match self.model_ids.get(&new) {
                Some(&model) => self.models.insert(pos, model),
                None => self.models.remove(&pos),
            };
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
        let linked = self.linked(halls);
        for &rack in self.racks.iter().chain(&self.optical) {
            let Some(hall) = halls.hall_of(rack) else {
                continue;
            };
            let tally = out.entry(hall).or_default();
            let running = u32::from(halls.running(rack));
            let fast = u32::from(linked.contains(&rack));
            let model = self.models.get(&rack).copied();
            tally.racks += 1;
            tally.optical += u32::from(self.optical.contains(&rack));
            tally.linked += fast;
            tally.sched += u32::from(model == Some(Model::Sched));
            tally.accel += u32::from(model == Some(Model::Accel));
            tally.air += u32::from(model == Some(Model::Air));
            tally.running += running;
            let crowd = Model::crowded(model);
            let slow = u32::from(running == 1 && self.badly_placed(rack, hall, halls, crowd));
            tally.throttled += slow;
            let (mut full, mut lanes) = Model::supply(model);
            // 接上光纤的一台算力是三倍，订单调度上顶两台。
            if fast == 1 {
                (full, lanes) = (UNITS_PER_LINKED, 2);
            }
            tally.units += running * (full >> slow);
            tally.slots += running * lanes;
        }
        for (&hall, t) in &mut out {
            // 缺电时整间机房一起降速，算力减半。
            let halved = u32::from(halls.starved(hall)) + 1;
            t.units /= halved;
            t.slots = t.slots / SLOT_RACKS / halved;
        }
        out
    }

    /// 机柜摆得好不好：四面里挤了 `crowd` 台以上（见 [`crate::Model`]），或本间有交换机柜但最近的一台
    /// 超出 [`CABLE_REACH`]。只看位置，换掉一台只影响它和它的邻居。
    fn badly_placed(
        &self,
        rack: BlockPos,
        hall: BlockPos,
        halls: &dyn Halls,
        crowd: usize,
    ) -> bool {
        let sides = [(1, 0), (-1, 0), (0, 1), (0, -1)];
        let taken = sides.iter().filter(|&&(x, z)| {
            let next = rack.offset([x, 0, z]);
            self.racks.contains(&next) || self.optical.contains(&next)
        });
        if taken.count() >= crowd {
            return true;
        }
        let mut reach = self
            .switches
            .iter()
            .filter(|&&s| halls.hall_of(s) == Some(hall))
            .map(|&s| distance(rack, s))
            .peekable();
        reach.peek().is_some() && reach.all(|d| d > CABLE_REACH)
    }

    /// 接上光纤的光互连机柜：从本间交换机柜出发，一跳不超过 [`FIBER_REACH`]，
    /// 经已接上的光互连机柜接力；每台交换机柜的光口数限制整间能接几台。
    fn linked(&self, halls: &dyn Halls) -> BTreeSet<BlockPos> {
        let mut rooms: BTreeMap<BlockPos, Vec<BlockPos>> = BTreeMap::new();
        for &switch in &self.switches {
            if let Some(hall) = halls.hall_of(switch) {
                rooms.entry(hall).or_default().push(switch);
            }
        }
        let mut linked = BTreeSet::new();
        for (hall, mut ends) in rooms {
            let mut ports = ends.len() * SWITCH_PORTS;
            let mut free: BTreeSet<BlockPos> = self
                .optical
                .iter()
                .copied()
                .filter(|&p| halls.hall_of(p) == Some(hall))
                .collect();
            // 按接力顺序广度优先，离交换机柜近的先占光口。
            let mut next = 0;
            while next < ends.len() && ports > 0 {
                let from = ends[next];
                next += 1;
                let near: Vec<BlockPos> = free
                    .iter()
                    .copied()
                    .filter(|&p| distance(from, p) <= FIBER_REACH)
                    .take(ports)
                    .collect();
                for p in near {
                    free.remove(&p);
                    linked.insert(p);
                    ends.push(p);
                    ports -= 1;
                }
            }
        }
        linked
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

fn distance(a: BlockPos, b: BlockPos) -> u64 {
    a.x.abs_diff(b.x)
        .saturating_add(a.y.abs_diff(b.y))
        .saturating_add(a.z.abs_diff(b.z))
}
