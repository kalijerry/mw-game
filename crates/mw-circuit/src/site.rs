//! 一个维度的全部信号电路。
//!
//! 宿主的固定用法：[`Site::load_chunk`] 对账新载入的区块，[`Site::edit`] 报告之后的每次方块变化，
//! [`Site::advance`] 按游戏时间推进，再把 [`Output::writes`] 写回世界；写成后照常由 `edit` 报回来。
//! 区块卸载时调用 [`Site::unload_chunk`]，其中的电路照常运算，外观等重新载入时对上。
//!
//! 推进只发生在 [`STEP_MS`] 的整数倍时刻，与宿主多久调用一次无关。

use crate::piece::{Piece, Switch};
use crate::sensor::{Senses, Sensor};
use crate::site_chip::Chips;
use crate::site_hold::Trace;
use crate::site_port::{Links, PortInput};
use mw_signal::{Cell, Change, Circuit};
use mw_world::coord;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
mod put;

/// 一步的游戏毫秒数。
pub const STEP_MS: u64 = 50;
/// 按钮按下后保持的步数（暂定值）。
pub const BUTTON_STEPS: u64 = 20;
/// 每隔多少步更新一次外观，也就是同一格最多多久换一次方块。
pub const LOOK_STEPS: u64 = 5;
/// 一次外观更新最多换多少格，剩下的排到下一次（暂定值）。
pub const LOOK_BUDGET: usize = 1024;

/// 推进的结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Output {
    /// 要换的方块。同一格只出现一次。
    pub writes: Vec<(Cell, Piece)>,
    /// 受控方块（[`crate::RECEIVERS`]）的输入变化，按发生先后，同一步内按坐标升序。
    /// `old` 为 0 而 `new` 大于 0 就是刚收到信号。
    pub signals: Vec<Change>,
    /// 端口输入面的取样，按时刻、再按格与面升序。交给登记端口的一方。
    pub ports: Vec<PortInput>,
}

/// 世界里现有的一格电路方块（信号线除外）。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shown {
    pub piece: Piece,
    pub busy: bool,
    pub queued: bool,
    /// 所在区块是否载入。没载入时照常运算，但不换方块，也不通知受控方块。
    pub loaded: bool,
}

/// 一个维度的全部信号电路，见模块说明。
#[derive(Clone, Debug, Default)]
pub struct Site {
    pub(crate) circuit: Circuit,
    /// 已推进到第几个 [`STEP_MS`]，还没推进过是 `None`。
    pub(crate) done: Option<u64>,
    /// 按着的按钮与弹起的时刻。
    pub(crate) buttons: BTreeMap<Cell, u64>,
    /// 踩着的压力板。
    pub(crate) stood: BTreeSet<Cell>,
    /// 因信号而打开的门，按下半格记。
    pub(crate) doors: BTreeSet<Cell>,
    /// 上次没写成、要再动一次的门，按下半格记。
    pub(crate) retry: BTreeSet<Cell>,
    pub(crate) shown: HashMap<Cell, Shown>,
    pub(crate) queue: VecDeque<Cell>,
    /// 受控方块，不论所在区块是否载入。
    pub(crate) receivers: BTreeSet<Cell>,
    pub(crate) trace: Trace,
    pub(crate) links: Links,
    pub(crate) chips: Chips,
    /// 传感器看到的现状与各个时钟的位置。
    pub(crate) senses: Senses,
    pub(crate) clocks: BTreeSet<Cell>,
    pub(crate) hits: BTreeMap<Cell, u32>,
    /// 比较/相减元件坐标，供背面模拟读数刷新。
    pub(crate) comparators: BTreeSet<Cell>,
    /// 石/轻/重压力板坐标。
    pub(crate) extra_plates: BTreeSet<Cell>,
    pub(crate) extra: crate::site_extra::ExtraState,
    /// 容器与雕像的只读比较器强度（不落盘，由宿主每拍同步）。
    pub(crate) meters: BTreeSet<Cell>,
    /// 六向侦测器状态与发射器/投掷器轮询游标。
    pub(crate) observers: crate::site_observer::Observers,
}

pub(crate) fn lower_half(cell: Cell, upper: bool) -> Cell {
    [cell[0], cell[1] - coord(i32::from(upper)), cell[2]]
}

impl Site {
    /// 空电路。
    pub fn new() -> Self {
        Self::default()
    }

    /// 已推进到的时刻，按 [`STEP_MS`] 取整；还没推进过是 `None`。
    pub fn now_ms(&self) -> Option<u64> {
        self.done.map(|n| n * STEP_MS)
    }

    /// 没有任何电路方块。
    pub fn is_empty(&self) -> bool {
        self.circuit.is_empty() && self.shown.is_empty()
    }

    /// 设置 `cell` 供背面比较器读取的只读强度（0 清除）。
    pub fn set_meter(&mut self, cell: Cell, level: u8) {
        if level == 0 {
            self.meters.remove(&cell);
        } else {
            self.meters.insert(cell);
        }
        self.circuit.set_meter(cell, level);
    }

    /// 整体同步本维度全部容器/雕像的只读比较器强度，自动清除已移除格子的读数。
    pub fn sync_meters(&mut self, readings: &[(Cell, u8)]) {
        let mut next: BTreeSet<Cell> = BTreeSet::new();
        for &(cell, level) in readings {
            if level > 0 {
                next.insert(cell);
                self.circuit.set_meter(cell, level);
            }
        }
        for stale in self.meters.difference(&next) {
            self.circuit.set_meter(*stale, 0);
        }
        self.meters = next;
    }

    /// `cell` 当前的比较器只读强度。
    pub fn meter(&self, cell: Cell) -> u8 {
        self.circuit.meter(cell)
    }

    /// `cell` 当前的信号强度，不是电路方块时为 0。
    pub fn level(&self, cell: Cell) -> u8 {
        self.circuit.level(cell)
    }

    /// 核心的读数，给性能统计用。
    pub fn stats(&self) -> mw_signal::Stats {
        self.circuit.stats()
    }

    /// 报告一格变成了什么，不是电路方块就给 `None`。按钮变成按下状态就从此刻开始计时。
    pub fn edit(&mut self, cell: Cell, piece: Option<Piece>) {
        if let Some(Piece::Switch(Switch::Button, on)) = piece {
            if on {
                // 从下一步起接通整 `BUTTON_STEPS` 步。
                let until = self.done.unwrap_or(0) + 1 + BUTTON_STEPS;
                self.buttons.entry(cell).or_insert(until);
            } else {
                self.buttons.remove(&cell);
            }
        }
        self.put(cell, piece);
    }

    /// 对账一个刚载入的立方体区域：`present` 是其中现有的电路方块，记录里多出来的一律拆掉。
    pub fn load_chunk(&mut self, min: Cell, side: i32, present: &[(Cell, Piece)]) {
        let now: BTreeSet<Cell> = present.iter().map(|p| p.0).collect();
        for cell in self.cells_in(min, side) {
            // 端口不是方块，由登记它的一方拆。
            if !now.contains(&cell) && !self.is_port(cell) {
                self.put(cell, None);
            }
        }
        for &(cell, piece) in present {
            self.put(cell, Some(piece));
        }
    }

    /// 一个立方体区域卸载了。
    pub fn unload_chunk(&mut self, min: Cell, side: i32) {
        for cell in self.cells_in(min, side) {
            if let Some(s) = self.shown.get_mut(&cell) {
                s.loaded = false;
            }
        }
    }

    /// 宿主漏看了变化，准备重新报告全部已载入的区块：先当作都没载入。
    pub fn unload_all(&mut self) {
        for s in self.shown.values_mut() {
            s.loaded = false;
        }
    }

    /// 这几格的外观没能写进世界，下次更新时再核对。
    pub fn recheck(&mut self, cells: impl IntoIterator<Item = Cell>) {
        for cell in cells {
            match self.shown.get(&cell).map(|s| s.piece) {
                Some(Piece::Door { upper, .. }) => {
                    // 门平时只在信号变化时动作，没写成的要另外记下。
                    self.retry.insert(lower_half(cell, upper));
                }
                Some(Piece::IronDoor { upper, .. }) => {
                    self.extra.iron_retry.insert(lower_half(cell, upper));
                }
                _ => {}
            }
            self.enqueue(cell);
        }
    }
}
