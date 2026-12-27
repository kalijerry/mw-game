//! 见过的方块和每秒的结算。

use std::collections::BTreeMap;

use mw_antimatter::{Maker, Supply, Target, Trap, TrapSize};
use mw_world::{BlockId, BlockPos, BlockRegistry, WorldEvent};

use crate::dock::Run;

/// 配电柜离磁阱最远几格（三轴各自不超过这个数）。
const POWER_REACH: u64 = 2;
/// 磁阱离打靶点最远几格。
const TRAP_REACH: u64 = 4;
/// 打靶点在这么近的转运台负责发瓶。
const SOURCE_REACH: u64 = 8;
/// 用反物质的设备离磁阱最远几格。
const USE_REACH: u64 = 4;
/// 打靶点收到束时的能量；束流终端保证了这个下限。
const BEAM_MEV: u32 = 300;
const TICK: u64 = 1_000;

/// 一个方块是什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    /// 打靶点。
    Target,
    /// 磁阱。
    Trap(TrapSize),
    /// 配电柜。
    Power,
    /// 转运台。
    Dock,
}

/// 宿主给的外部条件。
pub trait Utilities {
    /// 打靶点此刻分到的束流强度（千分比）；收不到为 `None`。
    fn beam(&self, target: BlockPos) -> Option<u32>;
    /// 磁阱此刻有没有深冷。
    fn cold(&self, trap: BlockPos) -> bool;
}

/// 一个磁阱的读数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrapView {
    /// 现存份数。
    pub stored: u64,
    /// 容量。
    pub capacity: u64,
    /// 后备电还能撑的毫秒数。
    pub reserve_millis: u64,
}

/// 一个世界里的打靶点和磁阱。
#[derive(Debug, Default)]
pub struct AntimatterSite {
    kinds: BTreeMap<BlockId, Cell>,
    pub(crate) cells: BTreeMap<BlockPos, Cell>,
    pub(crate) makers: BTreeMap<BlockPos, Maker>,
    pub(crate) traps: BTreeMap<BlockPos, Trap>,
    /// 发瓶的转运台手里的瓶。
    pub(crate) runs: BTreeMap<BlockPos, Run>,
    /// 不满一秒的余数。
    pub(crate) pending: u64,
    /// 累计排空掉的份数。
    pub(crate) dumped: u64,
}

pub(crate) fn near(a: BlockPos, b: BlockPos, reach: u64) -> bool {
    a.x.abs_diff(b.x) <= reach && a.y.abs_diff(b.y) <= reach && a.z.abs_diff(b.z) <= reach
}

impl AntimatterSite {
    /// 按方块表认出 `names` 里的方块；名字不带 `base:`，方块表里没有的跳过。
    pub fn new(blocks: &dyn BlockRegistry, names: &[(&str, Cell)]) -> Self {
        let mut kinds = BTreeMap::new();
        for &(name, cell) in names {
            let Some(first) = blocks.lookup(&format!("base:{name}")) else {
                continue;
            };
            let turns = blocks.state(first).map_or(1, |s| s.kind.variants());
            kinds.extend((0..u32::from(turns)).map(|i| (BlockId(first.0 + i), cell)));
        }
        Self {
            kinds,
            ..Self::default()
        }
    }

    /// 跟着世界事件记下放置和拆除。拆掉磁阱，里面的存货跟着没了。
    pub fn apply(&mut self, events: &[WorldEvent]) {
        for event in events {
            let WorldEvent::BlockChanged { pos, new, .. } = *event else {
                continue;
            };
            let cell = self.kinds.get(&new).copied();
            if self.cells.get(&pos).copied() == cell {
                continue;
            }
            self.makers.remove(&pos);
            self.traps.remove(&pos);
            self.runs.remove(&pos);
            match cell {
                Some(cell) => self.insert(pos, cell),
                None => {
                    self.cells.remove(&pos);
                }
            }
        }
    }

    pub(crate) fn insert(&mut self, pos: BlockPos, cell: Cell) {
        self.cells.insert(pos, cell);
        match cell {
            Cell::Target => {
                self.makers.insert(pos, Maker::new(Target::Dedicated));
            }
            Cell::Trap(size) => {
                self.traps.insert(pos, Trap::new(size));
            }
            Cell::Power | Cell::Dock => {}
        }
    }

    /// 推进 `millis` 毫秒游戏时间。
    pub fn advance(&mut self, millis: u64, world: &dyn Utilities) {
        self.pending = self.pending.saturating_add(millis);
        while self.pending >= TICK {
            self.pending -= TICK;
            self.tick(world);
        }
    }

    fn tick(&mut self, world: &dyn Utilities) {
        for (&pos, trap) in &mut self.traps {
            let feeds = self
                .cells
                .iter()
                .filter(|&(&p, &c)| c == Cell::Power && near(p, pos, POWER_REACH))
                .count();
            let supply = Supply {
                main: feeds >= 1,
                second: feeds >= 2,
                cold: world.cold(pos),
            };
            self.dumped += trap.advance(supply, TICK);
        }
        for (&pos, maker) in &mut self.makers {
            let Some(rate) = world.beam(pos) else {
                continue;
            };
            let mut left = maker.run(BEAM_MEV, rate, TICK).units;
            if left == 0 {
                continue;
            }
            let mut near_traps: Vec<BlockPos> = self
                .traps
                .keys()
                .copied()
                .filter(|&p| near(p, pos, TRAP_REACH))
                .collect();
            near_traps.sort_by_key(|p| {
                let off = [
                    p.x.abs_diff(pos.x),
                    p.y.abs_diff(pos.y),
                    p.z.abs_diff(pos.z),
                ];
                (off.iter().sum::<u64>(), *p)
            });
            for at in near_traps {
                if let Some(trap) = self.traps.get_mut(&at) {
                    left = trap.put(left);
                }
            }
            self.dumped += left;
        }
        self.shuttle(TICK);
    }

    pub(crate) fn is_source(&self, dock: BlockPos) -> bool {
        self.makers.keys().any(|&p| near(p, dock, SOURCE_REACH))
    }

    /// `pos` 是不是打靶机。
    pub fn is_target(&self, pos: BlockPos) -> bool {
        self.makers.contains_key(&pos)
    }

    /// `pos` 是磁阱时给它的读数。
    pub fn trap(&self, pos: BlockPos) -> Option<TrapView> {
        self.traps.get(&pos).map(|t| TrapView {
            stored: t.stored(),
            capacity: t.size().capacity(),
            reserve_millis: t.reserve_millis(),
        })
    }

    /// `user` 够得着的磁阱里一共有没有 `units` 份。
    pub fn has_near(&self, user: BlockPos, units: u64) -> bool {
        let reachable = self.traps.iter().filter(|(&p, _)| near(p, user, USE_REACH));
        reachable.map(|(_, t)| t.stored()).sum::<u64>() >= units
    }

    /// 给 `user` 处的用处取 `units` 份，按位置顺序从够得着的磁阱里拿。
    /// 不够就一份也不动。
    pub fn take_near(&mut self, user: BlockPos, units: u64) -> bool {
        if !self.has_near(user, units) {
            return false;
        }
        let mut left = units;
        for (&pos, trap) in &mut self.traps {
            if near(pos, user, USE_REACH) {
                left -= trap.take(left);
            }
        }
        true
    }

    /// 累计排空掉的份数。
    pub fn dumped(&self) -> u64 {
        self.dumped
    }
}
