//! 自己会变的开关：压力板跟着身体，按钮到时弹起。

use crate::piece::{Piece, Switch};
use crate::sensor::Sensor;
use crate::site::{Site, BUTTON_STEPS};
use mw_signal::Cell;
use std::collections::BTreeSet;

impl Site {
    /// 换成这一刻踩着的压力板。
    pub(crate) fn stand(&mut self, feet: &[Cell]) {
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

    /// `cell` 上的靶块被射中：接通和按钮一样长的时间，返回这块靶累计中了几次。
    /// 那一格不是靶块时返回 `None`。次数不存档。
    pub fn strike(&mut self, cell: Cell) -> Option<u32> {
        let shown = self.shown.get(&cell)?;
        if shown.piece != Piece::Sensor(Sensor::Target) {
            return None;
        }
        let until = self.done.unwrap_or(0) + 1 + BUTTON_STEPS;
        self.buttons.insert(cell, until);
        self.refresh_source(cell, false);
        self.enqueue(cell);
        let hits = self.hits.entry(cell).or_insert(0);
        *hits = hits.saturating_add(1);
        Some(*hits)
    }

    /// 弹起到时的按钮和靶块。
    pub(crate) fn release(&mut self, step: u64) {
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

    /// 让信号源的强度跟上它的状态。刚换上的件，`level` 读到的还是原来那件的强度，不能拿来比。
    pub(crate) fn refresh_source(&mut self, cell: Cell, fresh: bool) {
        let step = self.done.unwrap_or(0);
        let level = self
            .sensor_level(cell, step)
            .or_else(|| self.wanted(cell).and_then(Piece::source_level));
        let Some(level) = level else {
            return;
        };
        if level != self.circuit.level(cell) || fresh && level > 0 {
            self.circuit.set_source(cell, level);
        }
    }
}
