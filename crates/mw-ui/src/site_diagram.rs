//! 站点页里的分层俯视图：多方块结构哪格放对了、哪格还缺。
//!
//! 同时支持「全览平面」与「单层放大」两种模式，自适应暗/浅/经典三档外观。

use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::skin::Look;
use crate::theme::*;
use crate::tokens::{Radius, FONT_CAPTION, FONT_MICRO};

/// 一格最大和最小画多大。
const CELL: f32 = 12.0;
const MIN_CELL: f32 = 2.0;
const LAYER_GAP: f32 = 12.0;
const LABEL_H: f32 = TEXT_SIZE + 4.0;

/// 格子状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Present,
    Missing,
    /// 放了别的方块，要先拆掉。
    Wrong,
    Controller,
}

/// 一层：`cells` 是 `(列, 行, 状态)`，没列出的格子不属于结构。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layer {
    pub label: String,
    pub width: u32,
    pub depth: u32,
    pub cells: Vec<(u32, u32, Mark)>,
}

fn size(layer: &Layer, cell: f32) -> (f32, f32) {
    // 窄层也要放得下层号。
    let w = (layer.width as f32 * cell).max(4.0 * TEXT_SIZE);
    (w, LABEL_H + layer.depth as f32 * cell)
}

/// 从左到右摆开，放不下换行；返回每层左上角与总高。
fn place(layers: &[Layer], width: f32, cell: f32) -> (Vec<(f32, f32)>, f32) {
    let (mut x, mut y, mut row_h) = (0.0, 0.0, 0.0f32);
    let mut at = Vec::with_capacity(layers.len());
    for layer in layers {
        let (w, h) = size(layer, cell);
        if x > 0.0 && x + w > width {
            (x, y, row_h) = (0.0, y + row_h + LAYER_GAP, 0.0);
        }
        at.push((x, y));
        x += w + LAYER_GAP;
        row_h = row_h.max(h);
    }
    (at, y + row_h)
}

/// 画在给定宽度里要占多高；没有层为 0。
pub(crate) fn height(layers: &[Layer], width: f32, cell: f32) -> f32 {
    place(layers, width, cell).1
}

/// 整套图放进给定宽高时一格能画多大；怎么缩都放不下时取最小。
pub(crate) fn fit(layers: &[Layer], width: f32, room: f32) -> f32 {
    let widest = layers.iter().map(|l| l.width).max().unwrap_or(1).max(1);
    let mut cell = (width / widest as f32).clamp(MIN_CELL, CELL);
    while cell > MIN_CELL && height(layers, width, cell) > room {
        cell = (cell - 0.5).max(MIN_CELL);
    }
    cell
}

fn mark_color(out: &DrawList, mark: Mark) -> crate::draw::Color {
    let tokens = out.look.tokens();
    match mark {
        Mark::Present => tokens.func_logistics.fg,
        Mark::Missing => tokens.func_danger.fg,
        Mark::Wrong => tokens.func_power.fg,
        Mark::Controller => tokens.accent_primary.fg,
    }
}

fn draw_layer_cells(out: &mut DrawList, layer: &Layer, x: f32, y: f32, side: f32) {
    let tokens = out.look.tokens();
    let classic = out.look == Look::Classic;
    let ink = if side < 6.0 { side } else { side - 1.5 };
    let rad = if classic || side < 6.0 {
        Radius::R0.corners()
    } else {
        Radius::R1.corners()
    };
    let grid_r = Rect::new(x, y, layer.width as f32 * side, layer.depth as f32 * side);
    if side >= 5.0 {
        out.fill_rounded(grid_r, rad, tokens.surface_recessed);
        out.frame_rounded(grid_r, rad, tokens.border_subtle, 1.0);
    }
    for &(col, row, mark) in &layer.cells {
        let color = mark_color(out, mark);
        let gap = (side - ink) * 0.5;
        let cell = Rect::new(
            x + col as f32 * side + gap,
            y + row as f32 * side + gap,
            ink,
            ink,
        );
        if side < 6.0 || classic {
            out.fill(cell, color);
        } else {
            out.fill_rounded(cell, Radius::R1.corners(), color);
        }
        if mark == Mark::Controller {
            out.frame(
                cell,
                tokens.text_primary,
                if side >= 8.0 { 1.5 } else { 1.0 },
            );
        }
    }
}

pub(crate) fn draw(
    out: &mut DrawList,
    layers: &[Layer],
    origin: (f32, f32),
    width: f32,
    side: f32,
) {
    let tokens = out.look.tokens();
    let (at, _) = place(layers, width, side);
    for (layer, (dx, dy)) in layers.iter().zip(at) {
        let (x, y) = (origin.0 + dx, origin.1 + dy);
        out.styled_text(
            x,
            y,
            &layer.label,
            FONT_MICRO,
            FontStyle::Semibold,
            Some((layer.width as f32 * side).max(4.0 * TEXT_SIZE)),
            tokens.text_secondary,
            Align::Left,
        );
        draw_layer_cells(out, layer, x, y + LABEL_H, side);
    }
}

/// 在给定矩形内居中放大绘制单个楼层，最大化利用空间并保持等比方格。
pub(crate) fn draw_single_layer(out: &mut DrawList, layer: &Layer, rect: Rect) {
    if rect.w <= 4.0 || rect.h <= 4.0 {
        return;
    }
    let tokens = out.look.tokens();
    let lw = layer.width.max(1) as f32;
    let ld = layer.depth.max(1) as f32;
    let pad = 6.0;
    let max_w = (rect.w - 2.0 * pad).max(4.0);
    let max_h = (rect.h - 2.0 * pad).max(4.0);
    let side = (max_w / lw).min(max_h / ld).clamp(MIN_CELL, 28.0);
    let total_w = lw * side;
    let total_h = ld * side;
    let x = rect.x + ((rect.w - total_w) * 0.5).floor();
    let y = rect.y + ((rect.h - total_h) * 0.5).floor();
    out.with_clip(rect, |out| {
        draw_layer_cells(out, layer, x, y, side);
    });
    if side <= 3.0 {
        let hint = format!("{}×{}", layer.width, layer.depth);
        out.styled_text(
            rect.right() - 4.0,
            rect.bottom() - FONT_MICRO - 2.0,
            hint,
            FONT_MICRO,
            FontStyle::MonoNumeric,
            Some(rect.w - 8.0),
            tokens.text_secondary,
            Align::Right,
        );
    }
}

/// 绘制 4 色图例：已就位 / 缺失 / 错块 / 控制器。
pub(crate) fn draw_legend(out: &mut DrawList, rect: Rect, labels: &[String; 4]) {
    let tokens = out.look.tokens();
    let marks = [Mark::Present, Mark::Missing, Mark::Wrong, Mark::Controller];
    let slot_w = (rect.w / 4.0).max(28.0);
    for (i, (mark, label)) in marks.iter().zip(labels.iter()).enumerate() {
        let x = rect.x + i as f32 * slot_w;
        let dot = Rect::new(x, rect.y + (rect.h - 8.0) * 0.5, 8.0, 8.0);
        out.fill_rounded(dot, Radius::R1.corners(), mark_color(out, *mark));
        if *mark == Mark::Controller {
            out.frame(dot, tokens.text_primary, 1.0);
        }
        out.styled_text(
            x + 12.0,
            rect.y + (rect.h - FONT_CAPTION) * 0.5,
            label,
            FONT_MICRO,
            FontStyle::Regular,
            Some((slot_w - 14.0).max(16.0)),
            tokens.text_secondary,
            Align::Left,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(width: u32) -> Layer {
        Layer {
            label: "1".into(),
            width,
            depth: 3,
            cells: vec![(0, 0, Mark::Missing)],
        }
    }

    #[test]
    fn layers_wrap_when_the_row_is_full() {
        let height = |layers: &[Layer], width| height(layers, width, CELL);
        let one = height(&[layer(10)], 300.0);
        assert_eq!(height(&[layer(10), layer(10)], 300.0), one);
        assert!(height(&[layer(10), layer(10), layer(10)], 300.0) > 2.0 * one);
        assert_eq!(height(&[], 300.0), 0.0);
    }

    #[test]
    fn big_drawings_shrink_to_the_room_they_get() {
        assert_eq!(fit(&[layer(10)], 300.0, 300.0), CELL);
        let wide = [layer(142)];
        assert!(fit(&wide, 344.0, 300.0) * 142.0 <= 344.0);
        let tall = vec![layer(16); 40];
        let cell = fit(&tall, 344.0, 400.0);
        assert!(cell < CELL && height(&tall, 344.0, cell) <= 400.0);
    }
}
