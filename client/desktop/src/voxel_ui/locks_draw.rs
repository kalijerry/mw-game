//! 容器锁授权侧栏卡片的「暮锻曜仪」绘制实现（零裸 `egui::Window`）。

use mw_play::{lock_ops::*, ContainerOp, LockWindow};
use mw_ui::i18n::{tr, tr_args};
use mw_ui::skin::Look;
use mw_ui::UiSound;

fn c32(c: mw_ui::draw::Color) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(c.0, c.1, c.2, c.3)
}

/// 根据视口宽度计算紧贴主窗右侧的安全停靠坐标，窄屏自动贴右边内缩避免裁切。
pub(super) fn drawer_anchor(content: egui::Rect, card_w: f32) -> egui::Pos2 {
    let margin = 10.0;
    let center_half = (content.width() * 0.24).clamp(160.0, 260.0);
    let ideal_x = content.center().x + center_half + 10.0;
    let max_x = (content.right() - card_w - margin).max(content.left() + margin);
    let x = ideal_x.min(max_x).max(content.left() + margin);
    let y = (content.top() + 56.0).min((content.bottom() - 240.0).max(content.top() + 12.0));
    egui::pos2(x, y)
}

/// 紧凑方向权限 Toggle 开关（视觉与 S04 Switch 一致）。
fn port_toggle(
    ui: &mut egui::Ui,
    label: &str,
    on: bool,
    tokens: &mw_ui::tokens::ThemeTokens,
    classic: bool,
) -> egui::Response {
    let desired = egui::vec2(88.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
    let bg = if on {
        c32(tokens.accent_primary.bg)
    } else {
        c32(tokens.surface_recessed)
    };
    let stroke_c = if resp.hovered() || on {
        c32(tokens.accent_primary.fg)
    } else {
        c32(tokens.border_subtle)
    };
    let cr = if classic { 0.0 } else { 4.0 };
    let p = ui.painter();
    p.rect(
        rect,
        cr,
        bg,
        egui::Stroke::new(1.0, stroke_c),
        egui::StrokeKind::Inside,
    );
    let pill = egui::Rect::from_min_size(
        egui::pos2(rect.right() - 26.0, rect.center().y - 6.0),
        egui::vec2(22.0, 12.0),
    );
    p.rect_filled(
        pill,
        if classic { 0.0 } else { 6.0 },
        if on {
            c32(tokens.accent_primary.fg)
        } else {
            c32(tokens.border_default)
        },
    );
    let knob_x = if on {
        pill.right() - 6.0
    } else {
        pill.left() + 6.0
    };
    p.circle_filled(
        egui::pos2(knob_x, pill.center().y),
        4.5,
        c32(tokens.text_primary),
    );
    p.text(
        egui::pos2(rect.left() + 7.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(11.5),
        c32(if on {
            tokens.text_primary
        } else {
            tokens.text_secondary
        }),
    );
    resp
}

pub(super) fn controls(
    ctx: &egui::Context,
    access: &LockWindow,
    look: Look,
    input: &mut String,
    sounds: &mut Vec<UiSound>,
) -> Option<ContainerOp> {
    let tokens = look.tokens();
    let classic = look == Look::Classic;
    let card_w = 212.0_f32.min((ctx.content_rect().width() - 16.0).max(172.0));
    let pos = drawer_anchor(ctx.content_rect(), card_w);
    let mut action = None;
    let mut submit = |kind, count| {
        action = Some(ContainerOp {
            kind,
            slot: 0,
            count,
        })
    };

    let frame = egui::Frame::new()
        .fill(c32(tokens.surface_base.with_alpha(244)))
        .stroke(egui::Stroke::new(1.5, c32(tokens.border_default)))
        .corner_radius(if classic { 0 } else { 8 })
        .inner_margin(egui::Margin::same(10))
        .shadow(egui::Shadow {
            offset: [0, 3],
            blur: if classic { 0 } else { 10 },
            spread: 0,
            color: egui::Color32::from_black_alpha(if classic { 0 } else { 90 }),
        });

    egui::Area::new(egui::Id::new("mw-lock-drawer"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.set_width(card_w - 20.0);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(tr("ui.lock.title"))
                            .strong()
                            .color(c32(tokens.accent_primary.fg)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let key = if access.locked() {
                            "ui.lock.state.on"
                        } else {
                            "ui.lock.state.off"
                        };
                        let col = if access.locked() {
                            tokens.func_logistics.fg
                        } else {
                            tokens.text_secondary
                        };
                        ui.label(egui::RichText::new(tr(key)).small().color(c32(col)));
                    });
                });
                ui.label(
                    egui::RichText::new(tr_args(
                        "ui.lock.owner",
                        &[("id", &access.owner().to_string())],
                    ))
                    .small()
                    .color(c32(tokens.text_secondary)),
                );
                ui.separator();

                if !access.locked() {
                    ui.label(
                        egui::RichText::new(tr("ui.lock.need"))
                            .small()
                            .color(c32(tokens.text_secondary)),
                    );
                    let resp = ui.button(tr("ui.lock.install"));
                    crate::sfx::push_egui_sound(sounds, &resp, UiSound::Click);
                    if resp.clicked() {
                        submit(INSTALL, 1);
                    }
                    return;
                }

                ui.label(
                    egui::RichText::new(tr("ui.lock.players"))
                        .small()
                        .strong()
                        .color(c32(tokens.text_primary)),
                );
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(input)
                            .char_limit(10)
                            .desired_width(104.),
                    );
                    let id = input.parse::<u32>().ok().filter(|&id| {
                        id > 0 && u64::from(id) != access.owner() && !access.players().contains(&id)
                    });
                    let resp = ui.add_enabled(id.is_some(), egui::Button::new(tr("ui.lock.grant")));
                    crate::sfx::push_egui_sound(sounds, &resp, UiSound::Click);
                    if resp.clicked() {
                        if let Some(id) = id {
                            submit(GRANT_PLAYER, id);
                        }
                    }
                });
                egui::ScrollArea::vertical().max_height(88.).show_rows(
                    ui,
                    22.,
                    access.players().len(),
                    |ui, rows| {
                        for &id in &access.players()[rows] {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(format!("#{id}"))
                                        .monospace()
                                        .color(c32(tokens.text_primary)),
                                );
                                let resp = ui.small_button(tr("ui.lock.revoke"));
                                crate::sfx::push_egui_sound(sounds, &resp, UiSound::Click);
                                if resp.clicked() {
                                    submit(REVOKE_PLAYER, id);
                                }
                            });
                        }
                    },
                );
                ui.separator();
                ui.label(
                    egui::RichText::new(tr("ui.lock.devices"))
                        .small()
                        .strong()
                        .color(c32(tokens.text_primary)),
                );
                egui::Grid::new("lock_ports")
                    .num_columns(2)
                    .spacing([6.0, 4.0])
                    .show(ui, |ui| {
                        for (id, label) in (1..=7).zip([
                            "+X",
                            "−X",
                            "+Y",
                            "−Y",
                            "+Z",
                            "−Z",
                            tr("ui.lock.buffer").as_ref(),
                        ]) {
                            let allow = access.device(id);
                            let resp = port_toggle(ui, label, allow, tokens, classic);
                            if resp.clicked() {
                                let next = !allow;
                                sounds.push(UiSound::Toggle(next));
                                submit(if next { GRANT_DEVICE } else { REVOKE_DEVICE }, id);
                            }
                            if id % 2 == 0 {
                                ui.end_row();
                            }
                        }
                    });
                ui.add_space(4.0);
                let resp = ui.add(
                    egui::Button::new(
                        egui::RichText::new(tr("ui.lock.remove")).color(c32(tokens.func_danger.fg)),
                    )
                    .fill(c32(tokens.func_danger.bg)),
                );
                crate::sfx::push_egui_sound(sounds, &resp, UiSound::Click);
                if resp.clicked() {
                    submit(UNINSTALL, 1);
                }
            });
        });
    action
}
