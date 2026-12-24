//! 路标管理列表的分组筛选栏、隐私分享确认条、批量分组编辑器与收到的分享列表。

use super::logic::dim_label;
use super::{WpAct, WpView};
use crate::overlay::theme_bridge::{mono_font, HudPalette};
use crate::overlay::wp_share::SharedEntry;
use egui::{FontId, Ui};
use mw_mod_waypoints::GROUP_MAX;
use mw_ui::i18n::{tr, tr_args};

/// 绘制分组筛选条（点击同步更新 `map.group_filter`，与 `;` 快捷键一致）。
pub(super) fn draw_group_filter_bar(ui: &mut Ui, groups: &[String], active: &mut Option<String>) {
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(tr("desk.wp.group_label")).font(FontId::proportional(12.0)));
        if ui
            .selectable_label(active.is_none(), tr("desk.wp.group_all"))
            .clicked()
        {
            *active = None;
        }
        if !groups.is_empty()
            && ui
                .selectable_label(active.as_deref() == Some(""), tr("desk.wp.group_none"))
                .clicked()
        {
            *active = Some(String::new());
        }
        for g in groups {
            if ui
                .selectable_label(active.as_deref() == Some(g.as_str()), g)
                .clicked()
            {
                *active = Some(g.clone());
            }
        }
    });
}

/// 批量分组编辑器（展开在批量操作栏下方）。
pub(super) fn draw_batch_group_bar(
    ui: &mut Ui,
    st: &mut WpView,
    groups: &[String],
    picked: &[(String, String)],
    acts: &mut Vec<WpAct>,
) {
    ui.horizontal_wrapped(|ui| {
        let edit = ui.add(
            egui::TextEdit::singleline(&mut st.batch_group_draft)
                .char_limit(GROUP_MAX)
                .hint_text(tr("desk.wp.group_hint"))
                .desired_width(120.0),
        );
        st.batch_group_focused = edit.has_focus();
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if ui.button(tr("desk.wp.group_apply")).clicked() || enter {
            acts.push(WpAct::BatchGroup(
                picked.to_vec(),
                st.batch_group_draft.clone(),
            ));
        }
        if ui.button(tr("desk.wp.group_clear")).clicked() {
            acts.push(WpAct::BatchGroup(picked.to_vec(), String::new()));
        }
        for g in groups {
            if ui.small_button(g).clicked() {
                acts.push(WpAct::BatchGroup(picked.to_vec(), g.clone()));
            }
        }
    });
}

/// 隐私模式下点击分享时显示的内联确认条。
pub(super) fn draw_share_confirm(
    ui: &mut Ui,
    st: &WpView,
    pal: &HudPalette,
    acts: &mut Vec<WpAct>,
) {
    let Some((dim, name)) = &st.share_confirm else {
        return;
    };
    egui::Frame::new()
        .fill(pal.surface_recessed)
        .stroke(egui::Stroke::new(1.0, pal.danger))
        .corner_radius(pal.r1)
        .inner_margin(6.0)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(tr_args("desk.wp.share_privacy_warn", &[("name", name)]))
                        .font(FontId::proportional(12.0))
                        .color(pal.danger),
                );
                if ui.button(tr("desk.wp.share_confirm")).clicked() {
                    acts.push(WpAct::ConfirmShare {
                        dim: dim.clone(),
                        name: name.clone(),
                    });
                }
                if ui.button(tr("desk.wp.cancel")).clicked() {
                    acts.push(WpAct::CancelShare);
                }
            });
        });
}

/// 展开的「收到的分享」列表（接收方隐私模式开启时遮罩坐标）。
pub(super) fn draw_shared_inbox(
    ui: &mut Ui,
    inbox: &[SharedEntry],
    privacy: bool,
    pal: &HudPalette,
    acts: &mut Vec<WpAct>,
) {
    egui::Frame::new()
        .fill(pal.surface_recessed)
        .stroke(egui::Stroke::new(1.0, pal.accent))
        .corner_radius(pal.r1)
        .inner_margin(6.0)
        .show(ui, |ui| {
            if inbox.is_empty() {
                ui.label(
                    egui::RichText::new(tr("desk.wp.shared_empty"))
                        .font(FontId::proportional(12.0))
                        .color(pal.text_disabled),
                );
                return;
            }
            for (idx, entry) in inbox.iter().enumerate() {
                let wp = &entry.wp;
                let [x, y, z] = wp.pos;
                let sx = mw_ui::privacy::mask_text(privacy, x.to_string());
                let sy = mw_ui::privacy::mask_text(privacy, y.to_string());
                let sz = mw_ui::privacy::mask_text(privacy, z.to_string());
                let from = tr_args("desk.wp.shared_from", &[("id", &entry.sender.to_string())]);
                let grp = if wp.group.is_empty() {
                    String::new()
                } else {
                    format!(" #{}", wp.group)
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new(format!("{from} · {}{grp}", wp.name))
                            .font(FontId::proportional(12.0))
                            .color(pal.text_primary),
                    );
                    ui.label(
                        egui::RichText::new(format!("[{}] {sx}, {sy}, {sz}", dim_label(&wp.dim)))
                            .font(mono_font(11.0))
                            .color(pal.text_secondary),
                    );
                    if ui.small_button(tr("desk.wp.shared_add")).clicked() {
                        acts.push(WpAct::AcceptShared(idx));
                    }
                    if ui.small_button(tr("desk.wp.shared_dismiss")).clicked() {
                        acts.push(WpAct::DismissShared(idx));
                    }
                });
            }
        });
}
