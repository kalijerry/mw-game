//! 语义界面线性矢量图标渲染（基于归一化网格对齐，高 DPI 清晰锐利，纯 `egui::Shape`）。

use egui::epaint::PathShape;
use egui::{pos2, Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};
use mw_ui::draw::IconKind;
use std::f32::consts::TAU;

fn pt(r: Rect, u: f32, v: f32) -> Pos2 {
    pos2(r.left() + r.width() * u, r.top() + r.height() * v)
}

fn seg(p: &Painter, r: Rect, a: (f32, f32), b: (f32, f32), stroke: Stroke) {
    p.line_segment([pt(r, a.0, a.1), pt(r, b.0, b.1)], stroke);
}

fn path(p: &Painter, r: Rect, pts: &[(f32, f32)], stroke: Stroke, closed: bool) {
    let mapped: Vec<Pos2> = pts.iter().map(|&(u, v)| pt(r, u, v)).collect();
    let shape = if closed {
        PathShape::closed_line(mapped, stroke)
    } else {
        PathShape::line(mapped, stroke)
    };
    p.add(Shape::Path(shape));
}

/// 在 `rect` 内绘制单个语义线性界面图标。
pub fn paint_icon(painter: &Painter, rect: Rect, kind: IconKind, color: Color32) {
    let side = rect.width().min(rect.height());
    if side <= 1.0 || color.a() == 0 {
        return;
    }
    let sq = Rect::from_center_size(rect.center(), egui::vec2(side, side));
    let w = (side * 0.095).clamp(1.25, 3.0);
    let s = Stroke::new(w, color);

    match kind {
        IconKind::Close => {
            seg(painter, sq, (0.24, 0.24), (0.76, 0.76), s);
            seg(painter, sq, (0.76, 0.24), (0.24, 0.76), s);
        }
        IconKind::Search => {
            painter.circle_stroke(pt(sq, 0.44, 0.44), side * 0.24, s);
            seg(painter, sq, (0.62, 0.62), (0.82, 0.82), s);
        }
        IconKind::Lock | IconKind::Unlock => {
            let body = Rect::from_min_max(pt(sq, 0.22, 0.48), pt(sq, 0.78, 0.86));
            painter.rect_stroke(body, CornerRadius::same(2), s, StrokeKind::Inside);
            if kind == IconKind::Lock {
                path(
                    painter,
                    sq,
                    &[
                        (0.34, 0.48),
                        (0.34, 0.30),
                        (0.50, 0.20),
                        (0.66, 0.30),
                        (0.66, 0.48),
                    ],
                    s,
                    false,
                );
            } else {
                path(
                    painter,
                    sq,
                    &[(0.34, 0.48), (0.34, 0.26), (0.52, 0.18), (0.68, 0.28)],
                    s,
                    false,
                );
            }
        }
        IconKind::Gear => {
            let c = sq.center();
            painter.circle_stroke(c, side * 0.16, s);
            painter.circle_stroke(c, side * 0.30, s);
            for i in 0..8 {
                let a = TAU * (i as f32 / 8.0);
                let (ca, sa) = (a.cos(), a.sin());
                painter.line_segment(
                    [
                        pos2(c.x + side * 0.30 * ca, c.y + side * 0.30 * sa),
                        pos2(c.x + side * 0.42 * ca, c.y + side * 0.42 * sa),
                    ],
                    s,
                );
            }
        }
        IconKind::Power => {
            path(
                painter,
                sq,
                &[
                    (0.56, 0.14),
                    (0.28, 0.54),
                    (0.52, 0.54),
                    (0.44, 0.86),
                    (0.72, 0.46),
                    (0.48, 0.46),
                ],
                s,
                true,
            );
        }
        IconKind::Logistics => {
            seg(painter, sq, (0.16, 0.50), (0.80, 0.50), s);
            path(
                painter,
                sq,
                &[(0.58, 0.28), (0.80, 0.50), (0.58, 0.72)],
                s,
                false,
            );
            seg(painter, sq, (0.22, 0.32), (0.40, 0.32), s);
            seg(painter, sq, (0.22, 0.68), (0.40, 0.68), s);
        }
        IconKind::Fluid => {
            path(
                painter,
                sq,
                &[
                    (0.50, 0.16),
                    (0.74, 0.54),
                    (0.70, 0.74),
                    (0.50, 0.84),
                    (0.30, 0.74),
                    (0.26, 0.54),
                ],
                s,
                true,
            );
        }
        IconKind::Process => {
            path(
                painter,
                sq,
                &[(0.20, 0.24), (0.48, 0.50), (0.20, 0.76)],
                s,
                false,
            );
            path(
                painter,
                sq,
                &[(0.52, 0.24), (0.80, 0.50), (0.52, 0.76)],
                s,
                false,
            );
        }
        IconKind::Vault => {
            path(
                painter,
                sq,
                &[
                    (0.50, 0.16),
                    (0.82, 0.34),
                    (0.82, 0.68),
                    (0.50, 0.84),
                    (0.18, 0.68),
                    (0.18, 0.34),
                ],
                s,
                true,
            );
            seg(painter, sq, (0.18, 0.34), (0.50, 0.52), s);
            seg(painter, sq, (0.82, 0.34), (0.50, 0.52), s);
            seg(painter, sq, (0.50, 0.52), (0.50, 0.84), s);
        }
        IconKind::Warn => {
            path(
                painter,
                sq,
                &[(0.50, 0.16), (0.84, 0.80), (0.16, 0.80)],
                s,
                true,
            );
            seg(painter, sq, (0.50, 0.38), (0.50, 0.58), s);
            painter.circle_filled(pt(sq, 0.50, 0.70), w * 0.65, color);
        }
        IconKind::Success => {
            painter.circle_stroke(sq.center(), side * 0.36, s);
            path(
                painter,
                sq,
                &[(0.32, 0.52), (0.45, 0.65), (0.70, 0.38)],
                s,
                false,
            );
        }
        IconKind::Info => {
            painter.circle_stroke(sq.center(), side * 0.36, s);
            painter.circle_filled(pt(sq, 0.50, 0.34), w * 0.65, color);
            seg(painter, sq, (0.50, 0.46), (0.50, 0.70), s);
        }
        IconKind::ArrowUp => {
            path(
                painter,
                sq,
                &[(0.24, 0.62), (0.50, 0.34), (0.76, 0.62)],
                s,
                false,
            );
        }
        IconKind::ArrowDown => {
            path(
                painter,
                sq,
                &[(0.24, 0.38), (0.50, 0.66), (0.76, 0.38)],
                s,
                false,
            );
        }
        IconKind::ArrowLeft => {
            path(
                painter,
                sq,
                &[(0.62, 0.24), (0.34, 0.50), (0.62, 0.76)],
                s,
                false,
            );
        }
        IconKind::ArrowRight => {
            path(
                painter,
                sq,
                &[(0.38, 0.24), (0.66, 0.50), (0.38, 0.76)],
                s,
                false,
            );
        }
        IconKind::Star => {
            let mut pts = Vec::with_capacity(10);
            for i in 0..10 {
                let a = -std::f32::consts::FRAC_PI_2 + TAU * (i as f32 / 10.0);
                let rad = if i % 2 == 0 { 0.36 } else { 0.16 };
                pts.push((0.50 + rad * a.cos(), 0.50 + rad * a.sin()));
            }
            path(painter, sq, &pts, s, true);
        }
        IconKind::Copy => {
            let back = Rect::from_min_max(pt(sq, 0.18, 0.18), pt(sq, 0.64, 0.64));
            let front = Rect::from_min_max(pt(sq, 0.36, 0.36), pt(sq, 0.82, 0.82));
            painter.rect_stroke(back, CornerRadius::same(1), s, StrokeKind::Inside);
            painter.rect_stroke(front, CornerRadius::same(1), s, StrokeKind::Inside);
        }
        IconKind::Plus => {
            seg(painter, sq, (0.50, 0.20), (0.50, 0.80), s);
            seg(painter, sq, (0.20, 0.50), (0.80, 0.50), s);
        }
        IconKind::Minus => {
            seg(painter, sq, (0.20, 0.50), (0.80, 0.50), s);
        }
        IconKind::Check => {
            path(
                painter,
                sq,
                &[(0.20, 0.54), (0.42, 0.74), (0.80, 0.28)],
                s,
                false,
            );
        }
        IconKind::Menu => {
            seg(painter, sq, (0.20, 0.28), (0.80, 0.28), s);
            seg(painter, sq, (0.20, 0.50), (0.80, 0.50), s);
            seg(painter, sq, (0.20, 0.72), (0.80, 0.72), s);
        }
        IconKind::Refresh => {
            let c = sq.center();
            let r = side * 0.32;
            let segs = 14usize;
            let mut pts = Vec::with_capacity(segs + 1);
            for i in 0..=segs {
                let a = -0.3 + 4.8 * (i as f32 / segs as f32);
                pts.push(pos2(c.x + r * a.cos(), c.y + r * a.sin()));
            }
            painter.add(Shape::Path(PathShape::line(pts, s)));
            path(
                painter,
                sq,
                &[(0.66, 0.16), (0.82, 0.28), (0.64, 0.36)],
                s,
                false,
            );
        }
    }
}
