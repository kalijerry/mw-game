//! 新建路标弹窗（B 键）的绘制。

use super::logic::dim_label;
use super::{WpAct, WpPanel};
use crate::overlay::map_waypoints::mark_color;
use crate::overlay::theme_bridge::{mono_font, semibold_font, HudPalette};
use crate::overlay::Overlay;
use egui::{Align2, Area, Color32, FontId, Id, Order, Sense, Stroke};
use mw_mod_waypoints::{GROUP_MAX, NAME_MAX};
use mw_ui::i18n::tr;

const DIALOG_W: f32 = 340.0;

impl Overlay {
    /// 绘制居中的新建路标弹窗（B 键）。
    pub(in crate::overlay) fn draw_waypoint_create(&self, ctx: &egui::Context, pal: &HudPalette) {
        let groups = self.waypoints.groups();
        let mut view = self.wp_ui.view.borrow_mut();
        let WpPanel::Create(draft) = &mut view.panel else {
            return;
        };
        let screen = ctx.content_rect();
        let mut acts = Vec::new();
        let area = Area::new(Id::new("mw-wp-create"))
            .order(Order::Tooltip)
            .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(pal.surface_elevated)
                    .stroke(Stroke::new(1.5, pal.accent))
                    .corner_radius(pal.r2)
                    .inner_margin(14.0)
                    .show(ui, |ui| {
                        ui.set_width((DIALOG_W - 28.0).min((screen.width() - 40.0).max(200.0)));
                        ui.spacing_mut().item_spacing.y = 8.0;
                        ui.label(
                            egui::RichText::new(tr("desk.wp.create_title"))
                                .font(semibold_font(ui.ctx(), 15.0))
                                .color(pal.text_primary),
                        );
                        let [x, y, z] = draft.pos;
                        let loc = format!("{} · {x}, {y}, {z}", dim_label(&draft.dim));
                        ui.label(
                            egui::RichText::new(loc)
                                .font(mono_font(12.0))
                                .color(pal.text_secondary),
                        );
                        let field = ui.add(
                            egui::TextEdit::singleline(&mut draft.name)
                                .char_limit(NAME_MAX)
                                .hint_text(tr("desk.wp.name_hint"))
                                .desired_width(f32::INFINITY),
                        );
                        if !field.has_focus() && !field.lost_focus() {
                            field.request_focus();
                        }
                        let enter =
                            field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(tr("desk.wp.color_label"))
                                    .font(FontId::proportional(12.0))
                                    .color(pal.text_secondary),
                            );
                            for i in 0..8u8 {
                                let (r, resp) =
                                    ui.allocate_exact_size(egui::vec2(22.0, 22.0), Sense::click());
                                ui.painter().rect_filled(
                                    r.shrink(2.0),
                                    3.0,
                                    mark_color(i, false, pal),
                                );
                                if draft.color == i {
                                    ui.painter().rect_stroke(
                                        r,
                                        4.0,
                                        Stroke::new(2.0, Color32::WHITE),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                                if resp.clicked() {
                                    draft.color = i;
                                    draft.error = None;
                                }
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                egui::RichText::new(tr("desk.wp.group_label"))
                                    .font(FontId::proportional(12.0))
                                    .color(pal.text_secondary),
                            );
                            ui.add(
                                egui::TextEdit::singleline(&mut draft.group)
                                    .char_limit(GROUP_MAX)
                                    .hint_text(tr("desk.wp.group_hint"))
                                    .desired_width(140.0),
                            );
                            for g in &groups {
                                if ui.small_button(g).clicked() {
                                    draft.group = g.clone();
                                    draft.error = None;
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut draft.enabled, tr("desk.wp.show_on_map"));
                            ui.checkbox(&mut draft.global, tr("desk.wp.scope_global_check"));
                        });
                        if let Some(err) = &draft.error {
                            ui.label(
                                egui::RichText::new(err)
                                    .font(FontId::proportional(12.0))
                                    .color(pal.danger),
                            );
                        }
                        ui.horizontal(|ui| {
                            let ok = ui.button(tr("desk.wp.create_ok"));
                            let cancel = ui.button(tr("desk.wp.cancel"));
                            if ok.clicked() || enter {
                                acts.push(WpAct::Create(draft.clone()));
                            } else if cancel.clicked() {
                                acts.push(WpAct::CancelCreate);
                            }
                        });
                    });
            });
        drop(view);
        self.wp_ui.rect.set(Some(area.response.rect));
        self.wp_ui.acts.borrow_mut().append(&mut acts);
    }
}
