//! 一条热线：设备、在路上的批次，以及每过一整秒发生的事。

use crate::cell::{Cell, Kind, Thickness, FIX_SECS, LATCH_RELEASE, SPLIT_SECS};
use crate::table::{Batch, UNIT};
use crate::Site;
use std::collections::BTreeMap;

/// 多少份合成一件出库的物品。
pub const PER_ITEM: u64 = 100;

/// 一台设备这一秒能用上什么。没列的当没电、没料。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Supply {
    /// 供足了电。
    pub powered: bool,
    /// 靶站收到了束流。
    pub beam: bool,
    /// 靶站旁边有几块冷却块。
    pub coolers: u8,
    /// 靶站里备好的靶，连同一份轻离子。
    pub target: Option<Thickness>,
    /// 稳定化炉里有没有中子源。
    pub neutrons: bool,
}

/// 在转移管里走的一批料。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flight {
    /// 去哪台。
    pub to: Site,
    /// 还要几秒。
    pub left: u32,
    /// 料。
    pub batch: Batch,
}

/// 这一秒里要从设备料仓拿走或放进去的东西。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goods {
    /// 用掉一块靶和一份轻离子。
    UseTarget(Thickness),
    /// 用掉一份中子源。
    UseNeutrons,
    /// 出一块打过的靶。
    SpentTarget(Thickness),
    /// 出这么多件稳定岛核素。
    Island(u32),
    /// 出这么多件长寿重核。
    Long(u32),
    /// 出这么多件核碎片。
    Shards(u32),
}

/// 一条热线，也可以是互不相连的几条。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line {
    /// 全部设备。
    pub cells: BTreeMap<Site, Cell>,
    /// 在路上的批次。
    pub flights: Vec<Flight>,
}

fn items(amount: &mut u64) -> u32 {
    let n = *amount / (PER_ITEM * UNIT);
    *amount %= PER_ITEM * UNIT;
    u32::try_from(n).unwrap_or(u32::MAX)
}

impl Line {
    /// 整条线都静止，且没有哪台能开工。
    pub fn is_still(&self, supply: impl Fn(Site) -> Supply) -> bool {
        self.flights.is_empty()
            && self
                .cells
                .iter()
                .all(|(&at, c)| c.is_still() && !(c.kind == Kind::Target && starts(&supply(at))))
    }

    /// 推进一整秒。`now_s` 是走完后的游戏秒数；`route(从, 到)` 是两台之间走管道要几秒，
    /// 不通为 `None`；`goods` 收下这一秒的进出料。
    pub fn second(
        &mut self,
        now_s: u64,
        supply: impl Fn(Site) -> Supply,
        route: impl Fn(Site, Site) -> Option<u32>,
        mut goods: impl FnMut(Site, Goods),
    ) {
        for flight in &mut self.flights {
            flight.batch.decay();
            flight.left = flight.left.saturating_sub(1);
        }
        for (&at, cell) in &mut self.cells {
            let s = supply(at);
            cell.decay(now_s, s.powered);
            cell.work(&s, |g| goods(at, g));
        }
        self.land();
        self.send(route);
        for (&at, cell) in &mut self.cells {
            cell.unload(|g| goods(at, g));
        }
    }

    /// 到站的批次进设备；目的地不在了的散掉。
    fn land(&mut self) {
        let cells = &mut self.cells;
        self.flights.retain(|f| {
            let Some(cell) = cells.get_mut(&f.to).filter(|_| f.left == 0) else {
                return f.left > 0;
            };
            cell.batch.add(f.batch);
            cell.inbound = false;
            false
        });
    }

    /// 做好的料送往最近的空位。
    fn send(&mut self, route: impl Fn(Site, Site) -> Option<u32>) {
        let sites: Vec<Site> = self.cells.keys().copied().collect();
        for at in sites {
            let cell = &self.cells[&at];
            let goal: &[Kind] = match cell.kind {
                Kind::Target if cell.ready.hot() > 0 => &[Kind::Splitter],
                Kind::Splitter if cell.ready.hot() > 0 => &[Kind::Fixer, Kind::Latch],
                Kind::Latch if cell.batch.hot() >= LATCH_RELEASE => &[Kind::Fixer],
                _ => continue,
            };
            let nearest = |kind: Kind| {
                let open = self
                    .cells
                    .iter()
                    .filter(|(_, c)| c.kind == kind && c.open());
                open.filter_map(|(&to, _)| Some((route(at, to)?, to))).min()
            };
            let Some((secs, to)) = goal.iter().find_map(|&k| nearest(k)) else {
                continue;
            };
            let cell = self.cells.get_mut(&at).expect("设备还在");
            let batch = match cell.kind {
                Kind::Latch => {
                    cell.made += 1;
                    std::mem::take(&mut cell.batch)
                }
                _ => std::mem::take(&mut cell.ready),
            };
            self.cells.get_mut(&to).expect("设备还在").inbound = true;
            self.flights.push(Flight {
                to,
                left: secs.max(1),
                batch,
            });
        }
    }

    /// 拆掉一台：里面的料没了去处，算作散掉；飞往它的批次一并取消。
    pub fn remove(&mut self, at: Site) -> Option<Cell> {
        self.flights.retain(|f| f.to != at);
        self.cells.remove(&at)
    }
}

fn starts(s: &Supply) -> bool {
    s.powered && s.beam && s.target.is_some()
}

impl Cell {
    fn work(&mut self, s: &Supply, mut goods: impl FnMut(Goods)) {
        match self.kind {
            Kind::Target => self.shoot(s, goods),
            Kind::Splitter => {
                if self.left == 0 && !self.batch.is_empty() {
                    self.left = SPLIT_SECS;
                } else if self.left > 0 && s.powered {
                    self.left -= 1;
                    if self.left == 0 {
                        self.ready = self.batch.pick(self.pick);
                        self.tray.add(std::mem::take(&mut self.batch));
                        self.made += 1;
                    }
                }
            }
            Kind::Latch => {}
            Kind::Fixer => {
                if self.left == 0 && !self.batch.is_empty() {
                    // 中子源和电都有的那一刻定住能留多少，之后的十秒只是照完。
                    if s.powered && s.neutrons {
                        goods(Goods::UseNeutrons);
                        self.island += self.batch.stabilize();
                        self.tray.add(std::mem::take(&mut self.batch));
                        self.left = FIX_SECS;
                    }
                } else if self.left > 0 && s.powered {
                    self.left -= 1;
                    self.made += u64::from(self.left == 0);
                }
            }
        }
    }

    fn shoot(&mut self, s: &Supply, mut goods: impl FnMut(Goods)) {
        if self.left == 0 && self.ready.is_empty() && starts(s) {
            if let Some(target) = s.target {
                goods(Goods::UseTarget(target));
                self.target = Some(target);
                self.left = self.run.secs();
            }
            return;
        }
        let Some(target) = self.target.filter(|_| self.left > 0 && s.powered && s.beam) else {
            return;
        };
        let full = target.yield_per_sec() * UNIT;
        let made = if s.coolers >= target.coolers() {
            full
        } else {
            full / 2
        };
        self.batch.add(Batch::fresh(made));
        self.left -= 1;
        if self.left == 0 {
            goods(Goods::SpentTarget(target));
            self.target = None;
            self.ready = std::mem::take(&mut self.batch);
            self.made += 1;
        }
    }

    /// 不再变的料凑够整件就出库。
    fn unload(&mut self, mut goods: impl FnMut(Goods)) {
        for part in [&mut self.batch, &mut self.ready] {
            // 送走之前先把已经变完的留在盘里，管道只送热料。
            self.tray.long += std::mem::take(&mut part.long);
            self.tray.shards += std::mem::take(&mut part.shards);
        }
        let island = items(&mut self.island);
        let long = items(&mut self.tray.long);
        let shards = items(&mut self.tray.shards);
        for (n, made) in [
            (island, Goods::Island(island)),
            (long, Goods::Long(long)),
            (shards, Goods::Shards(shards)),
        ] {
            if n > 0 {
                goods(made);
            }
        }
    }
}
