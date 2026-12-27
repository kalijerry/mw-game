//! 任务书窗口各块的位置，以及节点图坐标到屏幕坐标的换算。

use super::QuestScreen;
use crate::draw::Rect;
use crate::theme::PAD;

/// 图上一格的边长（缩放 1）。
pub(crate) const STEP: f32 = 56.0;
/// 节点边长（缩放 1）。
pub(crate) const NODE: f32 = 34.0;
pub(crate) const MIN_ZOOM: f32 = 0.4;
pub(crate) const MAX_ZOOM: f32 = 2.0;
pub(crate) const HEADER: f32 = 30.0;
/// 章节栏一行的高度。
pub(crate) const ROW: f32 = 26.0;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Layout {
    pub(crate) window: Rect,
    pub(crate) search: Rect,
    pub(crate) claim_all: Rect,
    pub(crate) edit: Rect,
    pub(crate) close: Rect,
    /// 章节栏，搜索时放结果。
    pub(crate) side: Rect,
    pub(crate) canvas: Rect,
    /// 选中任务时盖在画布右侧。
    pub(crate) detail: Rect,
}

/// 节点图上的格子位置换成缩放 1 时的像素。
pub(crate) fn at(pos: [i16; 2]) -> (f32, f32) {
    (f32::from(pos[0]) * STEP, f32::from(pos[1]) * STEP)
}

impl QuestScreen {
    pub(crate) fn layout(&self) -> Layout {
        let (w, h) = self.size;
        let margin = if w < 700.0 { 4.0 } else { 20.0 };
        let window = Rect::new(margin, margin, w - 2.0 * margin, h - 2.0 * margin);
        let inner = window.inset(PAD);
        let side_w = (inner.w * 0.22).clamp(110.0, 190.0);
        let top = inner.y + HEADER;
        let side = Rect::new(inner.x, top, side_w, inner.bottom() - top);
        let canvas = Rect::new(
            side.right() + PAD,
            top,
            inner.right() - side.right() - PAD,
            side.h,
        );
        let close = Rect::new(inner.right() - 22.0, inner.y, 22.0, 22.0);
        let claim_all = Rect::new(close.x - 96.0, inner.y, 90.0, 22.0);
        let edit = Rect::new(claim_all.x - 56.0, inner.y, 50.0, 22.0);
        let search_w = (edit.x - canvas.x - 8.0).clamp(60.0, 220.0);
        let search = Rect::new(canvas.x, inner.y, search_w, 22.0);
        let detail_w = if self.view.selected.is_some() || self.editor.on {
            (canvas.w * 0.45).clamp(180.0, 280.0).min(canvas.w)
        } else {
            0.0
        };
        let detail = Rect::new(canvas.right() - detail_w, canvas.y, detail_w, canvas.h);
        Layout {
            window,
            search,
            claim_all,
            edit,
            close,
            side,
            canvas,
            detail,
        }
    }

    /// 图上像素到屏幕。
    pub(crate) fn screen(&self, layout: &Layout, p: (f32, f32)) -> (f32, f32) {
        let c = layout.canvas;
        (
            c.x + c.w / 2.0 + (p.0 - self.view.pan.0) * self.view.zoom,
            c.y + c.h / 2.0 + (p.1 - self.view.pan.1) * self.view.zoom,
        )
    }

    /// 节点现在画在哪一格：拖着的时候跟着指针。
    pub(crate) fn place_of(&self, quest: usize) -> [i16; 2] {
        match self.editor.moving {
            Some((i, pos)) if i == quest => pos,
            _ => self.model.quests[quest].pos,
        }
    }

    /// 任务节点在屏幕上的方块。
    pub(crate) fn node(&self, layout: &Layout, quest: usize) -> Rect {
        let (x, y) = self.screen(layout, at(self.place_of(quest)));
        let s = NODE * self.view.zoom;
        Rect::new(x - s / 2.0, y - s / 2.0, s, s)
    }

    /// 指针下面的节点。
    pub(crate) fn node_at(&self, layout: &Layout, p: (f32, f32)) -> Option<usize> {
        if !layout.canvas.contains(p.0, p.1) || layout.detail.contains(p.0, p.1) {
            return None;
        }
        let view = self.model.views.get(self.view.chapter)?;
        view.quests
            .iter()
            .rev()
            .copied()
            .find(|&i| !self.marks.quests[i].concealed && self.node(layout, i).contains(p.0, p.1))
    }

    /// 绕着屏幕上的一点缩放，那一点下面的图不动。
    pub(crate) fn zoom_at(&mut self, p: (f32, f32), steps: i32) {
        let canvas = self.layout().canvas;
        let old = self.view.zoom;
        let new = (old * 1.15f32.powi(steps)).clamp(MIN_ZOOM, MAX_ZOOM);
        let dx = p.0 - (canvas.x + canvas.w / 2.0);
        let dy = p.1 - (canvas.y + canvas.h / 2.0);
        self.view.pan.0 += dx / old - dx / new;
        self.view.pan.1 += dy / old - dy / new;
        self.view.zoom = new;
    }

    /// 章节栏里各行：`(章节下标, 行矩形, 这一行上面是否另起一组)`。只给看得见的。
    pub(crate) fn chapter_rows(&self, layout: &Layout) -> Vec<(usize, Rect, bool)> {
        let side = layout.side;
        let mut y = side.y - self.view.chapter_scroll;
        let mut group = None;
        let mut rows = Vec::new();
        for (i, c) in self.model.chapters.iter().enumerate() {
            let g = c.group.get(&self.lang);
            let head = !g.is_empty() && group != Some(g);
            group = Some(g);
            if head {
                y += ROW * 0.75;
            }
            if y + ROW > side.y && y < side.bottom() {
                rows.push((i, Rect::new(side.x, y, side.w, ROW - 2.0), head));
            }
            y += ROW;
        }
        rows
    }

    /// 章节栏内容比栏高出多少。
    pub(crate) fn chapter_overflow(&self) -> f32 {
        let mut h = 0.0;
        let mut group = None;
        for c in &self.model.chapters {
            let g = c.group.get(&self.lang);
            if !g.is_empty() && group != Some(g) {
                h += ROW * 0.75;
            }
            group = Some(g);
            h += ROW;
        }
        (h - self.layout().side.h).max(0.0)
    }
}
