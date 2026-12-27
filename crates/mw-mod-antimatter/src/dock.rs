//! 转运台：产区的台从旁边磁阱装一瓶，送到用处旁的台，倒进那边的磁阱。
//!
//! 打靶点八格内的台发瓶，其余的台收瓶。路上按每格几秒走，瓶有时限，太远的台不发。
//! 收的那边装不下就在瓶里等，超时排空。拆掉任一头，路上这一瓶跟着丢。

use mw_antimatter::{Bottle, Trap, BOTTLE_LIMIT_MILLIS};
use mw_world::BlockPos;

use crate::site::{near, AntimatterSite, Cell};

/// 路上每一格要多久，毫秒。
const MILLIS_PER_BLOCK: u64 = 4_000;
/// 转运台离它装卸的磁阱最远几格。
const DOCK_REACH: u64 = 2;

/// 一只在路上（或等着卸）的瓶。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Run {
    pub(crate) bottle: Bottle,
    pub(crate) to: BlockPos,
    /// 离到达还有多久。
    pub(crate) travel: u64,
}

/// 一个转运台的读数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DockView {
    /// 是发瓶的一头。
    pub source: bool,
    /// 手里这瓶的份数。
    pub units: u64,
    /// 离到达还有几毫秒。
    pub travel_millis: u64,
    /// 瓶还能保几毫秒。
    pub left_millis: u64,
}

fn distance(a: BlockPos, b: BlockPos) -> u64 {
    (a.x.abs_diff(b.x))
        .saturating_add(a.y.abs_diff(b.y))
        .saturating_add(a.z.abs_diff(b.z))
}

impl AntimatterSite {
    fn traps_at(&self, dock: BlockPos) -> impl Iterator<Item = (&BlockPos, &Trap)> {
        self.traps
            .iter()
            .filter(move |(&p, _)| near(p, dock, DOCK_REACH))
    }

    fn room_at(&self, dock: BlockPos) -> u64 {
        let free = |t: &Trap| t.size().capacity() - t.stored();
        self.traps_at(dock).map(|(_, t)| free(t)).sum()
    }

    /// 时限内到得了、装得下一整瓶的最近收瓶台。
    fn destination(&self, from: BlockPos) -> Option<BlockPos> {
        self.cells
            .iter()
            .filter(|&(&p, &c)| c == Cell::Dock && p != from && !self.is_source(p))
            .map(|(&p, _)| (distance(from, p), p))
            .filter(|&(d, p)| {
                d.saturating_mul(MILLIS_PER_BLOCK) < BOTTLE_LIMIT_MILLIS
                    && self.room_at(p) >= Bottle::CAPACITY
            })
            .min()
            .map(|(_, p)| p)
    }

    fn dispatch(&mut self, from: BlockPos) {
        let stored: u64 = self.traps_at(from).map(|(_, t)| t.stored()).sum();
        if stored < Bottle::CAPACITY {
            return;
        }
        let Some(to) = self.destination(from) else {
            return;
        };
        let mut bottle = Bottle::default();
        for (&pos, trap) in &mut self.traps {
            if near(pos, from, DOCK_REACH) {
                bottle.fill(trap);
            }
        }
        let travel = distance(from, to) * MILLIS_PER_BLOCK;
        self.runs.insert(from, Run { bottle, to, travel });
    }

    /// 走一步：路上的瓶往前走、到了就卸、超时排空；空闲的发瓶台装下一瓶。
    pub(crate) fn shuttle(&mut self, millis: u64) {
        let docks: Vec<BlockPos> = self
            .cells
            .iter()
            .filter(|&(_, &c)| c == Cell::Dock)
            .map(|(&p, _)| p)
            .collect();
        for dock in docks {
            let Some(mut run) = self.runs.remove(&dock) else {
                if self.is_source(dock) {
                    self.dispatch(dock);
                }
                continue;
            };
            self.dumped += run.bottle.advance(millis);
            run.travel = run.travel.saturating_sub(millis);
            if run.travel == 0 && self.cells.get(&run.to) == Some(&Cell::Dock) {
                for (&pos, trap) in &mut self.traps {
                    if near(pos, run.to, DOCK_REACH) {
                        run.bottle.pour(trap);
                    }
                }
            }
            if run.bottle.units() > 0 {
                self.runs.insert(dock, run);
            }
        }
    }

    /// `pos` 是转运台时给它的读数。
    pub fn dock(&self, pos: BlockPos) -> Option<DockView> {
        (self.cells.get(&pos) == Some(&Cell::Dock)).then(|| {
            let run = self.runs.get(&pos);
            DockView {
                source: self.is_source(pos),
                units: run.map_or(0, |r| r.bottle.units()),
                travel_millis: run.map_or(0, |r| r.travel),
                left_millis: run.map_or(0, |r| r.bottle.left_millis()),
            }
        })
    }
}
