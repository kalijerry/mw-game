//! 矢量折线、圆弧与扇形/环形扇区的纯 `egui::Shape` / `egui::Mesh` 转译。

use egui::epaint::{PathShape, Vertex, WHITE_UV};
use egui::{pos2, Color32, Mesh, Painter, Pos2, Shape, Stroke, Vec2};

/// 绘制抗锯齿矢量折线或闭合多边形描边。
pub(crate) fn paint_polyline(
    painter: &Painter,
    points: &[[f32; 2]],
    color: Color32,
    width: f32,
    closed: bool,
    scale: f32,
    origin: Vec2,
) {
    if points.len() < 2 || width <= 0.0 || color.a() == 0 {
        return;
    }
    let mapped: Vec<Pos2> = points
        .iter()
        .map(|p| pos2(p[0], p[1]) * scale + origin)
        .collect();
    let stroke = Stroke::new(width * scale, color);
    let shape = if closed {
        PathShape::closed_line(mapped, stroke)
    } else {
        PathShape::line(mapped, stroke)
    };
    painter.add(Shape::Path(shape));
}

/// 绘制矢量圆弧描边（起止角单位为弧度）。
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_arc(
    painter: &Painter,
    center: [f32; 2],
    radius: f32,
    start_angle: f32,
    end_angle: f32,
    color: Color32,
    width: f32,
    scale: f32,
    origin: Vec2,
) {
    let r = radius * scale;
    let span = end_angle - start_angle;
    if r <= 0.0 || span.abs() <= 1e-4 || width <= 0.0 || color.a() == 0 {
        return;
    }
    let c = pos2(center[0], center[1]) * scale + origin;
    let segs = ((span.abs() * r) / 3.0).ceil().clamp(8.0, 96.0) as usize;
    let mut pts = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let a = start_angle + span * (i as f32 / segs as f32);
        pts.push(pos2(c.x + r * a.cos(), c.y + r * a.sin()));
    }
    painter.add(Shape::Path(PathShape::line(
        pts,
        Stroke::new(width * scale, color),
    )));
}

/// 绘制实心扇形或环形扇区（纯三角 `egui::Mesh`）。
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_sector(
    painter: &Painter,
    center: [f32; 2],
    inner_radius: f32,
    outer_radius: f32,
    start_angle: f32,
    end_angle: f32,
    color: Color32,
    scale: f32,
    origin: Vec2,
) {
    let r_out = outer_radius * scale;
    let r_in = inner_radius.max(0.0) * scale;
    let span = end_angle - start_angle;
    if r_out <= 0.0 || r_out <= r_in || span.abs() <= 1e-4 || color.a() == 0 {
        return;
    }
    let c = pos2(center[0], center[1]) * scale + origin;
    let segs = ((span.abs() * r_out) / 3.0).ceil().clamp(8.0, 96.0) as u32;
    let mut mesh = Mesh::default();
    if r_in <= 0.5 {
        mesh.vertices.push(Vertex {
            pos: c,
            uv: WHITE_UV,
            color,
        });
        for i in 0..=segs {
            let a = start_angle + span * (i as f32 / segs as f32);
            mesh.vertices.push(Vertex {
                pos: pos2(c.x + r_out * a.cos(), c.y + r_out * a.sin()),
                uv: WHITE_UV,
                color,
            });
        }
        for i in 0..segs {
            mesh.indices.extend_from_slice(&[0, 1 + i, 2 + i]);
        }
    } else {
        for i in 0..=segs {
            let a = start_angle + span * (i as f32 / segs as f32);
            let (ca, sa) = (a.cos(), a.sin());
            mesh.vertices.push(Vertex {
                pos: pos2(c.x + r_in * ca, c.y + r_in * sa),
                uv: WHITE_UV,
                color,
            });
            mesh.vertices.push(Vertex {
                pos: pos2(c.x + r_out * ca, c.y + r_out * sa),
                uv: WHITE_UV,
                color,
            });
        }
        for i in 0..segs {
            let b = i * 2;
            mesh.indices
                .extend_from_slice(&[b, b + 1, b + 3, b, b + 3, b + 2]);
        }
    }
    painter.add(Shape::mesh(mesh));
}
