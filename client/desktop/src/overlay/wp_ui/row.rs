//! 路标管理列表的单行渲染（含勾选、颜色点、行内改名与操作按钮）。

use super::logic::{dim_label, row_distance};
use super::{WpAct, WpView};
use crate::overlay::map_waypoints::mark_color;
use crate::overlay::theme_bridge::{mono_font, HudPalette};
use egui::{Color32, FontId, Sense, Stroke, Ui};
use mw_mod_waypoints::{DimMark, GROUP_MAX, NAME_MAX};
use mw_ui::i18n::tr;

pub(super) struct RowCtx<'a> {
    pub groups: &'a [String],
    pub cur_dim: &'a str,
    pub player: (f64, f64),
    pub pal: &'a HudPalette,
}

pub(super) fn draw_row(
    ui: &mut Ui,
    st: &mut WpView,
    item: &DimMark,
    ctx: &RowCtx<'_>,
    acts: &mut Vec<WpAct>,
) {
    let RowCtx {
        groups,
        cur_dim,
        player,
        pal,
    } = *ctx;
    let key = (item.dim.clone(), item.mark.name.clone());
    let mut checked = st.picked.contains(&key);
    let editing_this = matches!(
        &st.editing,
        Some((d, old, _)) if d == &item.dim && old == &item.mark.name
    );
    let group_editing_this = matches!(
        &st.group_editing,
        Some((d, name, _)) if d == &item.dim && name == &item.mark.name
    );
    ui.horizontal(|ui| {
        if ui.checkbox(&mut checked, "").changed() {
            if checked {
                st.picked.insert(key.clone());
            } else {
                st.picked.remove(&key);
            }
        }
        let (dot_r, dot_resp) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::click());
        let fill = mark_color(item.mark.color, item.mark.death, pal);
        if item.mark.death {
            crate::overlay::map_draw::death_marker(ui.painter(), dot_r.center(), fill);
        } else if !item.mark.global {
            crate::overlay::map_draw::local_marker(ui.painter(), dot_r.center(), fill);
        } else {
            ui.painter().circle_filled(dot_r.center(), 5.5, fill);
        }
        if !item.mark.enabled {
            ui.painter()
                .circle_stroke(dot_r.center(), 6.5, Stroke::new(1.0, pal.text_disabled));
        }
        if dot_resp.clicked() {
            st.color_row = if st.color_row.as_ref() == Some(&key) {
                None
            } else {
                Some(key.clone())
            };
        }
        if editing_this {
            if let Some((_, _, draft)) = st.editing.as_mut() {
                let field = ui.add(
                    egui::TextEdit::singleline(draft)
                        .char_limit(NAME_MAX)
                        .desired_width(140.0),
                );
                if !field.has_focus() && !field.lost_focus() {
                    field.request_focus();
                }
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button(tr("desk.map.menu_ok")).clicked() || enter {
                    acts.push(WpAct::Rename {
                        dim: item.dim.clone(),
                        old: item.mark.name.clone(),
                        new: draft.clone(),
                    });
                }
                if ui.button(tr("desk.wp.cancel")).clicked() {
                    st.editing = None;
                }
            }
        } else {
            let name_color = if item.mark.enabled {
                pal.text_primary
            } else {
                pal.text_disabled
            };
            ui.label(
                egui::RichText::new(&item.mark.name)
                    .font(FontId::proportional(13.0))
                    .color(name_color),
            );
        }
        let scope_key = if item.mark.global {
            "desk.wp.scope_global"
        } else {
            "desk.wp.scope_local"
        };
        if ui
            .small_button(
                egui::RichText::new(tr(scope_key))
                    .font(FontId::proportional(10.5))
                    .color(if item.mark.global {
                        pal.accent
                    } else {
                        pal.text_secondary
                    }),
            )
            .clicked()
        {
            acts.push(WpAct::ToggleGlobal {
                dim: item.dim.clone(),
                name: item.mark.name.clone(),
                global: !item.mark.global,
            });
        }
        if !item.mark.group.is_empty() {
            ui.label(
                egui::RichText::new(format!("#{}", item.mark.group))
                    .font(FontId::proportional(10.5))
                    .color(pal.accent),
            );
        }
        ui.label(
            egui::RichText::new(format!("[{}]", dim_label(&item.dim)))
                .font(FontId::proportional(11.0))
                .color(pal.text_secondary),
        );
        let [x, y, z] = item.mark.pos;
        let dist = row_distance(item, cur_dim, player)
            .map_or_else(String::new, |d| format!(" · {d:.0} m"));
        ui.label(
            egui::RichText::new(format!("{x}, {y}, {z}{dist}"))
                .font(mono_font(11.0))
                .color(pal.text_secondary),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button(tr("desk.map.waypoint_del")).clicked() {
                acts.push(WpAct::Delete(vec![key.clone()]));
            }
            let toggle_key = if item.mark.enabled {
                "desk.wp.hide_btn"
            } else {
                "desk.wp.show_btn"
            };
            if ui.small_button(tr(toggle_key)).clicked() {
                acts.push(WpAct::ToggleEnable {
                    dim: item.dim.clone(),
                    name: item.mark.name.clone(),
                    on: !item.mark.enabled,
                });
            }
            if ui.small_button(tr("desk.wp.share_btn")).clicked() {
                acts.push(WpAct::RequestShare {
                    dim: item.dim.clone(),
                    name: item.mark.name.clone(),
                });
            }
            if ui.small_button(tr("desk.wp.group_btn")).clicked() {
                st.group_editing = if group_editing_this {
                    None
                } else {
                    Some((
                        item.dim.clone(),
                        item.mark.name.clone(),
                        item.mark.group.clone(),
                    ))
                };
            }
            if !editing_this && ui.small_button(tr("desk.map.menu_rename")).clicked() {
                st.editing = Some((
                    item.dim.clone(),
                    item.mark.name.clone(),
                    item.mark.name.clone(),
                ));
            }
            let same_dim = item.dim == cur_dim;
            if ui
                .add_enabled(same_dim, egui::Button::new(tr("desk.wp.focus_btn")).small())
                .clicked()
            {
                acts.push(WpAct::Focus {
                    dim: item.dim.clone(),
                    pos: item.mark.pos,
                });
            }
        });
    });
    if group_editing_this {
        let mut cancel_group = false;
        if let Some((_, _, draft)) = st.group_editing.as_mut() {
            ui.horizontal_wrapped(|ui| {
                ui.add_space(24.0);
                let field = ui.add(
                    egui::TextEdit::singleline(draft)
                        .char_limit(GROUP_MAX)
                        .hint_text(tr("desk.wp.group_hint"))
                        .desired_width(120.0),
                );
                if !field.has_focus() && !field.lost_focus() {
                    field.request_focus();
                }
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.small_button(tr("desk.wp.group_apply")).clicked() || enter {
                    acts.push(WpAct::SetGroup {
                        dim: item.dim.clone(),
                        name: item.mark.name.clone(),
                        group: draft.clone(),
                    });
                }
                if ui.small_button(tr("desk.wp.group_clear")).clicked() {
                    acts.push(WpAct::SetGroup {
                        dim: item.dim.clone(),
                        name: item.mark.name.clone(),
                        group: String::new(),
                    });
                }
                for g in groups {
                    if ui.small_button(g).clicked() {
                        acts.push(WpAct::SetGroup {
                            dim: item.dim.clone(),
                            name: item.mark.name.clone(),
                            group: g.clone(),
                        });
                    }
                }
                if ui.small_button(tr("desk.wp.cancel")).clicked() {
                    cancel_group = true;
                }
            });
        }
        if cancel_group {
            st.group_editing = None;
        }
    }
    if st.color_row.as_ref() == Some(&key) {
        ui.horizontal(|ui| {
            ui.add_space(24.0);
            for i in 0..8u8 {
                let (r, resp) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), Sense::click());
                ui.painter()
                    .rect_filled(r.shrink(1.5), 3.0, mark_color(i, false, pal));
                if item.mark.color == i {
                    ui.painter().rect_stroke(
                        r,
                        3.0,
                        Stroke::new(1.5, Color32::WHITE),
                        egui::StrokeKind::Inside,
                    );
                }
                if resp.clicked() {
                    acts.push(WpAct::SetColor {
                        dim: item.dim.clone(),
                        name: item.mark.name.clone(),
                        color: i,
                    });
                }
            }
        });
    }
}
