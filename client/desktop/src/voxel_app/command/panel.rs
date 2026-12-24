//! 「暮锻曜仪」俯视指挥台底部可点击工程工具坞与侧边工程队状态卡。
//!
//! 彻底移除裸 `egui::Frame::popup` 纯文字堆叠，统一接入 `HudPalette` 与等宽/半粗字体原语。
use super::dock::{CommandDockAction, CommandDockSnapshot};
use super::panel_widgets::{keep_toggle, keycap_button, mini_btn};
use super::Play;
use crate::gameui::ACTIVE_GUI_SKIN_ID;
use crate::overlay::theme_bridge::{mono_font, HudPalette};
use egui::{FontId, Rect, Shape, Stroke, StrokeKind};
use mw_crew::MAX_LAYERS;
use mw_ui::i18n::{tr, tr_args};
use mw_ui::skin::Look;
use mw_uipaint::GuiSkin;
use std::sync::Arc;
use winit::keyboard::KeyCode as Key;

/// 将像素皮肤（或回退几何面板）置底绘制于内容之后，避免遮挡前景控件。
fn show_skinned_surface<R>(
    ui: &mut egui::Ui,
    pal: &HudPalette,
    skin: Option<&GuiSkin>,
    element: &str,
    margin: egui::Margin,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> (egui::InnerResponse<R>, bool) {
    let bg_idx = ui.painter().add(Shape::Noop);
    let res = egui::Frame::new()
        .inner_margin(margin)
        .show(ui, add_contents);
    let r = res.response.rect;
    let ppp = ui.ctx().pixels_per_point();
    if let Some(shape) = skin.and_then(|s| s.element_shape_for_look(r, element, pal.look, 2.0, ppp))
    {
        ui.painter().set(bg_idx, shape);
        (res, true)
    } else {
        ui.painter().set(
            bg_idx,
            Shape::Vec(vec![
                Shape::rect_filled(r, pal.r2, pal.surface_hud),
                Shape::rect_stroke(
                    r,
                    pal.r2,
                    Stroke::new(1.0, pal.border_default),
                    StrokeKind::Inside,
                ),
            ]),
        );
        (res, false)
    }
}

/// 可选快照快捷绘制入口。
pub(in crate::voxel_app) fn draw_opt(
    ctx: &egui::Context,
    look: Look,
    snap: Option<&CommandDockSnapshot>,
) -> Option<CommandDockAction> {
    draw_command_dock(ctx, look, snap?)
}

/// 纯函数绘制底部工程工具坞与侧边状态卡（自动读取当前材质包像素皮肤）。
pub(in crate::voxel_app) fn draw_command_dock(
    ctx: &egui::Context,
    look: Look,
    snap: &CommandDockSnapshot,
) -> Option<CommandDockAction> {
    let cached: Option<Arc<GuiSkin>> = ctx.data(|d| d.get_temp(egui::Id::new(ACTIVE_GUI_SKIN_ID)));
    draw_command_dock_with_skin(ctx, look, snap, cached.as_deref())
}

/// 显式传入材质包皮肤的指挥台绘制入口（便于无头测试验证 `panel_cockpit`/`panel_hud` 换肤与回退）。
pub(in crate::voxel_app) fn draw_command_dock_with_skin(
    ctx: &egui::Context,
    look: Look,
    snap: &CommandDockSnapshot,
    skin: Option<&GuiSkin>,
) -> Option<CommandDockAction> {
    let pal = HudPalette::for_look(look);
    let mut out = None;

    // 底部固定工程工具坞（接入 `panel_cockpit` 舱框皮肤）
    egui::Area::new(egui::Id::new("command_dock"))
        .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -16.0])
        .interactable(true)
        .show(ctx, |ui| {
            let margin = egui::Margin::symmetric(10, 7);
            let (res, skinned) =
                show_skinned_surface(ui, &pal, skin, "panel_cockpit", margin, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                        if keycap_button(ui, &pal, &tr("desk.cmd.dig"), "X", pal.danger) {
                            out = Some(CommandDockAction::Order(Key::KeyX));
                        }
                        if keycap_button(ui, &pal, &tr("desk.cmd.fill"), "F", pal.logistics) {
                            out = Some(CommandDockAction::Order(Key::KeyF));
                        }
                        if keycap_button(ui, &pal, &tr("desk.cmd.level"), "G", pal.process) {
                            out = Some(CommandDockAction::Order(Key::KeyG));
                        }
                        if keycap_button(ui, &pal, &tr("desk.cmd.cancel"), "C", pal.power) {
                            out = Some(CommandDockAction::Order(Key::KeyC));
                        }
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(tr("desk.cmd.layers_lbl"))
                                .color(pal.text_secondary)
                                .size(11.5),
                        );
                        if mini_btn(ui, &pal, "-", 24.0) && snap.layers > 1 {
                            out = Some(CommandDockAction::StepLayers(-1));
                        }
                        ui.label(
                            egui::RichText::new(format!("{}/{MAX_LAYERS}", snap.layers))
                                .font(mono_font(12.5))
                                .color(pal.text_primary),
                        );
                        if mini_btn(ui, &pal, "+", 24.0) && snap.layers < MAX_LAYERS {
                            out = Some(CommandDockAction::StepLayers(1));
                        }
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(tr("desk.cmd.cut_lbl"))
                                .color(pal.text_secondary)
                                .size(11.5),
                        );
                        if mini_btn(ui, &pal, "[", 22.0) {
                            out = Some(CommandDockAction::StepCut(-1));
                        }
                        let cut_txt = snap
                            .cut
                            .map_or_else(|| tr("desk.cmd.cut_all"), |y| format!("Y {y}"));
                        ui.label(
                            egui::RichText::new(cut_txt)
                                .font(mono_font(12.0))
                                .color(pal.fluid),
                        );
                        if mini_btn(ui, &pal, "]", 22.0) {
                            out = Some(CommandDockAction::StepCut(1));
                        }
                        if mini_btn(ui, &pal, "\\", 22.0) {
                            out = Some(CommandDockAction::ResetCut);
                        }
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(tr("desk.cmd.keep_lbl"))
                                .color(pal.text_secondary)
                                .size(11.5),
                        );
                        if keep_toggle(ui, &pal, snap.keeps) {
                            out = Some(CommandDockAction::ToggleKeepSites);
                        }
                        ui.add_space(6.0);
                        if mini_btn(ui, &pal, "V", 24.0) {
                            out = Some(CommandDockAction::ToggleTop);
                        }
                        if mini_btn(ui, &pal, "Esc", 34.0) {
                            out = Some(CommandDockAction::Close);
                        }
                    });
                });
            let r = res.response.rect;
            let bar = Rect::from_min_size(r.min, egui::vec2(2.5, r.height()));
            ui.painter().rect_filled(bar, 0.0, pal.accent);
            if !skinned && pal.look != Look::Classic && r.width() > 4.0 {
                let inner = r.shrink(1.0);
                ui.painter().line_segment(
                    [inner.left_top(), inner.right_top()],
                    Stroke::new(1.0, pal.border_highlight),
                );
            }
        });

    // 侧边精简工程队状态卡（接入 `panel_hud` 像素底板）
    egui::Area::new(egui::Id::new("command_crew_card"))
        .anchor(egui::Align2::LEFT_BOTTOM, [14.0, -78.0])
        .interactable(false)
        .show(ctx, |ui| {
            let margin = egui::Margin::symmetric(10, 7);
            let _ = show_skinned_surface(ui, &pal, skin, "panel_hud", margin, |ui| {
                ui.set_min_width(188.0);
                let count = snap.marks.to_string();
                let area_txt = match snap.area_size {
                    Some([w, d]) => tr_args(
                        "desk.command.sized",
                        &[
                            ("count", &count),
                            ("width", &w.to_string()),
                            ("depth", &d.to_string()),
                        ],
                    ),
                    None => tr_args("desk.command.marks", &[("count", &count)]),
                };
                ui.label(
                    egui::RichText::new(area_txt)
                        .font(mono_font(12.0))
                        .color(pal.text_primary),
                );
                let crew_line = tr_args(
                    "desk.cmd.crew_online",
                    &[
                        ("air", &snap.crew.air_online.to_string()),
                        ("ground", &snap.crew.ground_online.to_string()),
                        ("rem", &snap.crew.remaining.to_string()),
                    ],
                );
                ui.label(
                    egui::RichText::new(crew_line)
                        .font(FontId::proportional(11.5))
                        .color(pal.text_secondary),
                );
                if !snap.crew.missing.is_empty() {
                    let list: Vec<_> = snap
                        .crew
                        .missing
                        .iter()
                        .map(|(n, c)| format!("{n}×{c}"))
                        .collect();
                    ui.label(
                        egui::RichText::new(tr_args(
                            "desk.cmd.missing",
                            &[("list", &list.join(" "))],
                        ))
                        .font(mono_font(11.0))
                        .color(pal.danger),
                    );
                }
            });
        });

    out
}

impl Play {
    /// 组装当前帧指挥台工程工具坞快照（`None` 表示不在指挥视角）。
    pub(in crate::voxel_app) fn command_dock_snapshot(&self) -> Option<CommandDockSnapshot> {
        self.command.dock_snapshot(
            self.game.cutaway(),
            self.game.keeps_sites(),
            self.game.crew_status(),
        )
    }
}

#[cfg(test)]
mod tests {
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
        };
        let raw = || egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            ..Default::default()
        };
        for look in [Look::Dark, Look::Light, Look::Classic] {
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
}
