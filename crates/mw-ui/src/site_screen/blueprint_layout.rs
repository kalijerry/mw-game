//! 分层蓝图视窗的几何布局计算（双栏与 `Compact` 窄屏页签）。

use super::model::BlueprintView;
use super::{SiteScreen, BTN_H, GAP};
use crate::draw::Rect;
use crate::theme::PAD;
use crate::tokens::Breakpoint;

pub(super) const MAT_ROW_H: f32 = 24.0;
const HEADER_H: f32 = 34.0;
/// 按钮窄过这个宽度字就截没了，改成换行。
const MIN_BTN_W: f32 = 96.0;

/// 一行排几个按钮。
fn per_row(inner_w: f32, buttons: usize) -> usize {
    let fit = ((inner_w + GAP) / (MIN_BTN_W + GAP)) as usize;
    fit.clamp(1, buttons.max(1))
}

pub(super) fn panel_rect(size: (f32, f32), v: &BlueprintView, _buttons: usize) -> Rect {
    let compact = Breakpoint::from_size(size.0, size.1) == Breakpoint::Compact;
    let max_w = if compact {
        620.0
    } else if v.layers.is_empty() {
        520.0
    } else {
        720.0
    };
    let w = (size.0 - 16.0).clamp(300.0, max_w);
    let h = (size.1 - 14.0).clamp(240.0, if compact { 352.0 } else { 490.0 });
    Rect::new(
        ((size.0 - w) * 0.5).floor().max(0.0),
        ((size.1 - h) * 0.5).floor().max(0.0),
        w,
        h,
    )
}

pub(super) struct BlueprintLayout {
    pub(super) compact: bool,
    pub(super) tab_bar: Option<Rect>,
    pub(super) diagram_pane: Rect,
    pub(super) mode_seg: Rect,
    pub(super) prev_layer: Rect,
    pub(super) next_layer: Rect,
    pub(super) layer_canvas: Rect,
    pub(super) legend: Rect,
    pub(super) mat_pane: Rect,
    pub(super) mat_rows: usize,
    pub(super) cta_y: f32,
}

pub(super) fn compute(s: &SiteScreen, v: &BlueprintView) -> BlueprintLayout {
    let compact = s.breakpoint() == Breakpoint::Compact;
    let x0 = s.rect.x + PAD;
    let inner_w = s.rect.w - 2.0 * PAD;
    let n = s.buttons.len();
    let cta_rows = n.div_ceil(per_row(inner_w, n));
    let cta_h = (cta_rows as f32 + 1.0) * (BTN_H + GAP);
    let cta_y = s.rect.bottom() - PAD - cta_h + GAP;
    let top = s.rect.y + HEADER_H;
    let (tab_bar, body_top) = if compact && !v.layers.is_empty() {
        (Some(Rect::new(x0, top, inner_w, 22.0)), top + 26.0)
    } else {
        (None, top)
    };
    let body_h = (cta_y - body_top - 6.0).max(96.0);
    let (diagram_pane, mat_pane) = if v.layers.is_empty() {
        (
            Rect::new(x0, body_top, 0.0, 0.0),
            Rect::new(x0, body_top, inner_w, body_h),
        )
    } else if compact {
        let full = Rect::new(x0, body_top, inner_w, body_h);
        (full, full)
    } else {
        let left_w = ((inner_w - GAP * 2.0) * 0.56).floor();
        let right_w = inner_w - GAP * 2.0 - left_w;
        (
            Rect::new(x0, body_top, left_w, body_h),
            Rect::new(x0 + left_w + GAP * 2.0, body_top, right_w, body_h),
        )
    };
    let mode_seg = Rect::new(diagram_pane.x + 6.0, diagram_pane.y + 6.0, 108.0, 20.0);
    let next_layer = Rect::new(
        diagram_pane.right() - 28.0,
        diagram_pane.y + 6.0,
        22.0,
        20.0,
    );
    let prev_layer = Rect::new(next_layer.x - 74.0, diagram_pane.y + 6.0, 22.0, 20.0);
    let legend = Rect::new(
        diagram_pane.x + 6.0,
        diagram_pane.bottom() - 20.0,
        (diagram_pane.w - 12.0).max(40.0),
        16.0,
    );
    let layer_canvas = Rect::new(
        diagram_pane.x + 6.0,
        diagram_pane.y + 30.0,
        (diagram_pane.w - 12.0).max(20.0),
        (legend.y - (diagram_pane.y + 34.0)).max(24.0),
    );
    let list_top = mat_pane.y + 24.0;
    let mat_rows = ((mat_pane.bottom() - list_top - 4.0) / MAT_ROW_H).max(1.0) as usize;
    BlueprintLayout {
        compact,
        tab_bar,
        diagram_pane,
        mode_seg,
        prev_layer,
        next_layer,
        layer_canvas,
        legend,
        mat_pane,
        mat_rows,
        cta_y,
    }
}

pub(super) fn button_rect(s: &SiteScreen, v: &BlueprintView, i: usize) -> Rect {
    let l = compute(s, v);
    let x0 = s.rect.x + PAD;
    let inner_w = s.rect.w - 2.0 * PAD;
    let n = s.buttons.len();
    if i >= n {
        return Rect::new(x0, s.rect.bottom() - PAD - BTN_H, inner_w, BTN_H);
    }
    let cols = per_row(inner_w, n);
    let w = (inner_w - GAP * (cols - 1) as f32) / cols as f32;
    let x = x0 + (i % cols) as f32 * (w + GAP);
    let y = l.cta_y + (i / cols) as f32 * (BTN_H + GAP);
    Rect::new(x, y, w, BTN_H)
}
