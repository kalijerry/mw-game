//! 将渲染器无关的 [`DrawList`] 全部转译为标准 `egui::Shape` / `egui::Mesh` 图元。
//!
//! 禁止产出 `Primitive::Callback`，确保 `mw-graphics`（wgpu）、`mw-metal` 与安卓端一致呈现。

pub(crate) mod backdrop;
mod shapes;
mod vector;

use egui::{pos2, vec2, Align2, CornerRadius, Painter, Rect, Stroke, StrokeKind};
use mw_ui::draw::{Align, Color, DrawCmd, DrawList, Rect as UiRect};

use crate::icons::IconSource;
use crate::icons_ui::paint_icon;
use crate::measure::{ellipsize_with_painter, font_id_for};
use crate::skin::GuiSkin;
use shapes::{
    paint_fill_rounded, paint_frame_rounded, paint_gradient, paint_highlight_edge, paint_shadow,
    to_c32,
};
use vector::{paint_arc, paint_polyline, paint_sector};

/// 界面坐标乘 `scale` 再平移 `origin`，得到 egui 点坐标。`scale` 即玩家设置的界面缩放。
struct Map {
    scale: f32,
    origin: egui::Vec2,
}

impl Map {
    fn rect(&self, r: &UiRect) -> Rect {
        let min = pos2(r.x, r.y) * self.scale + self.origin;
        Rect::from_min_size(min, vec2(r.w, r.h) * self.scale)
    }
}

/// 不带材质包皮肤覆盖地绘制 `list`。
pub fn paint(
    painter: &Painter,
    list: &DrawList,
    scale: f32,
    origin: egui::Vec2,
    icons: &dyn IconSource,
) {
    paint_with_skin(painter, list, scale, origin, icons, None);
}

/// 按可选的材质包界面皮肤绘制 `list`；未覆盖的元素和颜色仍走默认纯 `Mesh` 命令。
pub fn paint_with_skin(
    painter: &Painter,
    list: &DrawList,
    scale: f32,
    origin: egui::Vec2,
    icons: &dyn IconSource,
    skin: Option<&GuiSkin>,
) {
    let map = Map { scale, origin };
    let look = list.look();
    let screen = backdrop::viewport(painter.ctx(), look);
    let tint = |c: Color| to_c32(skin.map_or(c, |s| s.remap_color(look, c)));
    let spans = if skin.is_some_and(|s| s.revision() > 0) && !list.skins.is_empty() {
        let mut s = list.skins.clone();
        s.sort_by_key(|span| (span.start, std::cmp::Reverse(span.end)));
        s
    } else {
        Vec::new()
    };
    let mut clip_stack = vec![painter.clip_rect()];
    let mut skip_end = 0usize;
    let mut span_idx = 0usize;

    for (idx, cmd) in list.cmds.iter().enumerate() {
        while let Some(span) = spans.get(span_idx) {
            if span.end <= idx {
                span_idx += 1;
                continue;
            }
            if span.start == idx {
                if let Some(s) = skin.filter(|s| s.has_element_for_look(span.element, look)) {
                    let active = painter.with_clip_rect(*clip_stack.last().unwrap());
                    if s.paint_element_for_look(
                        &active,
                        map.rect(&span.rect),
                        span.element,
                        look,
                        scale,
                    ) {
                        skip_end = skip_end.max(span.end);
                    }
                }
                span_idx += 1;
                continue;
            }
            break;
        }
        if idx < skip_end {
            continue;
        }
        match cmd {
            DrawCmd::PushClip { rect } => {
                let top = *clip_stack.last().unwrap();
                let next = top.intersect(map.rect(rect));
                clip_stack.push(if next.is_positive() {
                    next
                } else {
                    Rect::NOTHING
                });
                continue;
            }
            DrawCmd::PopClip => {
                if clip_stack.len() > 1 {
                    clip_stack.pop();
                }
                continue;
            }
            _ => {}
        }
        let active_clip = *clip_stack.last().unwrap();
        if !active_clip.is_positive() {
            continue;
        }
        let p = painter.with_clip_rect(active_clip);
        match cmd {
            DrawCmd::Fill { rect, color: c } => {
                p.rect_filled(map.rect(rect), CornerRadius::ZERO, tint(*c));
            }
            DrawCmd::Frame {
                rect,
                color: c,
                width,
            } => {
                let stroke = Stroke::new(width * scale, tint(*c));
                p.rect_stroke(
                    map.rect(rect),
                    CornerRadius::ZERO,
                    stroke,
                    StrokeKind::Inside,
                );
            }
            DrawCmd::FillRounded {
                rect,
                radius,
                color: c,
            } => {
                let dst = map.rect(rect);
                paint_fill_rounded(&p, dst, *radius, tint(*c), scale);
                if let Some(viewport) = screen.filter(|_| backdrop::is_panel(list, idx, rect, *c))
                {
                    backdrop::paint(&p, viewport, dst, *radius, scale);
                }
            }
            DrawCmd::FrameRounded {
                rect,
                radius,
                color: c,
                width,
            } => paint_frame_rounded(&p, map.rect(rect), *radius, tint(*c), *width, scale),
            DrawCmd::Gradient {
                rect,
                radius,
                dir,
                start,
                end,
            } => paint_gradient(
                &p,
                map.rect(rect),
                *radius,
                *dir,
                tint(*start),
                tint(*end),
                scale,
            ),
            DrawCmd::Shadow { rect, shadow } => paint_shadow(&p, map.rect(rect), *shadow, scale),
            DrawCmd::HighlightEdge {
                rect,
                radius,
                color: c,
            } => paint_highlight_edge(&p, map.rect(rect), *radius, tint(*c), scale),
            DrawCmd::Polyline {
                points,
                color: c,
                width,
                closed,
            } => paint_polyline(&p, points, tint(*c), *width, *closed, scale, origin),
            DrawCmd::Arc {
                center,
                radius,
                start_angle,
                end_angle,
                color: c,
                width,
            } => paint_arc(
                &p,
                *center,
                *radius,
                *start_angle,
                *end_angle,
                tint(*c),
                *width,
                scale,
                origin,
            ),
            DrawCmd::Sector {
                center,
                inner_radius,
                outer_radius,
                start_angle,
                end_angle,
                color: c,
            } => paint_sector(
                &p,
                *center,
                *inner_radius,
                *outer_radius,
                *start_angle,
                *end_angle,
                tint(*c),
                scale,
                origin,
            ),
            DrawCmd::Icon {
                rect,
                kind,
                color: c,
            } => {
                let dst = map.rect(rect);
                let col = tint(*c);
                if !skin.is_some_and(|s| s.paint_icon_for_look(&p, dst, *kind, col, look)) {
                    paint_icon(&p, dst, *kind, col);
                }
            }
            DrawCmd::Text {
                x,
                y,
                text,
                size,
                style,
                max_width,
                color: c,
                align,
            } => {
                let at = pos2(*x, *y) * scale + origin;
                let anchor = match align {
                    Align::Left => Align2::LEFT_TOP,
                    Align::Center => Align2::CENTER_TOP,
                    Align::Right => Align2::RIGHT_TOP,
                };
                let font = font_id_for(p.ctx(), *style, size * scale);
                let shown = match max_width {
                    Some(max_w) => ellipsize_with_painter(&p, text, &font, max_w * scale),
                    None => text.clone(),
                };
                let row = p.fonts_mut(|f| f.row_height(&font));
                let at = at - vec2(0.0, (row - size * scale) / 2.0);
                p.text(at, anchor, shown, font, tint(*c));
            }
            DrawCmd::Item {
                rect,
                item,
                color: c,
            } => icons.paint(&p, map.rect(rect), *item, to_c32(*c)),
            DrawCmd::PushClip { .. } | DrawCmd::PopClip => unreachable!(),
        }
    }
}
