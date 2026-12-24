//! 像素皮肤九宫格对齐几何计算与纯 `egui::Shape::mesh` 绘制（零 `Primitive::Callback`）。

use super::GuiSkin;
use egui::{pos2, vec2, Color32, Mesh, Painter, Rect};
use mw_ui::draw::IconKind;
use mw_ui::skin::Look;

fn sanitize_ppp(ppp: f32) -> f32 {
    if ppp.is_finite() && ppp > 0.0 {
        ppp
    } else {
        1.0
    }
}

fn snap_px(v: f32, ppp: f32) -> f32 {
    (v * ppp).round() / ppp
}

fn snap_art_scale(scale: f32, ppp: f32) -> f32 {
    let raw = (scale.max(0.25) * ppp).round().max(1.0);
    raw / ppp
}

/// 生成物理像素网格对齐的九宫格（或整图）`(目标矩形, UV 矩形)` 列表。
///
/// 像素美术倍率按物理像素取整（最小 `1` 物理像素），外框与内部切边均对齐物理像素网格，
/// 在窄矩形上自动等比收缩切边且保证不翻转、无接缝裂缝。
pub fn nine_slice_quads_snapped(
    rect: Rect,
    tex_size: [u32; 2],
    slice: Option<[u16; 4]>,
    scale: f32,
    pixels_per_point: f32,
) -> Vec<(Rect, Rect)> {
    let ppp = sanitize_ppp(pixels_per_point);
    let (tw, th) = (tex_size[0] as f32, tex_size[1] as f32);
    if tw <= 0.0 || th <= 0.0 || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return Vec::new();
    }
    let x0 = snap_px(rect.left(), ppp);
    let x3 = snap_px(rect.right(), ppp);
    let y0 = snap_px(rect.top(), ppp);
    let y3 = snap_px(rect.bottom(), ppp);
    let w = x3 - x0;
    let h = y3 - y0;
    if w <= 0.0 || h <= 0.0 {
        return Vec::new();
    }
    let full_uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let Some([top, right, bottom, left]) = slice else {
        return vec![(Rect::from_min_max(pos2(x0, y0), pos2(x3, y3)), full_uv)];
    };
    let sx = snap_art_scale(scale, ppp);
    let (l, r, t, b) = (
        f32::from(left),
        f32::from(right),
        f32::from(top),
        f32::from(bottom),
    );
    let (mut dl, mut dr) = (l * sx, r * sx);
    let (mut dt, mut db) = (t * sx, b * sx);
    if dl + dr > w {
        let k = w / (dl + dr);
        dl *= k;
        dr *= k;
    }
    if dt + db > h {
        let k = h / (dt + db);
        dt *= k;
        db *= k;
    }
    let x1 = snap_px(x0 + dl, ppp).clamp(x0, x3);
    let x2 = snap_px(x3 - dr, ppp).clamp(x1, x3);
    let y1 = snap_px(y0 + dt, ppp).clamp(y0, y3);
    let y2 = snap_px(y3 - db, ppp).clamp(y1, y3);
    let xs = [x0, x1, x2, x3];
    let ys = [y0, y1, y2, y3];
    let us = [
        0.0,
        (l / tw).clamp(0.0, 1.0),
        ((tw - r) / tw).clamp(0.0, 1.0),
        1.0,
    ];
    let vs = [
        0.0,
        (t / th).clamp(0.0, 1.0),
        ((th - b) / th).clamp(0.0, 1.0),
        1.0,
    ];
    let mut quads = Vec::with_capacity(9);
    for iy in 0..3 {
        for ix in 0..3 {
            let dst = Rect::from_min_max(pos2(xs[ix], ys[iy]), pos2(xs[ix + 1], ys[iy + 1]));
            let uv = Rect::from_min_max(pos2(us[ix], vs[iy]), pos2(us[ix + 1], vs[iy + 1]));
            if dst.width() > 0.0 && dst.height() > 0.0 && uv.width() > 0.0 && uv.height() > 0.0 {
                quads.push((dst, uv));
            }
        }
    }
    quads
}

/// 生成九宫格（或整图）的 `(目标矩形, UV 矩形)` 列表（默认按 `pixels_per_point = 1.0` 对齐）。
pub fn nine_slice_quads(
    rect: Rect,
    tex_size: [u32; 2],
    slice: Option<[u16; 4]>,
    scale: f32,
) -> Vec<(Rect, Rect)> {
    nine_slice_quads_snapped(rect, tex_size, slice, scale, 1.0)
}

impl GuiSkin {
    /// 将 `element` 的皮肤贴图按暗色外观九宫格（或整图）画进 `rect`。未映射时返回 `false`。
    pub fn paint_element(&self, painter: &Painter, rect: Rect, element: &str, scale: f32) -> bool {
        self.paint_element_for_look(painter, rect, element, Look::Dark, scale)
    }

    /// 生成指定元素与外观对应的物理像素对齐纯 `Mesh` 图元（可供 `egui::Painter::set` 置底绘制）。
    pub fn element_shape_for_look(
        &self,
        rect: Rect,
        element: &str,
        look: Look,
        scale: f32,
        pixels_per_point: f32,
    ) -> Option<egui::Shape> {
        let (spec, handle, size) = self.resolve_element(element, look)?;
        let draw_scale = (self.manifest.scale * (scale / 2.0)).max(0.25);
        let quads = nine_slice_quads_snapped(rect, size, spec.slice, draw_scale, pixels_per_point);
        if quads.is_empty() {
            return None;
        }
        let mut mesh = Mesh::with_texture(handle.id());
        for (dst, uv) in quads {
            mesh.add_rect_with_uv(dst, uv, Color32::WHITE);
        }
        Some(egui::Shape::mesh(mesh))
    }

    /// 按指定外观 `look` 将 `element` 的皮肤贴图（含确定性回退链）以物理像素对齐纯 `Mesh` 画进 `rect`。
    ///
    /// 未找到可用贴图时返回 `false`，由调用方回退至内置几何绘制。
    pub fn paint_element_for_look(
        &self,
        painter: &Painter,
        rect: Rect,
        element: &str,
        look: Look,
        scale: f32,
    ) -> bool {
        let ppp = painter.ctx().pixels_per_point();
        let Some(shape) = self.element_shape_for_look(rect, element, look, scale, ppp) else {
            return false;
        };
        painter.add(shape);
        true
    }

    /// 按指定外观 `look` 将语义图标 [`IconKind`] 的像素贴图以居中正方形、物理像素对齐纯 `Mesh` 画进 `rect`。
    ///
    /// 当 `tint = false` 时保留原像素多色（仅继承 `color` 的透明度）；当 `tint = true` 时按 `color` 着色。
    /// 若材质包未提供对应图标贴图则返回 `false`，由调用方无缝回退至矢量图标。
    pub fn paint_icon_for_look(
        &self,
        painter: &Painter,
        rect: Rect,
        kind: IconKind,
        color: Color32,
        look: Look,
    ) -> bool {
        let Some((spec, handle, _size)) = self.resolve_icon(kind, look) else {
            return false;
        };
        let side = rect.width().min(rect.height());
        if side <= 1.0 || color.a() == 0 {
            return true;
        }
        let ppp = sanitize_ppp(painter.ctx().pixels_per_point());
        let snapped_side = snap_px(side, ppp).max(1.0 / ppp);
        let center = rect.center();
        let min_x = snap_px(center.x - snapped_side * 0.5, ppp);
        let min_y = snap_px(center.y - snapped_side * 0.5, ppp);
        let dst = Rect::from_min_size(pos2(min_x, min_y), vec2(snapped_side, snapped_side));
        let tint = if spec.tint {
            color
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, color.a())
        };
        let full_uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let mut mesh = Mesh::with_texture(handle.id());
        mesh.add_rect_with_uv(dst, full_uv, tint);
        painter.add(egui::Shape::mesh(mesh));
        true
    }
}
