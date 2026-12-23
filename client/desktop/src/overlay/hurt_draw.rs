//! 玩家受击时的全屏红色边缘暗角：通过单份 `egui::Mesh` 绘制，在 wgpu 与原生 Metal 后端表现一致。

use super::Overlay;
use egui::epaint::{Vertex, WHITE_UV};
use egui::{Color32, Id, LayerId, Mesh, Order, Pos2, Rect, Shape, TextureId};

/// 低于该阈值时不生成绘制图元，避免无意义上传。
const MIN_FLASH: f32 = 0.001;
/// 红色暗角边缘向内衰减的屏幕宽高比例（每侧 22%）。
const INSET_FRAC: f32 = 0.22;
/// 满强度时屏幕最外缘的最大不透明度（0..=255）。
const MAX_EDGE_ALPHA: f32 = 135.0;
/// 满强度时画面中央的轻柔红晕不透明度上限，保证视野清晰。
const MAX_CENTER_ALPHA: f32 = 22.0;
/// 受击暗角的纯红基色。
const HURT_RGB: (u8, u8, u8) = (205, 22, 22);

/// 按当前视口与受击强度构建单份 8 顶点暗角网格。
///
/// 使用默认字体图集（`TextureId::Managed(0)`）与 `WHITE_UV`，不依赖额外着色器或贴图槽位。
pub(super) fn build_hurt_mesh(screen: Rect, flash: f32) -> Option<Mesh> {
    if !flash.is_finite() || flash <= MIN_FLASH || screen.width() <= 0.0 || screen.height() <= 0.0 {
        return None;
    }
    let strength = flash.clamp(0.0, 1.0);
    let edge_alpha = (strength * MAX_EDGE_ALPHA).round() as u8;
    let center_alpha = (strength * MAX_CENTER_ALPHA).round() as u8;
    if edge_alpha == 0 && center_alpha == 0 {
        return None;
    }
    let edge = Color32::from_rgba_unmultiplied(HURT_RGB.0, HURT_RGB.1, HURT_RGB.2, edge_alpha);
    let inner = Color32::from_rgba_unmultiplied(HURT_RGB.0, HURT_RGB.1, HURT_RGB.2, center_alpha);

    let dx = screen.width() * INSET_FRAC;
    let dy = screen.height() * INSET_FRAC;
    let (l, r, t, b) = (screen.left(), screen.right(), screen.top(), screen.bottom());
    let (il, ir, it, ib) = (l + dx, r - dx, t + dy, b - dy);

    let mut mesh = Mesh::with_texture(TextureId::default());
    let vert = |x: f32, y: f32, color: Color32| Vertex {
        pos: Pos2::new(x, y),
        uv: WHITE_UV,
        color,
    };
    mesh.vertices.extend_from_slice(&[
        vert(l, t, edge),
        vert(r, t, edge),
        vert(r, b, edge),
        vert(l, b, edge),
        vert(il, it, inner),
        vert(ir, it, inner),
        vert(ir, ib, inner),
        vert(il, ib, inner),
    ]);
    mesh.indices.extend_from_slice(&[
        0, 1, 5, 0, 5, 4, // 顶边
        1, 2, 6, 1, 6, 5, // 右边
        2, 3, 7, 2, 7, 6, // 底边
        3, 0, 4, 3, 4, 7, // 左边
        4, 5, 6, 4, 6, 7, // 中央轻晕
    ]);
    Some(mesh)
}

impl Overlay {
    /// 在三维画面之上、常驻 HUD 与菜单之下绘制受击红色暗角。
    pub(super) fn draw_hurt_veil(&self, ctx: &egui::Context, screen: Rect, flash: f32) {
        let Some(mesh) = build_hurt_mesh(screen, flash) else {
            return;
        };
        let layer = LayerId::new(Order::Background, Id::new("mw-hurt-veil"));
        ctx.layer_painter(layer).add(Shape::mesh(mesh));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_or_empty_inputs_produce_no_mesh() {
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(1280.0, 720.0));
        assert!(build_hurt_mesh(screen, 0.0).is_none());
        assert!(build_hurt_mesh(screen, 0.0005).is_none());
        assert!(build_hurt_mesh(screen, -0.5).is_none());
        assert!(build_hurt_mesh(screen, f32::NAN).is_none());
        assert!(
            build_hurt_mesh(Rect::from_min_size(Pos2::ZERO, egui::vec2(0.0, 100.0)), 1.0).is_none()
        );
    }

    #[test]
    fn mesh_has_expected_topology_texture_and_alpha_bounds() {
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let full = build_hurt_mesh(screen, 1.0).expect("满强度应生成暗角网格");
        assert_eq!(full.texture_id, TextureId::Managed(0));
        assert_eq!(full.vertices.len(), 8);
        assert_eq!(full.indices.len(), 30);

        let outer_a = full.vertices[0].color.a();
        let inner_a = full.vertices[4].color.a();
        assert_eq!(outer_a, MAX_EDGE_ALPHA as u8);
        assert_eq!(inner_a, MAX_CENTER_ALPHA as u8);
        assert!(inner_a <= 24 && inner_a < outer_a);

        let half = build_hurt_mesh(screen, 0.5).expect("半强度应生成暗角网格");
        assert!(half.vertices[0].color.a() > 0);
        assert!(half.vertices[0].color.a() < outer_a);
    }

    #[test]
    fn overlay_draws_hurt_veil_only_when_flash_is_active() {
        let overlay = Overlay::new(None);
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        let raw = || egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };

        let quiet = ctx.run_ui(raw(), |ui| overlay.draw_hurt_veil(ui.ctx(), screen, 0.0));
        assert!(quiet.shapes.is_empty(), "无受击强度时不应产出图元");

        let hit = ctx.run_ui(raw(), |ui| overlay.draw_hurt_veil(ui.ctx(), screen, 0.8));
        assert_eq!(hit.shapes.len(), 1, "受击时应产出单份暗角网格");
    }
}
