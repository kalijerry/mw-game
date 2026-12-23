//! 世界管理面板的响应式布局几何（卡片行 + 窄屏 Compact 双行 3×2 操作钮防截断）。

use super::manage::{WorldManager, ROW_GAP};
use crate::draw::Rect;
use crate::theme::PAD;
use crate::tokens::Breakpoint;

impl WorldManager {
    pub(super) fn panel_rect(&self) -> Rect {
        let max_w = self.size.0.max(120.0);
        let max_h = self.size.1.max(200.0);
        let w = (self.size.0 - 20.0).clamp(240.0, 720.0).min(max_w);
        let h = (self.size.1 - 20.0).clamp(280.0, 490.0).min(max_h);
        Rect::new(
            ((self.size.0 - w) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    pub(super) fn breakpoint(&self) -> Breakpoint {
        Breakpoint::from_size(self.size.0, self.size.1)
    }

    /// 窄屏（`Compact` 或面板宽度 `< 540pt`）时底部 6 项操作折为 2 行 × 3 列，防止文字截断。
    pub(super) fn actions_wrapped(&self) -> bool {
        self.breakpoint() == Breakpoint::Compact || self.panel_rect().w < 540.0
    }

    pub(super) fn row_height(&self) -> f32 {
        if self.size.1 < 400.0 {
            34.0
        } else {
            42.0
        }
    }

    pub(super) fn visible_rows(&self) -> usize {
        let list = self.list_rect();
        let step = self.row_height() + ROW_GAP;
        ((list.h + ROW_GAP) / step).floor().clamp(2.0, 5.0) as usize
    }

    fn action_area_h(&self) -> f32 {
        if self.actions_wrapped() {
            66.0
        } else {
            32.0
        }
    }

    pub(super) fn list_rect(&self) -> Rect {
        let p = self.panel_rect();
        let top = p.y + 38.0;
        let bottom_reserve = 30.0 + self.action_area_h() + 44.0 + PAD;
        let h = (p.bottom() - bottom_reserve - top).max(74.0);
        Rect::new(p.x + PAD, top, (p.w - 2.0 * PAD).max(120.0), h)
    }

    fn bar_space(&self) -> f32 {
        if self.worlds.len() > self.visible_rows() {
            10.0
        } else {
            0.0
        }
    }

    pub(super) fn row_rect(&self, visible_idx: usize) -> Rect {
        let list = self.list_rect();
        let rh = self.row_height();
        Rect::new(
            list.x,
            list.y + visible_idx as f32 * (rh + ROW_GAP),
            (list.w - self.bar_space()).max(120.0),
            rh,
        )
    }

    pub(super) fn scroll_track(&self) -> Rect {
        let list = self.list_rect();
        Rect::new(list.right() - 6.0, list.y, 6.0, list.h.max(44.0))
    }

    pub(super) fn info_y(&self) -> f32 {
        self.list_rect().bottom() + 6.0
    }

    pub(super) fn backup_nav_rects(&self) -> (Rect, Rect) {
        let p = self.panel_rect();
        let y = self.info_y();
        let btn_w = ((p.w - 2.0 * PAD - 12.0) / 4.0).clamp(44.0, 62.0);
        let right = p.right() - PAD;
        (
            Rect::new(right - btn_w * 2.0 - 6.0, y, btn_w, 24.0),
            Rect::new(right - btn_w, y, btn_w, 24.0),
        )
    }

    pub(super) fn action_rects(&self) -> [Rect; 6] {
        let p = self.panel_rect();
        let y = self.info_y() + 30.0;
        let gap = 6.0;
        if self.actions_wrapped() {
            let w = ((p.w - 2.0 * PAD - gap * 2.0) / 3.0).max(56.0);
            let h = 30.0;
            std::array::from_fn(|i| {
                let col = (i % 3) as f32;
                let row = (i / 3) as f32;
                Rect::new(p.x + PAD + col * (w + gap), y + row * (h + 6.0), w, h)
            })
        } else {
            let w = ((p.w - 2.0 * PAD - gap * 5.0) / 6.0).max(56.0);
            std::array::from_fn(|i| Rect::new(p.x + PAD + i as f32 * (w + gap), y, w, 30.0))
        }
    }

    pub(super) fn footer_rects(&self) -> (Rect, Rect, Rect) {
        let p = self.panel_rect();
        let y = p.bottom() - PAD - 30.0;
        let back_w = 92.0f32.min((p.w - 2.0 * PAD) * 0.4);
        let cancel_w = 84.0f32.min((p.w - 2.0 * PAD) * 0.35);
        let confirm_w = 104.0f32.min((p.w - 2.0 * PAD - cancel_w - 6.0).max(54.0));
        let back = Rect::new(p.right() - PAD - back_w, y, back_w, 30.0);
        let cancel = Rect::new(p.right() - PAD - cancel_w, y, cancel_w, 30.0);
        let confirm = Rect::new(cancel.x - confirm_w - 6.0, y, confirm_w, 30.0);
        (back, confirm, cancel)
    }

    pub(super) fn ensure_visible(&mut self) {
        let vis = self.visible_rows();
        if self.selected < self.scroll {
            self.scroll = self.selected;
        } else if self.selected >= self.scroll + vis {
            self.scroll = self.selected + 1 - vis;
        }
    }

    /// “打开存档文件夹”按钮，在“返回”左边。
    pub(super) fn folder_rect(&self) -> Rect {
        let p = self.panel_rect();
        let (back, ..) = self.footer_rects();
        let room = (back.x - (p.x + PAD) - 6.0).max(60.0);
        let w = 148.0f32.min(room);
        Rect::new(back.x - w - 6.0, back.y, w, back.h)
    }

    /// 重命名弹窗的居中卡片与内部按钮几何。
    pub(super) fn rename_modal_rects(&self) -> (Rect, Rect, Rect, Rect) {
        let w = (self.size.0 - 32.0).clamp(240.0, 420.0);
        let h = 148.0;
        let card = Rect::new(
            ((self.size.0 - w) * 0.5).floor().max(8.0),
            ((self.size.1 - h) * 0.5).floor().max(8.0),
            w,
            h,
        );
        let field = Rect::new(card.x + 16.0, card.y + 48.0, card.w - 32.0, 30.0);
        let bw = ((card.w - 40.0) * 0.5).clamp(72.0, 124.0);
        let by = card.bottom() - 42.0;
        let cancel = Rect::new(card.x + 16.0, by, bw, 30.0);
        let confirm = Rect::new(card.right() - 16.0 - bw, by, bw, 30.0);
        (card, field, cancel, confirm)
    }
}
