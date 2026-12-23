//! 只读状态：给操作台窗口和堆垛机画面。

use mw_high_bay::{CraneAt, Stock};
use mw_world::BlockPos;

use crate::site::{at, key, HighBaySite};

/// 仓库没在存取的原因，只报最先要解决的一条。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stall {
    /// 附近没有堆垛机。
    NoCrane,
    /// 巷道两侧没有货架。
    NoRack,
    /// 供电不够。
    Power,
    /// 入库台有货但没有格子放得下。
    Full,
}

/// 一座仓库的状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WarehouseView {
    /// 货架格数。
    pub cells: usize,
    /// 放着货的格数。
    pub full: usize,
    /// 货架里的货。
    pub stored: Stock,
    /// 入库台上的货。
    pub inbound: Stock,
    /// 出库台上的货。
    pub outbound: Stock,
    /// 正在发哪种货。
    pub order: Option<u32>,
    /// 停着的原因；正常为 `None`。
    pub stall: Option<Stall>,
    /// 堆垛机。
    pub crane: Option<CraneAt>,
}

/// 画一台堆垛机要的东西。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CraneView {
    /// 堆垛机方块。
    pub home: BlockPos,
    /// 巷道朝向，0 北、1 东、2 南、3 西（方块正面）。
    pub turn: u8,
    /// 这一刻在做什么。
    pub at: CraneAt,
}

impl HighBaySite {
    /// `desk` 处仓库的状态；不是操作台为 `None`。
    pub fn view(&self, desk: BlockPos) -> Option<WarehouseView> {
        let p = key(desk);
        let (inbound, outbound) = self.bays.docks(p)?;
        let (cells, full) = self.bays.cells(p);
        let crane = self.bays.crane(p);
        let stuck =
            crane.is_some_and(|c| c.total_ms == 0 && c.load.is_none()) && !inbound.is_empty();
        let stall = match crane {
            None => Some(Stall::NoCrane),
            Some(_) if cells == 0 => Some(Stall::NoRack),
            Some(c) if c.total_ms > 0 && !c.moving => Some(Stall::Power),
            Some(_) if stuck && full == cells => Some(Stall::Full),
            Some(_) => None,
        };
        Some(WarehouseView {
            cells,
            full,
            stored: self.bays.stored(p),
            inbound: inbound.clone(),
            outbound: outbound.clone(),
            order: self.bays.order(p),
            stall,
            crane,
        })
    }

    /// 全部在用的堆垛机。
    pub fn cranes(&self) -> impl Iterator<Item = CraneView> + '_ {
        self.assigned()
            .into_iter()
            .filter_map(|(desk, (home, turn))| {
                Some(CraneView {
                    home: at(home),
                    turn,
                    at: self.bays.crane(desk)?,
                })
            })
    }
}
