//! 六向侦测器感知与发射器/投掷器轮询游标状态。
//!
//! 侦测器在电路核心里占用一个单向输出 [`mw_signal::Part::Port`]（仅背面输出），
//! 其正面格的方块变化由宿主经 [`Site::notify_block`] 注入；面对另一台侦测器时，
//! 逻辑脉冲位（`OBS_PULSE_BIT`）直接参与比较，确保对向侦测器组成稳定脉冲时钟而不受
//! 外观节流（`LOOK_STEPS`）影响。

use crate::piece::Piece;
use crate::site::Site;
use mw_signal::{
    facing6_to_face, offset_cell, opposite_face, Cell, Circuit, DispenserState, ObserverState,
};
use std::collections::{BTreeMap, BTreeSet};

mod codec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ObserverEntry {
    front: u8,
    state: ObserverState,
    pulsing: bool,
    front_pulsing: bool,
    initialized: bool,
}

impl ObserverEntry {
    pub(super) fn front_cell(self, origin: Cell) -> Option<Cell> {
        let face = facing6_to_face(self.front)?;
        offset_cell(origin, face)
    }

    fn back_face(self) -> Option<usize> {
        let face = facing6_to_face(self.front)?;
        opposite_face(face)
    }
}

/// 一个维度里全部六向侦测器的状态与发射器/投掷器的轮询游标。
#[derive(Clone, Debug, Default)]
pub(crate) struct Observers {
    entries: BTreeMap<Cell, ObserverEntry>,
    watched: BTreeMap<Cell, BTreeSet<Cell>>,
    pending: BTreeMap<Cell, u32>,
    emitters: BTreeMap<Cell, DispenserState>,
}

impl Observers {
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty() && self.emitters.is_empty() && self.pending.is_empty()
    }

    pub(crate) fn contains(&self, cell: Cell) -> bool {
        self.entries.contains_key(&cell)
    }

    pub(crate) fn is_pulsing(&self, cell: Cell) -> bool {
        self.entries.get(&cell).is_some_and(|e| e.pulsing)
    }

    pub(crate) fn watches(&self, cell: Cell) -> bool {
        self.watched.contains_key(&cell)
    }

    pub(crate) fn is_quiet(&self) -> bool {
        self.pending.is_empty() && !self.entries.values().any(|e| e.pulsing || e.front_pulsing)
    }

    fn watch(&mut self, obs_cell: Cell, front_cell: Cell) {
        self.watched.entry(front_cell).or_default().insert(obs_cell);
    }

    fn unwatch(&mut self, obs_cell: Cell, front_cell: Cell) {
        if let Some(set) = self.watched.get_mut(&front_cell) {
            set.remove(&obs_cell);
            if set.is_empty() {
                self.watched.remove(&front_cell);
            }
        }
    }

    /// 根据方块的放置或拆除维护侦测器与游标记录。返回是否为新摆入或转向的侦测器。
    pub(crate) fn seat(&mut self, cell: Cell, piece: Option<Piece>, old: Option<Piece>) -> bool {
        if !matches!(piece, Some(Piece::Receiver(_))) {
            self.emitters.remove(&cell);
        }
        match piece {
            Some(Piece::Observer { front, .. }) => {
                if let (Some(Piece::Observer { front: old_f, .. }), Some(_)) =
                    (old, self.entries.get(&cell))
                {
                    if old_f == front {
                        return false;
                    }
                }
                if let Some(prev) = self.entries.remove(&cell) {
                    if let Some(old_front) = prev.front_cell(cell) {
                        self.unwatch(cell, old_front);
                    }
                }
                let entry = ObserverEntry {
                    front,
                    state: ObserverState::new(0),
                    pulsing: false,
                    front_pulsing: false,
                    initialized: false,
                };
                if let Some(front_cell) = entry.front_cell(cell) {
                    self.watch(cell, front_cell);
                }
                self.entries.insert(cell, entry);
                true
            }
            _ => {
                if let Some(prev) = self.entries.remove(&cell) {
                    if let Some(old_front) = prev.front_cell(cell) {
                        self.unwatch(cell, old_front);
                    }
                }
                false
            }
        }
    }

    pub(crate) fn init_front(&mut self, cell: Cell, block_id: u32) {
        if let Some(entry) = self.entries.get_mut(&cell) {
            if !entry.initialized {
                entry.state = ObserverState::new(block_id);
                entry.initialized = true;
            }
        }
    }

    pub(crate) fn notify_block(&mut self, cell: Cell, block_id: u32) {
        if self.watched.contains_key(&cell) {
            self.pending.insert(cell, block_id);
        }
    }

    /// 按两阶段（先全部提起再写入落点）搬移发射器/投掷器轮询游标，支持同刻链式接力与互换。
    pub(crate) fn relocate_emitters(&mut self, moves: &[(Cell, Cell)]) {
        if moves.is_empty() || self.emitters.is_empty() {
            return;
        }
        let mut lifted = Vec::new();
        for &(from, to) in moves {
            if let Some(state) = self.emitters.remove(&from) {
                lifted.push((to, state));
            }
        }
        for (to, state) in lifted {
            self.emitters.insert(to, state);
        }
    }

    /// 推进一步全部侦测器并返回脉冲外观发生翻转的坐标清单。
    pub(crate) fn tick(&mut self, circuit: &mut Circuit) -> Vec<Cell> {
        if self.entries.is_empty() {
            self.pending.clear();
            return Vec::new();
        }
        let pending = std::mem::take(&mut self.pending);
        let prev_pulsing: BTreeMap<Cell, bool> =
            self.entries.iter().map(|(&c, e)| (c, e.pulsing)).collect();
        let mut flipped = Vec::new();
        for (&cell, entry) in &mut self.entries {
            let Some(front_cell) = entry.front_cell(cell) else {
                continue;
            };
            let Some(back_face) = entry.back_face() else {
                continue;
            };
            let raw_pending = pending.get(&front_cell).copied();
            if !entry.initialized {
                let init = raw_pending.unwrap_or(0);
                entry.state = ObserverState::new(init);
                entry.initialized = true;
                entry.front_pulsing = prev_pulsing.get(&front_cell).copied().unwrap_or(false);
                continue;
            }
            let base = raw_pending.unwrap_or(entry.state.last_block());
            let now_front_pulsing = prev_pulsing.get(&front_cell).copied().unwrap_or(false);
            let front_rose = now_front_pulsing && !entry.front_pulsing;
            entry.front_pulsing = now_front_pulsing;
            let mut level = entry.state.observe(base);
            if front_rose {
                level = mw_signal::MAX_LEVEL;
            }
            let now_pulsing = level > 0;
            if now_pulsing != entry.pulsing {
                entry.pulsing = now_pulsing;
                flipped.push(cell);
            }
            circuit.set_port(cell, back_face as u8, level);
        }
        flipped
    }
}

impl Site {
    /// 目标格是否正被任一已登记的六向侦测器监听。
    pub fn watches_cell(&self, cell: Cell) -> bool {
        self.observers.watches(cell)
    }

    /// 通知电路：世界上某格的方块编号发生变化（仅在被侦测器监听时记录）。
    pub fn notify_block(&mut self, cell: Cell, block_id: u32) {
        self.observers.notify_block(cell, block_id);
    }

    /// 在侦测器初置或区块加载后登记正面格初始方块编号，避免首拍误触发脉冲。
    pub fn init_observer_front(&mut self, cell: Cell, block_id: u32) {
        self.observers.init_front(cell, block_id);
    }

    /// 返回指定侦测器监听的正面 64 位坐标。
    pub fn observer_front(&self, cell: Cell) -> Option<Cell> {
        self.observers.entries.get(&cell)?.front_cell(cell)
    }

    /// 返回当前已记录的发射器/投掷器轮询游标起始槽位。
    pub fn emitter_next_slot(&self, cell: Cell) -> usize {
        self.observers
            .emitters
            .get(&cell)
            .map_or(0, DispenserState::next_slot)
    }

    /// 按当前游标预览下一个非空槽位，不推进游标；槽位全空时返回 `None`。
    pub fn peek_emitter_slot(&self, cell: Cell, slot_counts: &[u32]) -> Option<usize> {
        let mut state = DispenserState::with_next_slot(self.emitter_next_slot(cell));
        state.select_next(slot_counts)
    }

    /// 设置发射器/投掷器的轮询游标起始槽位。
    pub fn set_emitter_next_slot(&mut self, cell: Cell, next_slot: usize) {
        self.observers
            .emitters
            .insert(cell, DispenserState::with_next_slot(next_slot));
    }

    /// 在活塞搬移方块提交后同步搬移发射器/投掷器轮询游标（先取后放，互换不丢）。
    pub fn relocate_emitters(&mut self, moves: &[(Cell, Cell)]) {
        self.observers.relocate_emitters(moves);
    }
}
