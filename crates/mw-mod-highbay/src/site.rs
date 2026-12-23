//! 操作台、堆垛机和货架的归属，和按游戏时间推进。

use std::collections::{BTreeMap, BTreeSet};

use mw_high_bay::{Bays, Pos, Spot};
use mw_world::{body::turned, BlockId, BlockPos, BlockRegistry};

/// 堆垛机离操作台最远多少格（水平，暂定）。
pub const REACH: i32 = 16;
/// 巷道最长几格（暂定）。
pub const AISLE: i32 = 48;
/// 货架最高几层（暂定）。
pub const HEIGHT: i32 = 12;
/// 操作台每秒用多少电（暂定）。
pub const DESK_POWER: u64 = 20;
/// 一台堆垛机每秒用多少电（暂定）。
pub const CRANE_POWER: u64 = 120;

/// 操作台的进出货口：宿主接到管道能碰到的库存上。
pub trait DeskIo {
    /// 从操作台的进货格取走货，各种合计最多 `room` 件，返回取到的货。
    fn pull(&mut self, desk: BlockPos, room: u64) -> Vec<(u32, u64)>;
    /// 往操作台的出货格放货，返回放下的件数。
    fn push(&mut self, desk: BlockPos, item: u32, n: u64) -> u64;
}

/// 一个世界里的全部立体仓库。
#[derive(Clone, Debug, Default)]
pub struct HighBaySite {
    pub(crate) desk_blocks: BTreeSet<BlockId>,
    /// 堆垛机各朝向的方块，和朝向编号。
    pub(crate) crane_blocks: BTreeMap<BlockId, u8>,
    pub(crate) rack_blocks: BTreeSet<BlockId>,
    pub(crate) desks: BTreeSet<Pos>,
    pub(crate) cranes: BTreeMap<Pos, u8>,
    pub(crate) racks: BTreeSet<Pos>,
    pub(crate) bays: Bays,
}

pub(crate) fn key(p: BlockPos) -> Pos {
    [p.x, p.y, p.z]
}

pub(crate) fn at(p: Pos) -> BlockPos {
    BlockPos::new(p[0], p[1], p[2])
}

/// `rack` 在朝向 `turn` 的堆垛机的巷道里时，它的货位。
fn spot(crane: Pos, turn: u8, rack: Pos) -> Option<Spot> {
    let rel = [0, 1, 2].map(|i| i64::from(rack[i]) - i64::from(crane[i]));
    let dot = |v: [i32; 3]| {
        let [x, _, z] = turned(v, turn);
        rel[0] * i64::from(x) + rel[2] * i64::from(z)
    };
    let (along, side, up) = (dot([0, 0, 1]), dot([1, 0, 0]), rel[1]);
    let inside = (1..=i64::from(AISLE)).contains(&along)
        && side.abs() == 1
        && (0..i64::from(HEIGHT)).contains(&up);
    inside.then_some(Spot {
        along: along as u32,
        up: up as u32,
    })
}

impl HighBaySite {
    /// 按方块表认出三种方块；名字不带 `base:`，没有的就认不出。
    pub fn new(blocks: &dyn BlockRegistry, desk: &str, crane: &str, rack: &str) -> Self {
        let turns = |name: &str| {
            let first = blocks.lookup(&format!("base:{name}"));
            first.into_iter().flat_map(|first| {
                let n = blocks.state(first).map_or(1, |s| s.kind.variants());
                (0..n).map(move |i| (BlockId(first.0 + u32::from(i)), (i % 4) as u8))
            })
        };
        Self {
            desk_blocks: turns(desk).map(|t| t.0).collect(),
            crane_blocks: turns(crane).collect(),
            rack_blocks: turns(rack).map(|t| t.0).collect(),
            ..Self::default()
        }
    }

    /// 每张操作台用哪台堆垛机。
    pub(crate) fn assigned(&self) -> BTreeMap<Pos, (Pos, u8)> {
        let mut out = BTreeMap::new();
        for (&crane, &turn) in &self.cranes {
            let far = |d: &Pos| {
                let gap = |i: usize| i64::from(d[i]) - i64::from(crane[i]);
                gap(0).pow(2) + gap(2).pow(2)
            };
            let free = self.desks.iter().filter(|d| !out.contains_key(*d));
            if let Some((gap, desk)) = free.map(|d| (far(d), *d)).min() {
                if gap <= i64::from(REACH).pow(2) {
                    out.insert(desk, (crane, turn));
                }
            }
        }
        out
    }

    /// 按现在的方块重新分配堆垛机和货架，返回拆掉的货架里的货。
    /// 堆垛机没了时货架和货都留着，等下一台。
    pub(crate) fn rebuild(&mut self) -> Vec<(BlockPos, u32, u64)> {
        let cranes = self.assigned();
        let mut taken = BTreeSet::new();
        let mut next: BTreeMap<Pos, BTreeMap<Pos, Spot>> = BTreeMap::new();
        for (&desk, &(crane, turn)) in &cranes {
            let mine = next.entry(desk).or_default();
            for &rack in &self.racks {
                if let Some(s) = spot(crane, turn, rack) {
                    if taken.insert(rack) {
                        mine.insert(rack, s);
                    }
                }
            }
        }
        // 原来记着、方块还在、又没被别人认走的货架照旧留给它。
        for desk in self.bays.desks() {
            let mine = next.entry(desk).or_default();
            for (rack, s) in self.bays.racks(desk) {
                if self.racks.contains(&rack) && taken.insert(rack) {
                    mine.insert(rack, s);
                }
            }
        }
        let mut spilled = Vec::new();
        for (desk, racks) in next {
            let gone = self.bays.set_racks(desk, &racks).into_iter();
            spilled.extend(gone.map(|(p, item, n)| (at(p), item, n)));
            self.bays.set_crane(desk, cranes.contains_key(&desk));
        }
        spilled
    }

    /// 每张操作台连同它的堆垛机每秒要多少电。
    pub fn demands(&self) -> Vec<(BlockPos, u64)> {
        let cranes = self.assigned();
        let need = |d: &Pos| DESK_POWER + cranes.get(d).map_or(0, |_| CRANE_POWER);
        self.desks.iter().map(|d| (at(*d), need(d))).collect()
    }

    /// 告诉某张操作台这一段电够不够；不够时堆垛机停在原地。
    pub fn set_power(&mut self, desk: BlockPos, on: bool) {
        self.bays.set_power(key(desk), on);
    }

    /// 发哪种货，`None` 是停发；那里不是操作台返回 `false`。
    pub fn set_order(&mut self, desk: BlockPos, item: Option<u32>) -> bool {
        self.bays.set_order(key(desk), item)
    }

    /// 按游戏时间推进：先收进货，再走堆垛机，最后把出库台的货放到出货格。
    pub fn advance(&mut self, ms: u64, io: &mut dyn DeskIo) {
        for &d in &self.desks {
            let room = self.bays.room(d);
            if room > 0 {
                for (item, n) in io.pull(at(d), room) {
                    self.bays.deliver(d, item, n);
                }
            }
        }
        self.bays.advance(ms);
        for &d in &self.desks {
            let ready = self.bays.docks(d).map(|(_, out)| out.clone());
            for (item, n) in ready.unwrap_or_default() {
                let put = io.push(at(d), item, n);
                self.bays.collect(d, item, put);
            }
        }
    }
}
