//! 全屏大地图左侧可折叠「领地与队伍」管理抽屉（从 `map_claims.rs` 拆出）。

use super::map_claims::TeamSummary;
use super::map_sidebar::MapCmd;
use super::theme_bridge::{mono_font, paint_hud_panel, semibold_font, HudPalette};
use super::Overlay;
use egui::{Align2, Area, FontId, Id, Order, Pos2, Rect};
use mw_ui::i18n::tr;

const DRAWER_W: f32 = 212.0;

impl Overlay {
    /// 计算左侧「领地与队伍」抽屉在屏幕上的矩形（用于防穿透点击判定）。
    pub(super) fn claims_drawer_rect(&self, map_rect: Rect) -> Option<Rect> {
        if map_rect.width() < 360.0 || map_rect.height() < 160.0 {
            return None;
        }
        let open = self.map.claims_drawer_open;
        let w = if open { DRAWER_W } else { 112.0 };
        let h = if open {
            (map_rect.height() - 16.0).min(316.0)
        } else {
            28.0
        };
        Some(Rect::from_min_size(
            Pos2::new(map_rect.left() + 8.0, map_rect.top() + 8.0),
            egui::vec2(w, h),
        ))
    }

    /// 绘制大地图左侧可折叠「领地与队伍」抽屉。
    pub(super) fn draw_claims_drawer(&self, ctx: &egui::Context, map_rect: Rect, pal: &HudPalette) {
        let Some(panel) = self.claims_drawer_rect(map_rect) else {
            return;
        };
        let open = self.map.claims_drawer_open;
        let view = self.claims.view();
        Area::new(Id::new("mw-map-claims"))
            .order(Order::Foreground)
            .fixed_pos(panel.min)
            .show(ctx, |ui| {
                ui.set_min_size(panel.size());
                let accent = if self.map.claim_edit {
                    pal.accent
                } else {
                    pal.vault
                };
                paint_hud_panel(ui.painter(), panel, pal, pal.r2, Some(accent));
                let hdr = Rect::from_min_size(panel.min, egui::vec2(panel.width(), 28.0));
                let tog = ui.allocate_rect(hdr, egui::Sense::click());
                ui.painter().text(
                    Pos2::new(panel.left() + 10.0, hdr.center().y),
                    Align2::LEFT_CENTER,
                    tr("desk.map.claims_title"),
                    semibold_font(ui.ctx(), 12.0),
                    pal.text_primary,
                );
                ui.painter().text(
                    Pos2::new(panel.right() - 10.0, hdr.center().y),
                    Align2::RIGHT_CENTER,
                    if open { "▾" } else { "▸" },
                    semibold_font(ui.ctx(), 12.0),
                    pal.text_secondary,
                );
                if tog.clicked() {
                    *self.map_sidebar_cmd.borrow_mut() = Some(MapCmd::ToggleClaimsDrawer);
                }
                if !open {
                    return;
                }
                let inner = Rect::from_min_max(
                    Pos2::new(panel.left() + 10.0, panel.top() + 32.0),
                    Pos2::new(panel.right() - 10.0, panel.bottom() - 8.0),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                    if let Some(team) = &view.team {
                        self.draw_team_body(ui, pal, team);
                    } else {
                        self.draw_no_team_body(ui, pal);
                    }
                });
            });
    }

    fn draw_no_team_body(&self, ui: &mut egui::Ui, pal: &HudPalette) {
        ui.label(
            egui::RichText::new(tr("desk.map.claims_no_team"))
                .size(11.5)
                .color(pal.text_secondary),
        );
        ui.add_space(4.0);
        let mut draft = self.claim_team_draft.borrow_mut();
        ui.add(
            egui::TextEdit::singleline(&mut *draft)
                .desired_width(DRAWER_W - 24.0)
                .hint_text(tr("desk.map.claims_team_hint")),
        );
        ui.add_space(4.0);
        let clean = draft.trim().to_owned();
        if ui
            .add_enabled(
                !clean.is_empty(),
                egui::Button::new(tr("desk.map.claims_create")),
            )
            .clicked()
        {
            *self.map_sidebar_cmd.borrow_mut() = Some(MapCmd::ClaimCmd(format!("/team {clean}")));
            draft.clear();
        }
    }

    fn draw_team_body(&self, ui: &mut egui::Ui, pal: &HudPalette, team: &TeamSummary) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(&team.name)
                    .font(semibold_font(ui.ctx(), 13.0))
                    .color(pal.text_primary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{}/{}", team.used, team.cap))
                        .font(mono_font(11.5))
                        .color(pal.accent),
                );
            });
        });
        ui.add_space(4.0);
        let pub_label = tr(if team.public {
            "desk.map.claims_public_on"
        } else {
            "desk.map.claims_public_off"
        });
        if ui.button(pub_label).clicked() {
            let next = if team.public { "off" } else { "on" };
            *self.map_sidebar_cmd.borrow_mut() =
                Some(MapCmd::ClaimCmd(format!("/team public {next}")));
        }
        ui.add_space(4.0);
        let edit_label = tr(if self.map.claim_edit {
            "desk.map.claims_edit_on"
        } else {
            "desk.map.claims_edit_off"
        });
        let edit_btn = egui::Button::new(egui::RichText::new(edit_label).color(
            if self.map.claim_edit {
                pal.text_on_accent
            } else {
                pal.text_primary
            },
        ))
        .fill(if self.map.claim_edit {
            pal.accent
        } else {
            pal.surface_elevated
        });
        if ui.add(edit_btn).clicked() {
            *self.map_sidebar_cmd.borrow_mut() = Some(MapCmd::ToggleClaimEdit);
        }
        if self.map.claim_edit {
            ui.label(
                egui::RichText::new(tr("desk.map.claims_edit_hint"))
                    .size(10.5)
                    .color(pal.accent),
            );
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.small_button(tr("desk.map.claims_here")).clicked() {
                *self.map_sidebar_cmd.borrow_mut() = Some(MapCmd::ClaimCmd("/claim".into()));
            }
            if ui.small_button(tr("desk.map.claims_unhere")).clicked() {
                *self.map_sidebar_cmd.borrow_mut() = Some(MapCmd::ClaimCmd("/unclaim".into()));
            }
        });
        ui.separator();
        ui.label(
            egui::RichText::new(tr("desk.map.claims_members"))
                .font(semibold_font(ui.ctx(), 11.0))
                .color(pal.text_secondary),
        );
        for &(pid, is_member) in team.members.iter().take(6) {
            let role = tr(if is_member {
                "desk.map.claims_role_member"
            } else {
                "desk.map.claims_role_guest"
            });
            ui.label(
                egui::RichText::new(format!("#{pid} · {role}"))
                    .font(FontId::monospace(11.0))
                    .color(pal.text_primary),
            );
        }
    }
}
