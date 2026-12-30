//! 玻璃窗口的背景采样位置随面板缩放与裁切，每个窗口仍先画自己的深色底板。

use super::shapes::to_corner_radius;
use egui::epaint::RectShape;
use egui::{pos2, Color32, Context, Id, Painter, Rect, Shape, TextureId};
use mw_ui::draw::{Color, Corners, DrawList, Rect as UiRect};
use mw_ui::skin::Look;
use mw_ui::tokens::ThemeTokens;

// mw-graphics 在这一帧的场景绘制后将占位纹理换成独占的 GPU 贴图。
const BACKDROP_TEXTURE: TextureId = TextureId::User(u64::MAX);

pub(crate) fn viewport(ctx: &Context, look: Look) -> Option<Rect> {
    if look != Look::Glass {
        return None;
    }
    let enabled = ctx.data(|data| {
        data.get_temp::<bool>(Id::new("mw-glass-backdrop"))
            .unwrap_or(false)
    });
    if !enabled {
        return None;
    }
    let viewport = ctx.viewport_rect();
    (viewport.is_finite() && viewport.is_positive()).then_some(viewport)
}

pub(super) fn is_panel(list: &DrawList, index: usize, rect: &UiRect, color: Color) -> bool {
    let tokens = ThemeTokens::GLASS;
    [tokens.surface_base, tokens.surface_console]
        .iter()
        .any(|base| base.with_alpha(color.3) == color)
        && list.skins.iter().any(|span| {
            span.start <= index
                && index < span.end
                && span.rect == *rect
                && matches!(
                    span.element,
                    "panel_workbench" | "panel_console" | "panel_enchant" | "panel_forge"
                )
        })
}

pub(super) fn paint(painter: &Painter, viewport: Rect, rect: Rect, radius: Corners, scale: f32) {
    if !rect.is_positive() || !painter.clip_rect().intersects(rect) {
        return;
    }
    let uv = |p: egui::Pos2| {
        pos2(
            (p.x - viewport.min.x) / viewport.width(),
            (p.y - viewport.min.y) / viewport.height(),
        )
    };
    let source = Rect::from_min_max(uv(rect.min), uv(rect.max));
    let tint = Color32::from_rgba_unmultiplied(255, 255, 255, 56);
    let overlay = RectShape::filled(rect, to_corner_radius(radius, rect, scale), tint)
        .with_texture(BACKDROP_TEXTURE, source);
    painter.add(Shape::Rect(overlay));
}
