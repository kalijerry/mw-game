//! 「暮锻曜仪」俯视指挥台底部可点击工程工具坞与侧边工程队状态卡。
//!
//! 彻底移除裸 `egui::Frame::popup` 纯文字堆叠，统一接入 `HudPalette` 与等宽/半粗字体原语。
use super::dock::{CommandDockAction, CommandDockSnapshot};
use super::panel_widgets::{keep_toggle, keycap_button, mini_btn};
use super::Play;
use crate::overlay::theme_bridge::{mono_font, HudPalette};
use egui::{FontId, Rect, Stroke};
use mw_crew::MAX_LAYERS;
use mw_ui::i18n::{tr, tr_args};
use mw_ui::skin::Look;
use mw_ui::ConsoleAction as Do;

/// 可选快照快捷绘制入口。
pub(in crate::voxel_app) fn draw_opt(
    ctx: &egui::Context,
    look: Look,
    snap: Option<&CommandDockSnapshot>,
) -> Option<CommandDockAction> {
    draw_command_dock(ctx, look, snap?)
}

/// 纯函数绘制底部工程工具坞与侧边状态卡（便于离屏/无头测试验证暗/浅色主题）。
pub(in crate::voxel_app) fn draw_command_dock(
    ctx: &egui::Context,
    look: Look,
    snap: &CommandDockSnapshot,
) -> Option<CommandDockAction> {
    let pal = HudPalette::for_look(look);
    let mut out = None;

    // 底部固定工程工具坞
    egui::Area::new(egui::Id::new("command_dock"))
        .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -16.0])
        .interactable(true)
        .show(ctx, |ui| {
            let frame = egui::Frame::new()
                .fill(pal.surface_hud)
                .stroke(Stroke::new(1.0, pal.border_default))
                .corner_radius(pal.r2)
                .inner_margin(egui::Margin::symmetric(10, 7));
            let res = frame.show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                    let cap = snap.keycap(Do::Dig);
                    if keycap_button(ui, &pal, &tr("desk.cmd.dig"), cap, pal.danger) {
                        out = Some(CommandDockAction::Order(Do::Dig));
                    }
                    let cap = snap.keycap(Do::Fill);
                    if keycap_button(ui, &pal, &tr("desk.cmd.fill"), cap, pal.logistics) {
                        out = Some(CommandDockAction::Order(Do::Fill));
                    }
                    let cap = snap.keycap(Do::Level);
                    if keycap_button(ui, &pal, &tr("desk.cmd.level"), cap, pal.process) {
                        out = Some(CommandDockAction::Order(Do::Level));
                    }
                    let cap = snap.keycap(Do::CancelOrder);
                    if keycap_button(ui, &pal, &tr("desk.cmd.cancel"), cap, pal.power) {
                        out = Some(CommandDockAction::Order(Do::CancelOrder));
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
                    if mini_btn(ui, &pal, snap.keycap(Do::CutDown), 22.0) {
                        out = Some(CommandDockAction::Order(Do::CutDown));
                    }
                    let cut_txt = snap
                        .cut
                        .map_or_else(|| tr("desk.cmd.cut_all"), |y| format!("Y {y}"));
                    ui.label(
                        egui::RichText::new(cut_txt)
                            .font(mono_font(12.0))
                            .color(pal.fluid),
                    );
                    if mini_btn(ui, &pal, snap.keycap(Do::CutUp), 22.0) {
                        out = Some(CommandDockAction::Order(Do::CutUp));
                    }
                    if mini_btn(ui, &pal, snap.keycap(Do::CutReset), 22.0) {
                        out = Some(CommandDockAction::Order(Do::CutReset));
                    }
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(tr("desk.cmd.keep_lbl"))
                            .color(pal.text_secondary)
                            .size(11.5),
                    );
                    if keep_toggle(ui, &pal, snap.keeps) {
                        out = Some(CommandDockAction::Order(Do::KeepSite));
                    }
                    ui.add_space(6.0);
                    if mini_btn(ui, &pal, snap.keycap(Do::TopView), 24.0) {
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
            if pal.look != Look::Classic && r.width() > 4.0 {
                let inner = r.shrink(1.0);
                ui.painter().line_segment(
                    [inner.left_top(), inner.right_top()],
                    Stroke::new(1.0, pal.border_highlight),
                );
            }
        });

    // 侧边精简工程队状态卡
    egui::Area::new(egui::Id::new("command_crew_card"))
        .anchor(egui::Align2::LEFT_BOTTOM, [14.0, -78.0])
        .interactable(false)
        .show(ctx, |ui| {
            let panel = egui::Frame::new()
                .fill(pal.surface_hud)
                .stroke(Stroke::new(1.0, pal.border_default))
                .corner_radius(pal.r2)
                .inner_margin(egui::Margin::symmetric(10, 7));
            panel.show(ui, |ui| {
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
            &self.vui.ui.ui.settings.keys,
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
            keys: crate::voxel_app::command::dock::keycaps(&Default::default()),
        };
        for look in [Look::Dark, Look::Light, Look::Classic] {
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 720.0),
                )),
                ..Default::default()
            };
            let out = ctx.run_ui(raw, |root| {
                let _ = draw_command_dock(root.ctx(), look, &snap);
            });
            assert!(!out.shapes.is_empty());
        }
    }
}
