//! 世界管理面板的响应式布局，供绘制、滚动和点击共用。

use super::manage::{WorldManager, ROW_GAP};
use crate::draw::Rect;
use crate::theme::PAD;
use crate::tokens::Breakpoint;

const COLUMN_GAP: f32 = 14.0;

impl WorldManager {
    pub(super) fn panel_rect(&self) -> Rect {
        let max_w = self.size.0.max(120.0);
        let max_h = self.size.1.max(200.0);
        let width_limit = if self.uses_columns() { 880.0 } else { 720.0 };
        let w = (self.size.0 - 20.0).clamp(240.0, width_limit).min(max_w);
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

    pub(super) fn uses_columns(&self) -> bool {
        self.glass && self.breakpoint() != Breakpoint::Compact
    }

    pub(super) fn action_columns(&self) -> usize {
        if self.uses_columns() {
            2
        } else if self.breakpoint() == Breakpoint::Compact || self.panel_rect().w < 540.0 {
            4
        } else {
            7
        }
    }

    pub(super) fn detail_rect(&self) -> Rect {
        let p = self.panel_rect();
        let w = ((p.w - 2.0 * PAD - COLUMN_GAP) * 0.5).floor();
        let top = p.y + 38.0;
        Rect::new(p.right() - PAD - w, top, w, p.bottom() - 50.0 - top)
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
        let rows = ((list.h + ROW_GAP) / step).floor();
        if self.uses_columns() {
            rows as usize
        } else {
            rows.clamp(2.0, 5.0) as usize
        }
    }

    fn action_area_h(&self) -> f32 {
        if self.action_columns() == 4 {
            66.0
        } else {
            32.0
        }
    }

    pub(super) fn list_rect(&self) -> Rect {
        let p = self.panel_rect();
        let top = p.y + 38.0;
        if self.uses_columns() {
            let detail = self.detail_rect();
            return Rect::new(
                p.x + PAD,
                top,
                detail.x - COLUMN_GAP - p.x - PAD,
                detail.h,
            );
        }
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
        if self.uses_columns() {
            self.detail_rect().y + 110.0
        } else {
            self.list_rect().bottom() + 6.0
        }
    }

    pub(super) fn backup_nav_rects(&self) -> (Rect, Rect) {
        let p = self.panel_rect();
        let y = self.info_y();
        let btn_w = ((p.w - 2.0 * PAD - 12.0) / 4.0).clamp(44.0, 62.0);
        let right = if self.uses_columns() {
            self.detail_rect().right() - PAD
        } else {
            p.right() - PAD
        };
        (
            Rect::new(right - btn_w * 2.0 - 6.0, y, btn_w, 24.0),
            Rect::new(right - btn_w, y, btn_w, 24.0),
        )
    }

    pub(super) fn action_rects(&self) -> [Rect; 7] {
        let p = self.panel_rect();
        let y = self.info_y() + 30.0;
        let gap = 6.0;
        let cols = self.action_columns();
        if self.uses_columns() {
            let detail = self.detail_rect().inset(PAD);
            let w = (detail.w - gap) * 0.5;
            let y = y + 6.0;
            std::array::from_fn(|i| {
                let col = (i % cols) as f32;
                let row = (i / cols) as f32;
                Rect::new(detail.x + col * (w + gap), y + row * (30.0 + gap), w, 30.0)
            })
        } else if cols == 4 {
            let w = ((p.w - 2.0 * PAD - gap * 3.0) / 4.0).max(52.0);
            let h = 30.0;
            std::array::from_fn(|i| {
                let col = (i % 4) as f32;
                let row = (i / 4) as f32;
                Rect::new(p.x + PAD + col * (w + gap), y + row * (h + 6.0), w, h)
            })
        } else {
            let w = ((p.w - 2.0 * PAD - gap * 6.0) / 7.0).max(56.0);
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
        if self.glass {
            self.scroll = self.scroll.min(self.worlds.len().saturating_sub(vis));
        }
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
