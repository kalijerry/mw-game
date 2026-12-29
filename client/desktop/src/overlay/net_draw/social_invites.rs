//! 房主临时房间邀请码区域的绘制（从 `social_panel.rs` 拆出控制单文件行数）。

use super::super::theme_bridge::{modal_button, mono_font, semibold_font, HudPalette};
use super::social_panel::{SocialCmd, SocialState};
use egui::{Align2, Pos2, Rect};
use mw_ui::i18n::{tr, tr_args};

impl SocialState {
    /// 绘制临时邀请码管理区块（仅房主且局域网已开放时可生成/吊销）。
    pub(super) fn draw_invites_section(
        &mut self,
        ui: &mut egui::Ui,
        p: &egui::Painter,
        pal: &HudPalette,
        content: Rect,
        mut y: f32,
    ) {
        p.text(
            Pos2::new(content.left(), y + 8.0),
            Align2::LEFT_CENTER,
            tr("ui.social.invites"),
            semibold_font(ui.ctx(), 12.5),
            pal.text_primary,
        );
        if self.is_host && self.lan_open {
            let gen_r = Rect::from_min_size(
                Pos2::new(content.right() - 166.0, y - 2.0),
                egui::vec2(84.0, 22.0),
            );
            let rev_all_r = Rect::from_min_size(
                Pos2::new(content.right() - 76.0, y - 2.0),
                egui::vec2(76.0, 22.0),
            );
            if modal_button(
                ui,
                gen_r,
                &tr("ui.social.invite_generate"),
                pal,
                true,
                false,
            )
            .clicked()
            {
                self.pending.push(SocialCmd::GenerateInvite);
            }
            if modal_button(
                ui,
                rev_all_r,
                &tr("ui.social.invite_revoke_all"),
                pal,
                false,
                false,
            )
            .clicked()
            {
                self.pending.push(SocialCmd::RevokeAllInvites);
            }
        }
        y += 26.0;
        if !self.is_host || !self.lan_open {
            p.text(
                Pos2::new(content.left(), y + 10.0),
                Align2::LEFT_CENTER,
                tr("ui.social.invites_host_only"),
                egui::FontId::proportional(11.5),
                pal.text_secondary,
            );
            return;
        }
        if self.invites.is_empty() {
            p.text(
                Pos2::new(content.left(), y + 10.0),
                Align2::LEFT_CENTER,
                tr("ui.social.invites_none"),
                egui::FontId::proportional(11.5),
                pal.text_secondary,
            );
            return;
        }
        let invites = self.invites.clone();
        for inv in invites.iter().take(4) {
            let row = Rect::from_min_size(
                Pos2::new(content.left(), y),
                egui::vec2(content.width(), 24.0),
            );
            p.rect_filled(row, pal.r1, pal.surface_recessed.gamma_multiply(0.55));
            let meta = tr_args(
                "ui.social.invite_meta",
                &[
                    ("secs", &inv.remaining_secs.to_string()),
                    ("uses", &inv.uses_left.to_string()),
                ],
            );
            p.text(
                Pos2::new(row.left() + 8.0, row.center().y),
                Align2::LEFT_CENTER,
                format!("{}   {meta}", inv.code),
                mono_font(11.5),
                pal.text_primary,
            );
            let copy_r = Rect::from_min_size(
                Pos2::new(row.right() - 102.0, row.top() + 2.0),
                egui::vec2(46.0, 20.0),
            );
            let rev_r = Rect::from_min_size(
                Pos2::new(row.right() - 50.0, row.top() + 2.0),
                egui::vec2(46.0, 20.0),
            );
            if modal_button(ui, copy_r, &tr("ui.social.invite_copy"), pal, false, false).clicked() {
                self.pending.push(SocialCmd::CopyText(inv.code.clone()));
            }
            if modal_button(ui, rev_r, &tr("ui.social.invite_revoke"), pal, false, false).clicked()
            {
                self.pending.push(SocialCmd::RevokeInvite(inv.code.clone()));
            }
            y += 28.0;
        }
    }
}
