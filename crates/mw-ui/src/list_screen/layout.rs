//! 物品名单页的几何布局辅助方法。

use super::{ListScreen, COLS, LABEL_W, ROW_H, RULE_W};
use crate::console_picker::SEARCH_H;
use crate::draw::Rect;
use crate::theme::{PAD, SLOT_GAP, SLOT_SIZE};
use crate::widgets::{grid_rects, grid_width};

impl ListScreen {
    pub(super) fn compute_rect(&mut self) {
        let cand_rows = self.vis_cand_rows();
        let step = SLOT_SIZE + SLOT_GAP;
        let w = (grid_width(COLS).max(LABEL_W + self.cap as f32 * step + RULE_W) + 2.0 * PAD)
            .min((self.size.0 - 12.0).max(280.0));
        let h = (28.0
            + self.rows.len() as f32 * ROW_H
            + 20.0
            + SEARCH_H
            + 6.0
            + cand_rows as f32 * step
            + 12.0
            + 30.0
            + PAD)
            .min((self.size.1 - 12.0).max(220.0));
        self.rect = Rect::new(
            ((self.size.0 - w) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        );
    }

    pub(super) fn vis_cand_rows(&self) -> usize {
        self.candidates.len().div_ceil(COLS).clamp(1, 4)
    }

    pub(super) fn row_y(&self, row: usize) -> f32 {
        self.rect.y + 28.0 + row as f32 * ROW_H
    }

    pub(super) fn search_bar(&self) -> Rect {
        Rect::new(
            self.rect.x + PAD,
            self.row_y(self.rows.len()) + 18.0,
            (self.rect.w - 2.0 * PAD).max(60.0),
            SEARCH_H,
        )
    }

    pub(super) fn chips(&self, row: usize) -> Vec<Rect> {
        let step = SLOT_SIZE + SLOT_GAP;
        (0..self.rows[row].items.len())
            .map(|i| {
                Rect::new(
                    self.rect.x + PAD + LABEL_W + i as f32 * step,
                    self.row_y(row),
                    SLOT_SIZE,
                    SLOT_SIZE,
                )
            })
            .collect()
    }

    pub(super) fn row_label(&self, row: usize) -> Rect {
        Rect::new(self.rect.x + PAD, self.row_y(row), LABEL_W - 4.0, SLOT_SIZE)
    }

    pub(super) fn rule_button(&self, row: usize) -> Rect {
        Rect::new(
            self.rect.right() - PAD - RULE_W + 4.0,
            self.row_y(row),
            RULE_W - 4.0,
            SLOT_SIZE,
        )
    }

    /// 有规则的行里，名单位置显示的那一条摘要。
    pub(super) fn summary(&self, row: usize) -> Rect {
        let x = self.rect.x + PAD + LABEL_W;
        Rect::new(
            x,
            self.row_y(row),
            self.rule_button(row).x - 4.0 - x,
            SLOT_SIZE,
        )
    }

    pub(super) fn candidate_cells(&self, count: usize) -> Vec<Rect> {
        let y = self.search_bar().bottom() + 6.0;
        let vis = self.vis_cand_rows();
        let mut cells = grid_rects(self.rect.x + PAD, y, COLS, vis);
        cells.truncate(count.min(COLS * vis));
        cells
    }

    pub(super) fn buttons(&self) -> (Rect, Rect) {
        let y = self.rect.bottom() - PAD - 26.0;
        let half = (self.rect.w - 3.0 * PAD) / 2.0;
        (
            Rect::new(self.rect.x + PAD, y, half, 26.0),
            Rect::new(self.rect.x + 2.0 * PAD + half, y, half, 26.0),
        )
    }
}
