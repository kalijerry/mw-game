//! 任务书窗口各块的位置，以及节点图坐标到屏幕坐标的换算。

use super::layout::Kind;
use super::QuestScreen;
use crate::draw::Rect;
use crate::theme::PAD;

/// 图上一格的边长（缩放 1）。
pub(crate) const STEP: f32 = 56.0;
/// 节点边长（缩放 1）。
pub(crate) const NODE: f32 = 34.0;
pub(crate) const MIN_ZOOM: f32 = 0.4;
pub(crate) const MAX_ZOOM: f32 = 2.0;
/// 打开章节时自动缩小到的下限，再小图标就看不清了。
const FIT_ZOOM: f32 = 0.7;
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

    /// 这一章是否照任务里写的格子摆：手工摆过的章节，以及编辑的时候。
    pub(crate) fn by_hand(&self, quest: usize) -> bool {
        let chapter = self.model.chapter_of(quest);
        self.editor.on || chapter.is_some_and(|c| self.model.chapters[c].manual_layout)
    }

    /// 节点中心在图上的位置（缩放 1 时的像素）；拖着的时候跟着指针。
    pub(crate) fn spot(&self, quest: usize) -> (f32, f32) {
        match self.editor.moving {
            Some((i, pos)) if i == quest => at(pos),
            _ => match self.model.placed(quest) {
                Some((p, n)) if !self.by_hand(quest) => (p.pos[n].0 * STEP, p.pos[n].1 * STEP),
                _ => at(self.model.quests[quest].pos),
            },
        }
    }

    pub(crate) fn kind(&self, quest: usize) -> Kind {
        self.model
            .placed(quest)
            .map_or(Kind::Leaf, |(p, n)| p.kind[n])
    }

    /// 任务节点在屏幕上的方块。
    pub(crate) fn node(&self, layout: &Layout, quest: usize) -> Rect {
        let (x, y) = self.screen(layout, self.spot(quest));
        let scale = match self.kind(quest) {
            Kind::Core => 1.75,
            Kind::Hub => 1.35,
            Kind::Leaf => 1.05,
        };
        let s = NODE * scale * self.view.zoom;
        Rect::new(x - s / 2.0, y - s / 2.0, s, s)
    }

    /// 缩放到整章尽量看得全，再居中；实在放不下就对着中心节点。
    pub(super) fn fit(&mut self) {
        let layout = self.layout();
        // 编辑面板盖住画布右边，只对着露出来的那部分摆。
        let hidden = layout.detail.w;
        let canvas = layout.canvas;
        let chapter = self.view.chapter;
        let quests = self.model.views.get(chapter).map_or(&[][..], |v| &v.quests);
        let mut min = (f32::MAX, f32::MAX);
        let mut max = (f32::MIN, f32::MIN);
        let mut core = None;
        for &i in quests {
            let (x, y) = self.spot(i);
            min = (min.0.min(x), min.1.min(y));
            max = (max.0.max(x), max.1.max(y));
            if self.kind(i) == Kind::Core {
                core = Some((x, y));
            }
        }
        if min.0 > max.0 {
            self.view.pan = (0.0, 0.0);
            return;
        }
        let room = (canvas.w - hidden - 2.0 * STEP, canvas.h - 2.0 * STEP);
        let size = ((max.0 - min.0).max(1.0), (max.1 - min.1).max(1.0));
        let zoom = (room.0 / size.0)
            .min(room.1 / size.1)
            .min(if self.editor.on { 1.0 } else { 1.3 });
        self.view.zoom = zoom.max(FIT_ZOOM);
        let middle = ((min.0 + max.0) / 2.0, (min.1 + max.1) / 2.0);
        let (x, y) = match core {
            Some(core) if zoom < FIT_ZOOM => core,
            _ => middle,
        };
        self.view.pan = (x + hidden / 2.0 / self.view.zoom, y);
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
}
