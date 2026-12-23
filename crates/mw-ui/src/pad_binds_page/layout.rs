//! 手柄改键页的响应式布局几何（宽屏左列表右示意图，窄屏自动收起示意图）。

use crate::draw::Rect;
use crate::theme::PAD;
use crate::tokens::Breakpoint;

pub(super) const ROW_H: f32 = 28.0;
pub(super) const ROW_GAP: f32 = 4.0;
const HEAD_H: f32 = 34.0;
const SEG_H: f32 = 26.0;
const FOOT_H: f32 = 32.0;
const NOTE_H: f32 = 18.0;
/// 宽于此宽度时在右侧展示标准化矢量手柄示意图。
const DIAGRAM_MIN_WIDTH: f32 = 680.0;

/// 手柄改键页布局几何。
pub(super) struct PadGeo {
    pub(super) breakpoint: Breakpoint,
    pub(super) panel: Rect,
    pub(super) segmented: Rect,
    pub(super) list: Rect,
    pub(super) diagram: Option<Rect>,
    pub(super) reset_btn: Rect,
    pub(super) back_btn: Rect,
    pub(super) note_y: f32,
}

impl PadGeo {
    /// 按当前视口尺寸计算布局矩形。
    pub(super) fn compute(size: (f32, f32)) -> Self {
        let bp = Breakpoint::from_size(size.0, size.1);
        let show_diagram = bp != Breakpoint::Compact && size.0 >= DIAGRAM_MIN_WIDTH;
        let max_w = if show_diagram { 760.0 } else { 420.0 };
        let w = (size.0 - 20.0).clamp(240.0, max_w).min(size.0.max(120.0));
        let h = (size.1 - 20.0).clamp(240.0, 480.0).min(size.1.max(200.0));
        let panel = Rect::new(
            ((size.0 - w) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        );
        let top = panel.y + HEAD_H;
        let note_y = panel.bottom() - NOTE_H - 4.0;
        let foot_y = note_y - FOOT_H - 6.0;
        let body_h = (foot_y - top - SEG_H - 12.0).max(60.0);

        let (left_w, diagram) = if show_diagram {
            let lw = ((panel.w - 2.0 * PAD - 12.0) * 0.50).floor();
            let dx = panel.x + PAD + lw + 12.0;
            let dw = (panel.right() - PAD - dx).max(120.0);
            (lw, Some(Rect::new(dx, top, dw, foot_y - top - 8.0)))
        } else {
            ((panel.w - 2.0 * PAD).max(160.0), None)
        };

        let segmented = Rect::new(panel.x + PAD, top, left_w, SEG_H);
        let list = Rect::new(panel.x + PAD, segmented.bottom() + 8.0, left_w, body_h);

        let btn_w = ((panel.w - 2.0 * PAD - 8.0) * 0.5).clamp(72.0, 140.0);
        let back_btn = Rect::new(panel.right() - PAD - btn_w, foot_y, btn_w, FOOT_H);
        let reset_btn = Rect::new(back_btn.x - 8.0 - btn_w, foot_y, btn_w, FOOT_H);

        Self {
            breakpoint: bp,
            panel,
            segmented,
            list,
            diagram,
            reset_btn,
            back_btn,
            note_y,
        }
    }

    /// 返回列表中第 `row` 行的矩形（应用滚动偏移后）。
    pub(super) fn row_rect(&self, row: usize, scroll_px: f32) -> Rect {
        Rect::new(
            self.list.x,
            self.list.y + row as f32 * (ROW_H + ROW_GAP) - scroll_px,
            (self.list.w - 8.0).max(100.0),
            ROW_H,
        )
    }
}
