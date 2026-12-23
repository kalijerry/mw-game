use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Painter, Rect, Stroke, StrokeKind};
use mw_ui::draw::{Align, Color, DrawCmd, DrawList, Rect as UiRect};

use crate::icons::IconSource;
use crate::skin::GuiSkin;

fn color(c: Color) -> Color32 {
    Color32::from_rgba_unmultiplied(c.0, c.1, c.2, c.3)
}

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

pub fn paint(
    painter: &Painter,
    list: &DrawList,
    scale: f32,
    origin: egui::Vec2,
    icons: &dyn IconSource,
) {
    paint_with_skin(painter, list, scale, origin, icons, None);
}

/// 按可选的材质包界面皮肤绘制 `list`；未覆盖的元素和颜色仍走默认命令。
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
    let tint = |c: Color| color(skin.map_or(c, |s| s.remap_color(look, c)));
    let spans = if skin.is_some_and(|s| s.revision() > 0) && !list.skins.is_empty() {
        let mut s = list.skins.clone();
        s.sort_by_key(|span| (span.start, std::cmp::Reverse(span.end)));
        s
    } else {
        Vec::new()
    };
    let mut skip_end = 0usize;
    let mut span_idx = 0usize;
    for (idx, cmd) in list.cmds.iter().enumerate() {
        while let Some(span) = spans.get(span_idx) {
            if span.end <= idx {
                span_idx += 1;
                continue;
            }
            if span.start == idx {
                if let Some(s) = skin.filter(|s| s.has_element_override(span.element)) {
                    if s.paint_element(painter, map.rect(&span.rect), span.element, scale) {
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
            DrawCmd::Fill { rect, color: c } => {
                painter.rect_filled(map.rect(rect), CornerRadius::ZERO, tint(*c));
            }
            DrawCmd::Frame {
                rect,
                color: c,
                width,
            } => {
                let stroke = Stroke::new(width * scale, tint(*c));
                painter.rect_stroke(
                    map.rect(rect),
                    CornerRadius::ZERO,
                    stroke,
                    StrokeKind::Inside,
                );
            }
            DrawCmd::Text {
                x,
                y,
                text,
                size,
                color: c,
                align,
                ..
            } => {
                let at = pos2(*x, *y) * scale + origin;
                let anchor = match align {
                    Align::Left => Align2::LEFT_TOP,
                    Align::Center => Align2::CENTER_TOP,
                    Align::Right => Align2::RIGHT_TOP,
                };
                // 界面按字号给行高排版；字体实际行高更大，居中到字号框里才不偏下。
                let font = FontId::proportional(size * scale);
                let row = painter.fonts_mut(|f| f.row_height(&font));
                let at = at - vec2(0.0, (row - size * scale) / 2.0);
                painter.text(at, anchor, text, font, tint(*c));
            }
            DrawCmd::Item {
                rect,
                item,
                color: c,
            } => icons.paint(painter, map.rect(rect), *item, color(*c)),
            // S02 新增原语的完整 Mesh 转译由 S03（#3262）落地，此处保持安全兜底。
            _ => {}
        }
    }
}
