//! 站点页的盘面格子：页面开头的若干按钮排成居中的正方形（用于宝库解谜盘面）。

use crate::draw::{DrawList, Rect};
use crate::skin::Look;
use crate::tokens::Radius;

/// 一格的边长。
pub(crate) const CELL: f32 = 26.0;
const GAP: f32 = 2.0;

/// `cells` 格排成正方形时每行的格数。
pub(crate) fn columns(cells: usize) -> usize {
    (1..).find(|c| c * c >= cells).unwrap_or(1)
}

/// 盘面占的高度；没有格子时为零。
pub(crate) fn height(cells: usize) -> f32 {
    if cells == 0 {
        return 0.0;
    }
    cells.div_ceil(columns(cells)) as f32 * (CELL + GAP) + 6.0
}

/// 整块盘面的内凹底框矩形；没有格子时返回 `None`。
pub(crate) fn board_rect(cells: usize, left: f32, top: f32, width: f32) -> Option<Rect> {
    if cells == 0 {
        return None;
    }
    let cols = columns(cells);
    let rows = cells.div_ceil(cols);
    let span_w = cols as f32 * (CELL + GAP) - GAP;
    let span_h = rows as f32 * (CELL + GAP) - GAP;
    let pad = 4.0;
    Some(Rect::new(
        left + ((width - span_w) / 2.0).floor() - pad,
        top - 2.0,
        span_w + pad * 2.0,
        span_h + pad * 2.0,
    ))
}

/// 第 `i` 格的矩形：`(left, top)` 是内容区左上角，`width` 是内容区宽。
pub(crate) fn rect(i: usize, cells: usize, left: f32, top: f32, width: f32) -> Rect {
    let cols = columns(cells);
    let span = cols as f32 * (CELL + GAP) - GAP;
    Rect::new(
        left + ((width - span) / 2.0).floor() + (i % cols) as f32 * (CELL + GAP),
        top + 2.0 + (i / cols) as f32 * (CELL + GAP),
        CELL,
        CELL,
    )
}

/// 绘制解谜盘面的内凹底板与微边框。
pub(crate) fn draw_board(out: &mut DrawList, board: Rect) {
    let tokens = out.look.tokens();
    let rad = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };
    out.fill_rounded(board, rad, tokens.surface_recessed);
    out.frame_rounded(board, rad, tokens.accent_primary.border, 1.0);
}
