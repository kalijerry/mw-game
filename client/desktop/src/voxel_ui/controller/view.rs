//! 工厂控制器窗口的「暮锻曜仪」工控视图层（零裸 `egui::Window`）。

use super::{ItemNames, Panel};
use crate::gameui::GameUi;
use crate::voxel_ui::external_chrome::{
    c32, code_well_frame, console_button, segmented_pair, show_console_modal, status_strip, BtnTone,
};
use mw_program::Names;
use mw_ui::i18n::{tr, tr_args};
use mw_ui::tokens::ThemeTokens;
use mw_ui::UiAction;

impl Panel {
    /// 以「暮锻曜仪」工控模态呈现工厂控制器（暗/浅/经典三档一致）。
    pub(in crate::voxel_ui) fn draw(&mut self, ctx: &egui::Context, ui: &mut GameUi) {
        if self.pos.is_none() || !matches!(ui.ui.screen, mw_ui::Screen::External) {
            return;
        }
        let look = ui.ui.settings.look();
        let names = ItemNames::new(ui.items());
        let mut sounds = Vec::new();
        let keep_open = show_console_modal(
            ctx,
            "mw_controller_console",
            &tr("ui.controller.title"),
            look,
            548.0,
            |body, tokens, classic| {
                self.draw_body(body, &names, tokens, classic, &mut sounds);
            },
        );
        if !keep_open {
            sounds.push(mw_ui::UiSound::Back);
            ui.ui.close();
            ui.notify(UiAction::Closed);
        }
        ui.push_sounds(sounds);
    }

    fn draw_body(
        &mut self,
        ui: &mut egui::Ui,
        names: &dyn Names,
        tokens: &ThemeTokens,
        classic: bool,
        sounds: &mut Vec<mw_ui::UiSound>,
    ) {
        let parsed = self.parse(names);
        let missing = match &parsed {
            Ok(prog) => self.unmatched_labels(prog),
            Err(_) => Vec::new(),
        };

        ui.label(
            egui::RichText::new(tr("ui.controller.devices"))
                .strong()
                .size(12.5)
                .color(c32(tokens.text_secondary)),
        );
        if self.devices.is_empty() {
            ui.label(
                egui::RichText::new(tr("ui.controller.none"))
                    .size(12.0)
                    .color(c32(tokens.text_disabled)),
            );
        }
        code_well_frame(tokens, classic).show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("controller_devices")
                .max_height(112.0)
                .show(ui, |ui| {
                    for d in &mut self.devices {
                        let empty_warn = d.label.trim().is_empty() && !missing.is_empty();
                        ui.horizontal(|ui| {
                            let edit = ui.add(
                                egui::TextEdit::singleline(&mut d.label)
                                    .char_limit(mw_program::MAX_LABEL)
                                    .hint_text(tr("ui.controller.name_hint"))
                                    .desired_width(156.0),
                            );
                            if edit.changed() {
                                self.message = None;
                            }
                            let coord_tag = format!("[{}, {}, {}]", d.at.x, d.at.y, d.at.z);
                            egui::Frame::new()
                                .fill(c32(tokens.surface_base))
                                .stroke(egui::Stroke::new(1.0, c32(tokens.border_subtle)))
                                .corner_radius(if classic { 0.0 } else { 3.0 })
                                .inner_margin(egui::Margin::symmetric(5, 1))
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new(coord_tag)
                                            .monospace()
                                            .size(11.5)
                                            .color(c32(tokens.func_logistics.fg)),
                                    );
                                });
                            ui.label(
                                egui::RichText::new(&d.block)
                                    .size(12.0)
                                    .color(c32(tokens.text_primary)),
                            );
                            if empty_warn {
                                ui.label(
                                    egui::RichText::new(tr("ui.controller.unmatched_tag"))
                                        .size(11.0)
                                        .color(c32(tokens.func_danger.fg)),
                                );
                            }
                        });
                    }
                });
        });

        ui.add_space(6.0);
        let mut luau = self.luau;
        let (a, b) = segmented_pair(
            ui,
            tokens,
            classic,
            &tr("ui.controller.sentence"),
            "Luau",
            luau,
        );
        if a.clicked() {
            luau = false;
        }
        if b.clicked() {
            luau = true;
        }
        crate::sfx::push_egui_sound(sounds, &a, mw_ui::UiSound::Tab);
        crate::sfx::push_egui_sound(sounds, &b, mw_ui::UiSound::Tab);
        self.switch(luau, names);

        ui.add_space(4.0);
        code_well_frame(tokens, classic).show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("controller_program")
                .max_height(210.0)
                .show(ui, |ui| {
                    let edit = ui.add(
                        egui::TextEdit::multiline(&mut self.text)
                            .code_editor()
                            .char_limit(mw_program::MAX_TEXT)
                            .desired_rows(11)
                            .desired_width(f32::INFINITY),
                    );
                    if edit.changed() {
                        self.edited(names);
                    }
                });
        });

        ui.label(
            egui::RichText::new(tr(if self.luau {
                "ui.controller.help_luau"
            } else {
                "ui.controller.help_sentence"
            }))
            .size(11.5)
            .color(c32(tokens.text_secondary)),
        );

        ui.add_space(4.0);
        let (sem, status_text) = if let Some(error) = &self.setting_error {
            (tokens.func_danger, error.clone())
        } else if let Some(msg) = &self.message {
            let is_err = parsed.is_err() || !missing.is_empty();
            (
                if is_err {
                    tokens.func_danger
                } else {
                    tokens.func_logistics
                },
                msg.clone(),
            )
        } else {
            match &parsed {
                Ok(_) if missing.is_empty() => {
                    (tokens.func_logistics, tr("ui.controller.status_ok"))
                }
                Ok(_) => (
                    tokens.func_danger,
                    tr_args("ui.controller.missing", &[("names", &missing.join("、"))]),
                ),
                Err(e) => (tokens.func_danger, e.to_string()),
            }
        };
        status_strip(ui, classic, sem, &status_text);

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let save_resp = console_button(
                ui,
                &tr("ui.controller.save"),
                tokens,
                classic,
                BtnTone::Primary,
            );
            crate::sfx::push_egui_sound(sounds, &save_resp, mw_ui::UiSound::Click);
            if save_resp.clicked() {
                self.save(names);
            }
        });
    }
}
