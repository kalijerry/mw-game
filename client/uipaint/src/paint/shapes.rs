//! 圆角、顶点线性渐变、柔和多圈阴影与左上 45° 受光高光边的纯 `egui::Mesh` 转译。
//!
//! 全链路 100% 产出 `egui::Shape` / `egui::Mesh`（零 `Primitive::Callback`、零自定义着色器），
//! 保证 `mw-graphics`、`mw-metal` 与安卓端一致呈现。

use egui::epaint::{Vertex, WHITE_UV};
use egui::{pos2, Color32, CornerRadius, Mesh, Painter, Rect, Shape, Stroke, StrokeKind};
use mw_ui::draw::{Color, Corners, GradientDir, Shadow};
use std::f32::consts::FRAC_PI_2;

/// 将 `mw_ui::draw::Color` 转换为非预乘 `egui::Color32`。
pub(crate) fn to_c32(c: Color) -> Color32 {
    Color32::from_rgba_unmultiplied(c.0, c.1, c.2, c.3)
}

/// 将 `Corners` 按缩放 `scale` 与矩形尺寸夹紧换算为 `egui::CornerRadius`。
pub(crate) fn to_corner_radius(c: Corners, rect: Rect, scale: f32) -> CornerRadius {
    let max_r = (rect.width().min(rect.height()) * 0.5).max(0.0);
    let clamp = |v: f32| (v.max(0.0) * scale).min(max_r).round().clamp(0.0, 255.0) as u8;
    CornerRadius {
        nw: clamp(c.tl),
        ne: clamp(c.tr),
        se: clamp(c.br),
        sw: clamp(c.bl),
    }
}

fn lerp_c32(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

fn gradient_factor(rect: Rect, p: egui::Pos2, dir: GradientDir) -> f32 {
    let w = rect.width().max(1e-4);
    let h = rect.height().max(1e-4);
    let nx = ((p.x - rect.left()) / w).clamp(0.0, 1.0);
    let ny = ((p.y - rect.top()) / h).clamp(0.0, 1.0);
    match dir {
        GradientDir::Vertical => ny,
        GradientDir::Horizontal => nx,
        GradientDir::Linear { from, to } => {
            let dx = to[0] - from[0];
            let dy = to[1] - from[1];
            let len2 = dx * dx + dy * dy;
            if len2 <= 1e-6 {
                0.0
            } else {
                (((nx - from[0]) * dx + (ny - from[1]) * dy) / len2).clamp(0.0, 1.0)
            }
        }
    }
}

/// 用顶点插值 `egui::Mesh` 绘制直角或圆角线性渐变填充。
pub(crate) fn paint_gradient(
    painter: &Painter,
    rect: Rect,
    radius: Corners,
    dir: GradientDir,
    start: Color32,
    end: Color32,
    scale: f32,
) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let cr = to_corner_radius(radius, rect, scale);
    let mut mesh = Mesh::default();
    if cr == CornerRadius::ZERO {
        let corners = [
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ];
        for p in corners {
            let c = lerp_c32(start, end, gradient_factor(rect, p, dir));
            mesh.vertices.push(Vertex {
                pos: p,
                uv: WHITE_UV,
                color: c,
            });
        }
        mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
        painter.add(Shape::mesh(mesh));
        return;
    }

    let center = rect.center();
    let center_c = lerp_c32(start, end, gradient_factor(rect, center, dir));
    mesh.vertices.push(Vertex {
        pos: center,
        uv: WHITE_UV,
        color: center_c,
    });
    let ring = rounded_ring(rect, cr);
    for p in &ring {
        let c = lerp_c32(start, end, gradient_factor(rect, *p, dir));
        mesh.vertices.push(Vertex {
            pos: *p,
            uv: WHITE_UV,
            color: c,
        });
    }
    let n = ring.len() as u32;
    for i in 0..n {
        let next = (i + 1) % n;
        mesh.indices.extend_from_slice(&[0, 1 + i, 1 + next]);
    }
    painter.add(Shape::mesh(mesh));
}

fn rounded_ring(rect: Rect, cr: CornerRadius) -> Vec<egui::Pos2> {
    let segs = 5u32;
    let corners = [
        (
            pos2(
                rect.left() + f32::from(cr.nw),
                rect.top() + f32::from(cr.nw),
            ),
            f32::from(cr.nw),
            std::f32::consts::PI,
        ),
        (
            pos2(
                rect.right() - f32::from(cr.ne),
                rect.top() + f32::from(cr.ne),
            ),
            f32::from(cr.ne),
            -FRAC_PI_2,
        ),
        (
            pos2(
                rect.right() - f32::from(cr.se),
                rect.bottom() - f32::from(cr.se),
            ),
            f32::from(cr.se),
            0.0,
        ),
        (
            pos2(
                rect.left() + f32::from(cr.sw),
                rect.bottom() - f32::from(cr.sw),
            ),
            f32::from(cr.sw),
            FRAC_PI_2,
        ),
    ];
    let mut pts = Vec::with_capacity(24);
    for (c, r, a0) in corners {
        if r <= 0.5 {
            pts.push(c);
            continue;
        }
        for i in 0..=segs {
            let a = a0 + FRAC_PI_2 * (i as f32 / segs as f32);
            pts.push(pos2(c.x + r * a.cos(), c.y + r * a.sin()));
        }
    }
    pts
}

/// 用三层柔和透明圆角矩形叠加模拟 E2/E3/E4 外阴影（纯 `Mesh`，零着色器）。
pub(crate) fn paint_shadow(painter: &Painter, rect: Rect, shadow: Shadow, scale: f32) {
    if shadow.alpha == 0 || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let dx = shadow.offset[0] * scale;
    let dy = shadow.offset[1] * scale;
    let shifted = rect.translate(egui::vec2(dx, dy));
    let spread = shadow.spread.max(0.0) * scale;
    let layers: [(f32, f32); 3] = [(1.0, 0.22), (0.6, 0.35), (0.25, 0.45)];
    for (frac, alpha_weight) in layers {
        let grow = spread * frac;
        let r = shifted.expand(grow);
        let a = (f32::from(shadow.alpha) * alpha_weight)
            .round()
            .clamp(1.0, 255.0) as u8;
        let radius = Corners {
            tl: shadow.radius.tl + grow / scale.max(0.25),
            tr: shadow.radius.tr + grow / scale.max(0.25),
            br: shadow.radius.br + grow / scale.max(0.25),
            bl: shadow.radius.bl + grow / scale.max(0.25),
        };
        let cr = to_corner_radius(radius, r, scale);
        painter.rect_filled(r, cr, Color32::from_rgba_unmultiplied(10, 15, 20, a));
    }
}

/// 绘制左上 45° 1px 受光高光边（避开圆角内缩区）。
pub(crate) fn paint_highlight_edge(
    painter: &Painter,
    rect: Rect,
    radius: Corners,
    color: Color32,
    scale: f32,
) {
    if rect.width() <= 2.0 || rect.height() <= 2.0 || color.a() == 0 {
        return;
    }
    let cr = to_corner_radius(radius, rect, scale);
    let w = scale.max(1.0);
    let stroke = Stroke::new(w, color);
    let top_x0 = rect.left() + f32::from(cr.nw).max(w);
    let top_x1 = rect.right() - f32::from(cr.ne).max(w);
    let top_y = rect.top() + w * 0.5;
    if top_x1 > top_x0 {
        painter.line_segment([pos2(top_x0, top_y), pos2(top_x1, top_y)], stroke);
    }
    let left_y0 = rect.top() + f32::from(cr.nw).max(w);
    let left_y1 = rect.bottom() - f32::from(cr.sw).max(w);
    let left_x = rect.left() + w * 0.5;
    if left_y1 > left_y0 {
        painter.line_segment([pos2(left_x, left_y0), pos2(left_x, left_y1)], stroke);
    }
}

/// 填充圆角矩形。
pub(crate) fn paint_fill_rounded(
    painter: &Painter,
    rect: Rect,
    radius: Corners,
    color: Color32,
    scale: f32,
) {
    painter.rect_filled(rect, to_corner_radius(radius, rect, scale), color);
}

/// 绘制圆角向内描边。
pub(crate) fn paint_frame_rounded(
    painter: &Painter,
    rect: Rect,
    radius: Corners,
    color: Color32,
    width: f32,
    scale: f32,
) {
    painter.rect_stroke(
        rect,
        to_corner_radius(radius, rect, scale),
        Stroke::new(width * scale, color),
        StrokeKind::Inside,
    );
}
