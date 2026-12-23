//! 一座仓库的货：入库台、货架格、出库台，和发货单。

use std::collections::BTreeMap;

use crate::crane::Crane;
use crate::Pos;

/// 一格货架放多少件同一种货（暂定）。
pub const CELL: u64 = 256;
/// 堆垛机一趟最多带多少件（暂定）。
pub const PALLET: u64 = 64;
/// 入库台、出库台各能放多少件（暂定）。
pub const DOCK: u64 = 256;

/// 货物编号到件数。
pub type Stock = BTreeMap<u32, u64>;

/// 一格货架在巷道里的位置：离堆垛机起点几格远、比它高几层。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spot {
    /// 沿巷道的格数。
    pub along: u32,
    /// 层数。
    pub up: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Cell {
    pub spot: Spot,
    pub goods: Option<(u32, u64)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Bay {
    pub cells: BTreeMap<Pos, Cell>,
    pub inbound: Stock,
    pub outbound: Stock,
    /// 正在发哪种货。
    pub order: Option<u32>,
    /// 有没有堆垛机。
    pub manned: bool,
    pub powered: bool,
    pub crane: Crane,
}

/// 全部仓库，按操作台位置区分。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bays {
    pub(crate) bays: BTreeMap<Pos, Bay>,
    pub(crate) rest: u64,
}

pub(crate) fn add(stock: &mut Stock, item: u32, n: u64) {
    if n > 0 {
        *stock.entry(item).or_default() += n;
    }
}

pub(crate) fn total(stock: &Stock) -> u64 {
    stock.values().sum()
}

impl Bays {
    /// 登记一座仓库；已经有的不动。
    pub fn open(&mut self, desk: Pos) {
        self.bays.entry(desk).or_default();
    }

    /// 撤掉一座仓库，返回它名下的全部货。
    pub fn close(&mut self, desk: Pos) -> Stock {
        let Some(bay) = self.bays.remove(&desk) else {
            return Stock::new();
        };
        let mut out = bay.inbound;
        let cells = bay.cells.values().filter_map(|c| c.goods);
        for (item, n) in cells.chain(bay.outbound).chain(bay.crane.load) {
            add(&mut out, item, n);
        }
        out
    }

    /// 全部仓库的操作台。
    pub fn desks(&self) -> impl Iterator<Item = Pos> + '_ {
        self.bays.keys().copied()
    }

    /// 报上现在有哪些货架；没了的那些格子里的货按位置退回。
    pub fn set_racks(&mut self, desk: Pos, racks: &BTreeMap<Pos, Spot>) -> Vec<(Pos, u32, u64)> {
        let Some(bay) = self.bays.get_mut(&desk) else {
            return Vec::new();
        };
        let mut spilled = Vec::new();
        bay.cells.retain(|at, cell| {
            let keep = racks.contains_key(at);
            if !keep {
                spilled.extend(cell.goods.map(|(item, n)| (*at, item, n)));
            }
            keep
        });
        for (at, spot) in racks {
            bay.cells.entry(*at).or_default().spot = *spot;
        }
        spilled
    }

    /// 现在记着的货架和各自的货位。
    pub fn racks(&self, desk: Pos) -> impl Iterator<Item = (Pos, Spot)> + '_ {
        let cells = self.bays.get(&desk).into_iter().flat_map(|b| &b.cells);
        cells.map(|(at, c)| (*at, c.spot))
    }

    /// 仓库有没有堆垛机。
    pub fn set_crane(&mut self, desk: Pos, manned: bool) {
        if let Some(bay) = self.bays.get_mut(&desk) {
            bay.manned = manned;
        }
    }

    /// 电够不够；不够时堆垛机停在原地。
    pub fn set_power(&mut self, desk: Pos, on: bool) {
        if let Some(bay) = self.bays.get_mut(&desk) {
            bay.powered = on;
        }
    }

    /// 发哪种货；`None` 是停发。不是仓库返回 `false`。
    pub fn set_order(&mut self, desk: Pos, item: Option<u32>) -> bool {
        let bay = self.bays.get_mut(&desk);
        bay.map(|b| b.order = item).is_some()
    }

    /// 入库台还能收多少件。
    pub fn room(&self, desk: Pos) -> u64 {
        let used = self.bays.get(&desk).map(|b| total(&b.inbound));
        used.map_or(0, |n| DOCK.saturating_sub(n))
    }

    /// 往入库台放货，返回收下的件数。
    pub fn deliver(&mut self, desk: Pos, item: u32, n: u64) -> u64 {
        let take = n.min(self.room(desk));
        if let Some(bay) = self.bays.get_mut(&desk) {
            add(&mut bay.inbound, item, take);
        }
        take
    }

    /// 从出库台取走货，返回取到的件数。
    pub fn collect(&mut self, desk: Pos, item: u32, n: u64) -> u64 {
        let Some(bay) = self.bays.get_mut(&desk) else {
            return 0;
        };
        let have = bay.outbound.get(&item).copied().unwrap_or(0);
        let take = n.min(have);
        if take == have {
            bay.outbound.remove(&item);
        } else {
            bay.outbound.insert(item, have - take);
        }
        take
    }

    /// 入库台、出库台上的货。
    pub fn docks(&self, desk: Pos) -> Option<(&Stock, &Stock)> {
        let bay = self.bays.get(&desk)?;
        Some((&bay.inbound, &bay.outbound))
    }

    /// 货架格里的货，各种合计。
    pub fn stored(&self, desk: Pos) -> Stock {
        let mut out = Stock::new();
        let cells = self
            .bays
            .get(&desk)
            .into_iter()
            .flat_map(|b| b.cells.values());
        for (item, n) in cells.filter_map(|c| c.goods) {
            add(&mut out, item, n);
        }
        out
    }

    /// 货架总格数和放着货的格数。
    pub fn cells(&self, desk: Pos) -> (usize, usize) {
        let Some(bay) = self.bays.get(&desk) else {
            return (0, 0);
        };
        let full = bay.cells.values().filter(|c| c.goods.is_some()).count();
        (bay.cells.len(), full)
    }

    /// 正在发哪种货。
    pub fn order(&self, desk: Pos) -> Option<u32> {
        self.bays.get(&desk)?.order
    }
}
