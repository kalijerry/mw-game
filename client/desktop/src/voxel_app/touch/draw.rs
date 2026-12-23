//! 屏幕上的触屏摇杆与「暮锻曜仪」磨砂胶囊按键绘制（支持步行与载具驾驶双模式）。

use super::vehicle::draw_vehicle_touch;
use super::{Button, Role, Touch, STICK};
use crate::overlay::theme_bridge::HudPalette;
use egui::{pos2, vec2, Pos2, Rect, Shape, Stroke, StrokeKind};
use glam::Vec2;
use mw_ui::skin::Look;

fn p(v: Vec2) -> Pos2 {
    pos2(v.x, v.y)
}

impl Touch {
    /// 没用过触屏时什么也不画。
    pub(in crate::voxel_app) fn draw(&self, ctx: &egui::Context, look: Look) {
        if !self.seen {
            return;
        }
        let pal = HudPalette::for_look(look);
        let rect = ctx.content_rect();
        let size = Vec2::new(rect.width(), rect.height());
        let layer = egui::LayerId::new(egui::Order::Middle, egui::Id::new("touch"));
        let painter = ctx.layer_painter(layer);

        for b in self.visible_buttons() {
            let on = match b {
                Button::Sneak => self.sneak,
                Button::More => self.rail_open,
                _ => self.fingers.iter().any(|f| f.role == Role::Button(b)),
            };
            draw_capsule(&painter, b.rect(size), &pal, b, on);
        }

        if let Some(craft) = self.vehicle_craft {
            draw_vehicle_touch(&painter, size, &pal, craft, &self.vehicle, &|vb| {
                self.fingers.iter().any(|f| f.role == Role::VehicleBtn(vb))
            });
            return;
        }

        if let Some(f) = self.fingers.iter().find(|f| f.role == Role::Stick) {
            let push = (f.now - f.start).clamp_length_max(STICK);
            let sprinting = push.y < 0.0 && push.length() >= STICK * 0.95;
            painter.circle_filled(p(f.start), STICK, pal.surface_hud);
            painter.circle_stroke(p(f.start), STICK, Stroke::new(1.5, pal.border_subtle));
            let knob = f.start + push;
            let knob_fill = if sprinting {
                pal.accent
            } else {
                pal.surface_elevated
            };
            let knob_edge = if sprinting {
                pal.text_primary
            } else {
                pal.accent
            };
            painter.circle_filled(p(knob), 20.0, knob_fill);
            painter.circle_stroke(p(knob), 20.0, Stroke::new(2.0, knob_edge));
        }
    }
}

fn draw_capsule(painter: &egui::Painter, rect: Rect, pal: &HudPalette, b: Button, on: bool) {
    let radius = 12.0;
    let fill = if on { pal.accent_dim } else { pal.surface_hud };
    let border = if on { pal.accent } else { pal.border_default };
    let stroke_w = if on { 2.0 } else { 1.2 };
    painter.rect_filled(rect, radius, fill);
    let inner = rect.shrink(1.0);
    if pal.look != Look::Classic {
        painter.line_segment(
            [
                inner.left_top() + vec2(6.0, 0.0),
                inner.right_top() - vec2(6.0, 0.0),
            ],
            Stroke::new(1.0, pal.border_highlight),
        );
    }
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(stroke_w, border),
        StrokeKind::Inside,
    );
    let fg = if on { pal.accent } else { pal.text_primary };
    let line = Stroke::new(2.0, fg);
    let c = rect.center();
    painter.extend(glyph(b, Vec2::new(c.x, c.y), line));
}

fn glyph(b: Button, at: Vec2, line: Stroke) -> Vec<Shape> {
    let path = |points: &[[f32; 2]]| {
        let points = points.iter().map(|q| p(at + Vec2::from(*q))).collect();
        Shape::line(points, line)
    };
    match b {
        Button::Jump => vec![path(&[[-8., 4.], [0., -5.], [8., 4.]])],
        Button::Sneak => vec![path(&[[-8., -4.], [0., 5.], [8., -4.]])],
        Button::Use => vec![
            path(&[[0., -8.], [8., 0.], [0., 8.], [-8., 0.], [0., -8.]]),
            path(&[[-3., 0.], [3., 0.]]),
        ],
        Button::Bag => vec![
            path(&[[-8., -3.], [-8., 8.], [8., 8.], [8., -3.], [-8., -3.]]),
            path(&[[-4., -3.], [-4., -8.], [4., -8.], [4., -3.]]),
        ],
        Button::Pause => vec![path(&[[-4., -7.], [-4., 7.]]), path(&[[4., -7.], [4., 7.]])],
        Button::More => vec![
            path(&[[-7., 0.], [-5., 0.]]),
            path(&[[-1., 0.], [1., 0.]]),
            path(&[[5., 0.], [7., 0.]]),
        ],
        Button::SwapHands => vec![
            path(&[[-8., -3.], [8., -3.], [4., -7.]]),
            path(&[[8., 3.], [-8., 3.], [-4., 7.]]),
        ],
        Button::Drop => vec![
            path(&[[0., -7.], [0., 5.]]),
            path(&[[-5., 1.], [0., 6.], [5., 1.]]),
            path(&[[-7., 8.], [7., 8.]]),
        ],
        Button::Chat => vec![path(&[
            [-8., -6.],
            [8., -6.],
            [8., 4.],
            [-1., 4.],
            [-6., 8.],
            [-6., 4.],
            [-8., 4.],
            [-8., -6.],
        ])],
        Button::Map => vec![
            path(&[
                [-8., -6.],
                [-3., -4.],
                [3., -7.],
                [8., -5.],
                [8., 6.],
                [3., 4.],
                [-3., 7.],
                [-8., 5.],
                [-8., -6.],
            ]),
            path(&[[-3., -4.], [-3., 7.]]),
            path(&[[3., -7.], [3., 4.]]),
        ],
    }
}
