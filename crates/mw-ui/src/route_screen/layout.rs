//! 调度节点页与手持请求器几何布局计算（自适应窄屏与模糊物品选择器）。

use super::{RouteScreen, COLS, ROW_H};
use crate::console_picker::SEARCH_H;
use crate::draw::Rect;
use crate::theme::{PAD, SLOT_GAP, SLOT_SIZE};
use crate::widgets::{grid_rects, grid_width};

impl RouteScreen {
    pub(super) fn vis_cand_rows(&self) -> usize {
        self.candidates.len().div_ceil(COLS).clamp(1, 3)
    }

    pub(super) fn compute_rect(&mut self) {
        let cand_rows = self.vis_cand_rows();
        let w = (grid_width(COLS).max(360.0) + 2.0 * PAD).min((self.size.0 - 12.0).max(300.0));
        let extra_search = if self.order.is_some() {
            0.0
        } else {
            SEARCH_H + 6.0
        };
        let h = (30.0
            + (self.slots + 2) as f32 * ROW_H
            + 30.0
            + extra_search
            + cand_rows as f32 * (SLOT_SIZE + SLOT_GAP)
            + 62.0
            + 30.0
            + PAD)
            .min((self.size.1 - 12.0).max(200.0));
        self.rect = Rect::new(
            ((self.size.0 - w) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        );
    }

    pub(super) fn mod_row(&self, i: usize) -> Rect {
        Rect::new(
            self.rect.x + PAD,
            self.rect.y + 28.0 + i as f32 * ROW_H,
            self.rect.w - 2.0 * PAD - 22.0,
            ROW_H - 2.0,
        )
    }

    pub(super) fn del_btn(&self, i: usize) -> Rect {
        let r = self.mod_row(i);
        Rect::new(r.right() + 4.0, r.y, 18.0, r.h)
    }

    pub(super) fn param_y(&self) -> f32 {
        self.rect.y + 34.0 + (self.slots + 2) as f32 * ROW_H
    }

    pub(super) fn step_btns(&self) -> Vec<Rect> {
        let y = self.param_y();
        (0..4)
            .map(|i| Rect::new(self.rect.x + PAD + 150.0 + i as f32 * 44.0, y, 40.0, 20.0))
            .collect()
    }

    pub(super) fn search_bar(&self) -> Rect {
        Rect::new(
            self.rect.x + PAD,
            self.param_y() + 24.0,
            (self.rect.w - 2.0 * PAD).max(60.0),
            SEARCH_H,
        )
    }

    pub(super) fn cand_top(&self) -> f32 {
        if self.order.is_some() {
            self.param_y() + 26.0
        } else {
            self.search_bar().bottom() + 4.0
        }
    }

    pub(super) fn cand_cells_for(&self, count: usize) -> Vec<Rect> {
        let vis = self.vis_cand_rows();
        let mut cells = grid_rects(self.rect.x + PAD, self.cand_top(), COLS, vis);
        cells.truncate(count.min(COLS * vis));
        cells
    }

    #[cfg(test)]
    pub(super) fn cand_cells(&self) -> Vec<Rect> {
        self.cand_cells_for(self.candidates.len())
    }

    pub(super) fn add_btns(&self) -> Vec<Rect> {
        let rows = self.vis_cand_rows() as f32;
        let y = self.cand_top() + 4.0 + rows * (SLOT_SIZE + SLOT_GAP);
        let w = (self.rect.w - 2.0 * PAD - 6.0 * 3.0) / 7.0;
        (0..7)
            .map(|i| Rect::new(self.rect.x + PAD + i as f32 * (w + 3.0), y, w, 22.0))
            .collect()
    }

    pub(super) fn kit_btns(&self) -> (Rect, Rect) {
        let y = self.add_btns()[0].bottom() + 4.0;
        (
            Rect::new(self.rect.x + PAD + 90.0, y, 22.0, 20.0),
            Rect::new(self.rect.x + PAD + 150.0, y, 22.0, 20.0),
        )
    }

    pub(super) fn bottom_btns(&self) -> (Rect, Rect) {
        let y = self.rect.bottom() - PAD - 26.0;
        let half = (self.rect.w - 3.0 * PAD) / 2.0;
        (
            Rect::new(self.rect.x + PAD, y, half, 26.0),
            Rect::new(self.rect.x + 2.0 * PAD + half, y, half, 26.0),
        )
    }
}
