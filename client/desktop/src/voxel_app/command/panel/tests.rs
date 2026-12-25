//! 指挥台工具坞的无头绘制测试。

use super::*;

#[test]
fn command_dock_renders_in_dark_and_light_looks() {
    let ctx = egui::Context::default();
    let snap = CommandDockSnapshot {
        marks: 2,
        area_size: Some([12, 8]),
        layers: 3,
        cut: Some(68),
        keeps: true,
        crew: mw_play::CrewStatusView {
            air_online: 2,
            ground_online: 1,
            remaining: 45,
            missing: vec![("木板".into(), 12)],
        },
        keys: crate::voxel_app::command::dock::keycaps(&Default::default()),
    };
    let raw = || egui::RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 720.0),
        )),
        ..Default::default()
    };
    for look in [Look::Dark, Look::Light, Look::Classic, Look::Glass] {
        let out = ctx.run_ui(raw(), |root| {
            let _ = draw_command_dock(root.ctx(), look, &snap);
        });
        assert!(!out.shapes.is_empty());
    }
    let def =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/default");
    let skin = GuiSkin::load(&ctx, std::slice::from_ref(&def), Some(&def));
    for look in [Look::Dark, Look::Light] {
        let out = ctx.run_ui(raw(), |root| {
            let _ = draw_command_dock_with_skin(root.ctx(), look, &snap, Some(&skin));
        });
        let textured = out
            .shapes
            .iter()
            .filter(|s| matches!(&s.shape, Shape::Mesh(m) if m.texture_id != egui::TextureId::default()))
            .count();
        assert!(
            textured >= 2,
            "look {look:?} missing panel_cockpit/hud mesh"
        );
    }
}
