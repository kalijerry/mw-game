//! 一个维度的全部信号电路。
//!
//! 宿主的固定用法：[`Site::load_chunk`] 对账新载入的区块，[`Site::edit`] 报告之后的每次方块变化，
//! [`Site::advance`] 按游戏时间推进，再把 [`Output::writes`] 写回世界；写成后照常由 `edit` 报回来。
//! 区块卸载时调用 [`Site::unload_chunk`]，其中的电路照常运算，外观等重新载入时对上。
//!
//! 推进只发生在 [`STEP_MS`] 的整数倍时刻，与宿主多久调用一次无关。

use crate::piece::{Piece, Switch};
use mw_signal::{Cell, Change, Circuit};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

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
    pub(crate) shown: HashMap<Cell, Shown>,
    pub(crate) queue: VecDeque<Cell>,
    receivers: usize,
}

pub(crate) fn lower_half(cell: Cell, upper: bool) -> Cell {
    [cell[0], cell[1] - i32::from(upper), cell[2]]
}

impl Site {
    /// 空电路。
    pub fn new() -> Self {
        Self::default()
    }

    /// 没有任何电路方块。
    pub fn is_empty(&self) -> bool {
        self.circuit.is_empty() && self.shown.is_empty()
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
                let until = self.done.unwrap_or(0) + BUTTON_STEPS;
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
        for cell in self.circuit.cells_in(min, side) {
            if !now.contains(&cell) {
                self.put(cell, None);
            }
        }
        for &(cell, piece) in present {
            self.put(cell, Some(piece));
            self.enqueue(cell);
        }
    }

    /// 一个立方体区域卸载了。
    pub fn unload_chunk(&mut self, min: Cell, side: i32) {
        for cell in self.circuit.cells_in(min, side) {
            if let Some(s) = self.shown.get_mut(&cell) {
                s.loaded = false;
            }
        }
    }

    /// 这几格的外观没能写进世界，下次更新时再核对。
    pub fn recheck(&mut self, cells: impl IntoIterator<Item = Cell>) {
        for cell in cells {
            if let Some(Piece::Door { upper, .. }) = self.shown.get(&cell).map(|s| s.piece) {
                // 门按信号有无的变化动作，退回去才会再动一次。
                let lower = lower_half(cell, upper);
                if !self.doors.remove(&lower) {
                    self.doors.insert(lower);
                }
            }
            self.enqueue(cell);
        }
    }

    fn put(&mut self, cell: Cell, piece: Option<Piece>) {
        let receiver = |p: Option<Piece>| usize::from(matches!(p, Some(Piece::Receiver(_))));
        let kept = piece.filter(|p| !matches!(p, Piece::Wire(_)));
        let old = match kept {
            Some(piece) => {
                let old = self.shown.get(&cell).copied();
                // 设置和朝向没变就是同一件，外观记录接着用。
                let same = old.filter(|o| o.piece.part() == piece.part());
                let (busy, queued) = (same.is_some_and(|o| o.busy), old.is_some_and(|o| o.queued));
                let new = Shown {
                    piece,
                    busy,
                    queued,
                    loaded: true,
                };
                self.shown.insert(cell, new)
            }
            None => self.shown.remove(&cell),
        };
        let old = old.map(|o| o.piece);
        self.receivers = self.receivers + receiver(piece) - receiver(old);
        if matches!(old, Some(Piece::Switch(..))) && !matches!(piece, Some(Piece::Switch(..))) {
            self.buttons.remove(&cell);
            self.stood.remove(&cell);
        }
        if let (Some(Piece::Door { upper, .. }), None) = (old, kept) {
            self.doors.remove(&lower_half(cell, upper));
        }
        self.circuit.place(cell, piece.map(Piece::part));
        if let Some(Piece::Switch(..)) = piece {
            let fresh = !matches!(old, Some(Piece::Switch(..)));
            self.refresh_source(cell, fresh);
            // 按下或踩住的外观可能是上次存档留下的，核对一次。
            self.enqueue(cell);
        }
    }

    /// 让信号源的强度跟上它的状态。刚换上的件，`level` 读到的还是原来那件的强度，不能拿来比。
    fn refresh_source(&mut self, cell: Cell, fresh: bool) {
        let Some(level) = self.wanted(cell).and_then(Piece::source_level) else {
            return;
        };
        if level != self.circuit.level(cell) || fresh && level > 0 {
            self.circuit.set_source(cell, level);
        }
    }

    pub(crate) fn enqueue(&mut self, cell: Cell) {
        if let Some(s) = self.shown.get_mut(&cell) {
            if !std::mem::replace(&mut s.queued, true) {
                self.queue.push_back(cell);
            }
        }
    }

    /// 推进到游戏时间 `now_ms`。`feet` 是各个身体脚下所在的格子。
    /// 第一次调用只对准时间，不补算之前的步。
    pub fn advance(&mut self, now_ms: u64, feet: &[Cell]) -> Output {
        let target = now_ms / STEP_MS;
        let mut signals = Vec::new();
        // 一次推进很多步时，同一格只留最后的样子。
        let mut writes = BTreeMap::new();
        self.stand(feet);
        let mut done = self.done.unwrap_or(target);
        while done < target {
            if self.is_quiet() {
                done = target;
                break;
            }
            done += 1;
            self.release(done);
            let changes = self.circuit.step();
            if self.receivers > 0 {
                let shown = &self.shown;
                let receiver = |c: &&Change| {
                    let s = shown.get(&c.cell).filter(|s| s.loaded);
                    s.is_some_and(|s| matches!(s.piece, Piece::Receiver(_)))
                };
                signals.extend(changes.iter().filter(receiver));
            }
            if done % LOOK_STEPS == 0 {
                self.look(&mut writes);
            }
        }
        self.done = Some(done);
        Output {
            writes: writes.into_iter().collect(),
            signals,
        }
    }

    /// 再推进多少步都不会有变化。
    fn is_quiet(&self) -> bool {
        self.queue.is_empty()
            && self.buttons.is_empty()
            && !self.circuit.has_activity()
            && self.circuit.is_idle()
    }

    fn stand(&mut self, feet: &[Cell]) {
        if feet.is_empty() && self.stood.is_empty() {
            return;
        }
        let plate = |c: &Cell| {
            let piece = self.shown.get(c).map(|s| s.piece);
            matches!(piece, Some(Piece::Switch(Switch::Plate, _)))
        };
        let stood: BTreeSet<Cell> = feet.iter().copied().filter(plate).collect();
        let old = std::mem::replace(&mut self.stood, stood);
        let moved: Vec<Cell> = old.symmetric_difference(&self.stood).copied().collect();
        for cell in moved {
            self.refresh_source(cell, false);
            // 还没载入的压力板也要松开。
            if !self.stood.contains(&cell) {
                self.circuit.set_source(cell, 0);
            }
            self.enqueue(cell);
        }
    }

    fn release(&mut self, step: u64) {
        let due: Vec<Cell> = self
            .buttons
            .iter()
            .filter(|(_, &until)| until <= step)
            .map(|(&c, _)| c)
            .collect();
        for cell in due {
            self.buttons.remove(&cell);
            self.circuit.set_source(cell, 0);
            self.enqueue(cell);
        }
    }
}
