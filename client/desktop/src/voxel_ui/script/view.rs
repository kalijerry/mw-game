//! 筛选脚本窗口的「暮锻曜仪」工控视图层（零裸 `egui::Window` + 首批匹配物品预览行）。

use super::{Panel, MAX_SOURCE};
use crate::gameui::GameUi;
use crate::voxel_ui::external_chrome::{
    c32, code_well_frame, console_button, show_console_modal, status_strip, BtnTone,
};
use mw_items::ItemRegistry;
use mw_ui::i18n::{item_def_name, tr, tr_args};
use mw_ui::tokens::ThemeTokens;
use mw_ui::UiAction;

impl Panel {
    /// 以「暮锻曜仪」工控模态呈现管线筛选脚本窗口。
    pub(in crate::voxel_ui) fn draw(&mut self, ctx: &egui::Context, ui: &mut GameUi) {
        if self.target.is_none() || !matches!(ui.ui.screen, mw_ui::Screen::External) {
            return;
        }
        let look = ui.ui.settings.look();
        let items = ui.items();
        let mut done = false;
        let mut sounds = Vec::new();
        let keep_open = show_console_modal(
            ctx,
            "mw_script_console",
            &tr("ui.script.title"),
            look,
            548.0,
            |body, tokens, classic| {
                done = self.draw_body(body, items, tokens, classic, &mut sounds);
            },
        );
        if !keep_open {
            sounds.push(mw_ui::UiSound::Back);
        }
        if !keep_open || done {
            ui.ui.close();
            ui.notify(UiAction::Closed);
        }
        ui.push_sounds(sounds);
    }

    /// 返回是否该关窗。
    pub(super) fn draw_body(
        &mut self,
        ui: &mut egui::Ui,
        items: &ItemRegistry,
        tokens: &ThemeTokens,
        classic: bool,
        sounds: &mut Vec<mw_ui::UiSound>,
    ) -> bool {
        code_well_frame(tokens, classic).show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("filter_script")
                .max_height(240.0)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut self.text)
                            .code_editor()
                            .id(egui::Id::new("filter_script_source"))
                            .desired_rows(13)
                            .desired_width(f32::INFINITY),
                    );
                });
        });
        let used = self.text.len();
        let usage = tr_args(
            "ui.script.bytes",
            &[
                ("used", &used.to_string()),
                ("limit", &MAX_SOURCE.to_string()),
            ],
        );
        let meter = if used > MAX_SOURCE {
            usage
        } else {
            tr_args(
                "ui.script.remaining",
                &[
                    ("usage", &usage),
                    ("left", &(MAX_SOURCE - used).to_string()),
                ],
            )
        };
        ui.add(egui::Label::new(meter).wrap());
        ui.label(
            egui::RichText::new(tr("ui.script.help"))
                .size(11.5)
                .color(c32(tokens.text_secondary)),
        );

        ui.add_space(4.0);
        let (ok, status_text) = match self.check(items) {
            Ok(n) => (true, tr_args("ui.script.passes", &[("n", &n.to_string())])),
            Err(e) => (false, e),
        };
        let sem = if ok {
            tokens.func_logistics
        } else {
            tokens.func_danger
        };
        status_strip(ui, classic, sem, &status_text);

        // 首批匹配物品的微型图标色块预览行。
        if ok && !self.preview_items().is_empty() {
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(tr("ui.script.preview_label"))
                    .size(11.5)
                    .color(c32(tokens.text_secondary)),
            );
            ui.horizontal_wrapped(|ui| {
                for &id in self.preview_items() {
                    if (id.0 as usize) >= items.len() {
                        continue;
                    }
                    let def = items.get(id);
                    let swatch = mw_ui::draw::Color::rgb(def.color);
                    egui::Frame::new()
                        .fill(c32(tokens.surface_recessed))
                        .stroke(egui::Stroke::new(1.0, c32(tokens.border_subtle)))
                        .corner_radius(if classic { 0.0 } else { 3.0 })
                        .inner_margin(egui::Margin::symmetric(5, 2))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(10.0, 10.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().rect_filled(rect, 2.0, c32(swatch));
                                ui.label(
                                    egui::RichText::new(item_def_name(def))
                                        .size(11.5)
                                        .color(c32(tokens.text_primary)),
                                );
                            });
                        });
                }
            });
        }

        if let Some(message) = &self.message {
            ui.label(
                egui::RichText::new(message)
                    .size(12.0)
                    .color(c32(tokens.func_danger.fg)),
            );
        }

        ui.add_space(6.0);
        let mut done = false;
        ui.horizontal_wrapped(|ui| {
            let save = ui
                .add_enabled_ui(ok, |ui| {
                    console_button(ui, &tr("ui.script.save"), tokens, classic, BtnTone::Primary)
                })
                .inner;
            crate::sfx::push_egui_sound(sounds, &save, mw_ui::UiSound::Click);
            if save.clicked() {
                done = self.save(items);
            }
            let remove = console_button(
                ui,
                &tr("ui.script.remove"),
                tokens,
                classic,
                BtnTone::Danger,
            );
            crate::sfx::push_egui_sound(sounds, &remove, mw_ui::UiSound::Click);
            if remove.clicked() {
                self.remove();
                done = true;
            }
        });
        done
    }
}
