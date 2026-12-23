//! 设置表单页几何布局计算（自适应窄屏与模糊物品选择器）。

use super::{FormField, FormScreen, COLS, LABEL_W, ROW_H, STEP_W, VALUE_W};
use crate::console_picker::SEARCH_H;
use crate::draw::Rect;
use crate::theme::{PAD, SLOT_GAP, SLOT_SIZE};
use crate::widgets::{grid_rects, grid_width};

impl FormScreen {
    pub(super) fn compute_rect(&mut self) {
        let w = (grid_width(COLS) + LABEL_W + 2.0 * PAD).min((self.size.0 - 12.0).max(300.0));
        let mut h = 30.0 + self.fields.len() as f32 * ROW_H + 8.0 + 30.0 + PAD;
        if self.has_items() {
            let rows = self.vis_cand_rows();
            h += 20.0 + SEARCH_H + 6.0 + rows as f32 * (SLOT_SIZE + SLOT_GAP);
        }
        h = h.min((self.size.1 - 12.0).max(160.0));
        self.rect = Rect::new(
            ((self.size.0 - w) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        );
    }

    pub(super) fn has_items(&self) -> bool {
        self.fields
            .iter()
            .any(|f| matches!(f, FormField::Items { .. }))
    }

    pub(super) fn vis_cand_rows(&self) -> usize {
        self.candidates.len().div_ceil(COLS).clamp(1, 4)
    }

    pub(super) fn row_y(&self, row: usize) -> f32 {
        self.rect.y + 30.0 + row as f32 * ROW_H
    }

    pub(super) fn label_rect(&self, row: usize) -> Rect {
        Rect::new(self.rect.x + PAD, self.row_y(row), LABEL_W - 4.0, SLOT_SIZE)
    }

    pub(super) fn value_x(&self) -> f32 {
        self.rect.x + PAD + LABEL_W
    }

    pub(super) fn choice_rect(&self, row: usize) -> Rect {
        let w = (self.rect.right() - PAD - self.value_x()).clamp(140.0, 210.0);
        Rect::new(self.value_x(), self.row_y(row) + 4.0, w, 28.0)
    }

    /// 数值行的四个按钮，中间两个按钮之间留给等宽数字。
    pub(super) fn step_rects(&self, row: usize) -> [Rect; 4] {
        std::array::from_fn(|i| {
            let gap = if i >= 2 { VALUE_W } else { 0.0 };
            let x = self.value_x() + i as f32 * (STEP_W + 2.0) + gap;
            Rect::new(x, self.row_y(row) + 4.0, STEP_W, 28.0)
        })
    }

    pub(super) fn chips(&self, row: usize, n: usize) -> Vec<Rect> {
        let step = SLOT_SIZE + SLOT_GAP;
        (0..n)
            .map(|i| {
                Rect::new(
                    self.value_x() + i as f32 * step,
                    self.row_y(row),
                    SLOT_SIZE,
                    SLOT_SIZE,
                )
            })
            .collect()
    }

    pub(super) fn search_bar(&self) -> Rect {
        Rect::new(
            self.rect.x + PAD,
            self.row_y(self.fields.len()) + 18.0,
            (self.rect.w - 2.0 * PAD).max(60.0),
            SEARCH_H,
        )
    }

    pub(super) fn candidate_cells(&self, count: usize) -> Vec<Rect> {
        if !self.has_items() {
            return Vec::new();
        }
        let y = self.search_bar().bottom() + 6.0;
        let vis = self.vis_cand_rows();
        let mut cells = grid_rects(self.rect.x + PAD, y, COLS, vis);
        cells.truncate(count.min(COLS * vis));
        cells
    }

    /// 应用、取下（可选）、取消。
    pub(super) fn buttons(&self) -> (Rect, Option<Rect>, Rect) {
        let y = self.rect.bottom() - PAD - 26.0;
        let n = if self.removable { 3.0 } else { 2.0 };
        let w = (self.rect.w - (n + 1.0) * PAD) / n;
        let at = |i: f32| Rect::new(self.rect.x + PAD + i * (w + PAD), y, w, 26.0);
        (at(0.0), self.removable.then(|| at(1.0)), at(n - 1.0))
    }
}
