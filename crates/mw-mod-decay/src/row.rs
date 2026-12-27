//! 单台热线设备：料仓、电网端子、欠着没放进出料口的货。

use crate::ids::{spent_count, HotIds};
use mw_decay::{Cell, Goods, Kind, Supply, Thickness};
use mw_machine::Machine;
use mw_power::{Port, Power};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::{RwLock, Weak};

/// 热线设备要接的最低电网档位。
pub const HOT_POWER_TIER: u8 = 6;

/// 做事时每秒要多少电。
pub const fn demand(kind: Kind) -> Power {
    match kind {
        Kind::Target => 1_200,
        Kind::Splitter => 400,
        Kind::Latch => 300,
        Kind::Fixer => 900,
    }
}

/// 停着的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotWait {
    /// 出料口满了，先搬空。
    OutputFull,
    /// 没有束流。
    Beam,
    /// 没有靶。
    Target,
    /// 没有轻离子安瓿。
    Ions,
    /// 没有中子源。
    Neutrons,
    /// 没接六档以上电网，或者电不够。
    Power,
    /// 做好的料没有空着的下一台可去，正在衰变。
    NoRoom,
    /// 等上一台送料。
    Idle,
}

/// 一台设备在世界和电网里的样子。
#[derive(Default)]
pub(crate) struct Row {
    pub owed: BTreeMap<u32, u32>,
    pub reach: BTreeMap<BlockPos, u32>,
    pub coolers: u8,
    pub beam: bool,
    pub machine: Option<Weak<RwLock<Machine>>>,
    pub index: Option<usize>,
    pub port: Option<Port>,
    pub grid_tier: u8,
    pub powered: bool,
}

impl Row {
    fn with<R>(&self, f: impl FnOnce(&mut Machine) -> R) -> Option<R> {
        let m = self.machine.as_ref().and_then(Weak::upgrade)?;
        let mut m = m.write().unwrap_or_else(|e| e.into_inner());
        Some(f(&mut m))
    }

    fn holds(&self, item: u32) -> bool {
        self.with(|m| m.input.count(item) > 0) == Some(true)
    }

    fn loaded(&self, ids: &HotIds) -> Option<Thickness> {
        let mut found = Thickness::ALL.into_iter();
        found.find(|&t| self.holds(ids.target(t)))
    }

    /// 这一秒能用上什么。`blocked` 是这台或它的下家有货没搬走，靶站不再开新的一批。
    pub fn supply(&self, kind: Kind, blocked: bool, ids: &HotIds) -> Supply {
        let target = kind == Kind::Target && !blocked && self.holds(ids.ions);
        Supply {
            powered: self.powered,
            beam: self.beam,
            coolers: self.coolers,
            target: target.then(|| self.loaded(ids)).flatten(),
            neutrons: kind == Kind::Fixer && self.holds(ids.neutrons),
        }
    }

    pub fn wait(&self, cell: &Cell, blocked: bool, ids: &HotIds) -> Option<HotWait> {
        let short = !self.powered;
        match cell.kind {
            _ if !self.owed.is_empty() => Some(HotWait::OutputFull),
            _ if cell.working() => short.then_some(HotWait::Power),
            Kind::Target if cell.ready.hot() > 0 => Some(HotWait::NoRoom),
            Kind::Target if blocked => Some(HotWait::OutputFull),
            Kind::Target if !self.beam => Some(HotWait::Beam),
            Kind::Target if self.loaded(ids).is_none() => Some(HotWait::Target),
            Kind::Target if !self.holds(ids.ions) => Some(HotWait::Ions),
            Kind::Splitter if cell.ready.hot() > 0 => Some(HotWait::NoRoom),
            Kind::Fixer if cell.batch.hot() > 0 && !self.holds(ids.neutrons) => {
                Some(HotWait::Neutrons)
            }
            Kind::Target => Some(HotWait::Power),
            Kind::Fixer if cell.batch.hot() > 0 => Some(HotWait::Power),
            _ => Some(HotWait::Idle),
        }
    }

    /// 这一轮申请多少电：在做的照付，备齐待开的先要。
    pub fn request(&self, cell: &Cell, blocked: bool, ids: &HotIds) -> Power {
        let ready = matches!(self.wait(cell, blocked, ids), Some(HotWait::Power));
        if cell.working() || ready {
            demand(cell.kind)
        } else {
            0
        }
    }

    /// 收下规则层报来的进出料。
    pub fn settle(&mut self, goods: Goods, ids: &HotIds) {
        let mut owe = |item, n| *self.owed.entry(item).or_default() += n;
        match goods {
            Goods::Island(n) => owe(ids.island, n),
            Goods::Long(n) => owe(ids.long, n),
            Goods::Shards(n) => owe(ids.shards, n),
            Goods::SpentTarget(t) => owe(ids.spent, spent_count(t)),
            Goods::UseTarget(t) => {
                self.with(|m| {
                    m.input.extract(ids.target(t), 1);
                    m.input.extract(ids.ions, 1);
                });
            }
            Goods::UseNeutrons => {
                self.with(|m| m.input.extract(ids.neutrons, 1));
            }
        }
    }

    /// 把欠着的货放进出料口。
    pub fn deliver(&mut self) {
        if self.owed.is_empty() {
            return;
        }
        let mut owed = std::mem::take(&mut self.owed);
        self.with(|m| {
            for (&item, n) in &mut owed {
                *n -= m.output.insert(item, *n);
            }
        });
        owed.retain(|_, n| *n > 0);
        self.owed = owed;
    }
}
