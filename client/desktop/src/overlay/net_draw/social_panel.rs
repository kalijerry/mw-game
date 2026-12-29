//! 好友列表与房主临时房间邀请码管理面板（E4 浮层卡片，不依赖外部中心账号平台）。

use super::super::theme_bridge::{
    modal_button, mono_font, paint_modal_card, semibold_font, HudPalette,
};
use super::NetHudState;
use egui::{Align2, Area, Id, Order, Pos2, Rect, Stroke, StrokeKind};
use mw_ui::i18n::{tr, tr_args};
use mw_ui::social::{FriendBook, InviteView};

/// 面板按钮提交给窗口循环的动作。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SocialCmd {
    AddFriend(String),
    RemoveFriend(String),
    GenerateInvite,
    RevokeInvite(String),
    RevokeAllInvites,
    CopyText(String),
}

/// 社交面板状态（挂在 [`NetHudState`] 上，避免改动 `overlay/init.rs` 与 `overlay/mod.rs`）。
#[derive(Default, Clone, Debug)]
pub struct SocialState {
    pub open: bool,
    pub friends: FriendBook,
    pub draft_friend: String,
    pub invites: Vec<InviteView>,
    pub is_host: bool,
    pub lan_open: bool,
    pub error: Option<String>,
    pub(crate) pending: Vec<SocialCmd>,
}

impl SocialState {
    /// 绘制好友列表与房主邀请码管理卡片。
    pub(super) fn draw(&mut self, ctx: &egui::Context, pal: &HudPalette, screen: Rect) {
        if !self.open {
            return;
        }
        let scrim = ctx.layer_painter(egui::LayerId::new(
            Order::Foreground,
            Id::new("mw-social-scrim"),
        ));
        scrim.rect_filled(screen, 0.0, pal.bg_scrim);

        let w = (screen.width() - 32.0).clamp(320.0, 440.0);
        let h = (screen.height() - 40.0).clamp(320.0, 450.0);
        let card = Rect::from_center_size(screen.center(), egui::vec2(w, h));
        let mut close = false;

        Area::new(Id::new("mw-social-panel"))
            .order(Order::Foreground)
            .fixed_pos(card.min)
            .show(ctx, |ui| {
                ui.set_min_size(card.size());
                let p = ui.painter().clone();
                paint_modal_card(&p, card, pal, pal.accent);
                p.text(
                    Pos2::new(card.left() + 18.0, card.top() + 24.0),
                    Align2::LEFT_CENTER,
                    tr("ui.social.title"),
                    semibold_font(ctx, 15.0),
                    pal.text_primary,
                );
                let close_r = Rect::from_min_size(
                    Pos2::new(card.right() - 74.0, card.top() + 12.0),
                    egui::vec2(58.0, 24.0),
                );
                if modal_button(ui, close_r, &tr("ui.social.close"), pal, false, false).clicked() {
                    close = true;
                }

                let content = Rect::from_min_max(
                    Pos2::new(card.left() + 16.0, card.top() + 44.0),
                    Pos2::new(card.right() - 16.0, card.bottom() - 14.0),
                );
                let mut y = self.draw_friends_section(ui, &p, pal, content);
                y += 10.0;
                p.line_segment(
                    [Pos2::new(content.left(), y), Pos2::new(content.right(), y)],
                    Stroke::new(1.0, pal.border_subtle),
                );
                y += 8.0;
                self.draw_invites_section(ui, &p, pal, content, y);

                p.text(
                    Pos2::new(content.left(), content.bottom() - 20.0),
                    Align2::LEFT_CENTER,
                    tr("ui.social.locator_hidden"),
                    egui::FontId::proportional(10.5),
                    pal.text_secondary,
                );
                p.text(
                    Pos2::new(content.left(), content.bottom() - 6.0),
                    Align2::LEFT_CENTER,
                    tr("ui.social.invite_note"),
                    egui::FontId::proportional(10.0),
                    pal.text_disabled,
                );
            });

        if close {
            self.open = false;
        }
    }

    fn draw_friends_section(
        &mut self,
        ui: &mut egui::Ui,
        p: &egui::Painter,
        pal: &HudPalette,
        content: Rect,
    ) -> f32 {
        let (online, total) = self.friends.counts();
        let hdr = tr_args(
            "ui.social.friends",
            &[
                ("online", &online.to_string()),
                ("total", &total.to_string()),
            ],
        );
        let mut y = content.top();
        p.text(
            Pos2::new(content.left(), y + 8.0),
            Align2::LEFT_CENTER,
            hdr,
            semibold_font(ui.ctx(), 12.5),
            pal.text_primary,
        );
        y += 22.0;

        let list_h = 116.0;
        let list_rect = Rect::from_min_size(
            Pos2::new(content.left(), y),
            egui::vec2(content.width(), list_h),
        );
        p.rect_filled(list_rect, pal.r1, pal.surface_recessed.gamma_multiply(0.6));
        p.rect_stroke(
            list_rect,
            pal.r1,
            Stroke::new(1.0, pal.border_subtle),
            StrokeKind::Inside,
        );

        let entries: Vec<_> = self.friends.entries().to_vec();
        if entries.is_empty() {
            p.text(
                list_rect.center(),
                Align2::CENTER_CENTER,
                tr("ui.social.friends_empty"),
                egui::FontId::proportional(11.5),
                pal.text_secondary,
            );
        } else {
            let mut ry = list_rect.top() + 4.0;
            for entry in entries.iter().take(4) {
                let row = Rect::from_min_size(
                    Pos2::new(list_rect.left() + 6.0, ry),
                    egui::vec2(list_rect.width() - 12.0, 24.0),
                );
                let dot_c = if entry.online {
                    pal.logistics
                } else {
                    pal.text_disabled
                };
                p.circle_filled(Pos2::new(row.left() + 8.0, row.center().y), 3.2, dot_c);
                let state_label = tr(if entry.online {
                    "ui.social.online"
                } else {
                    "ui.social.offline"
                });
                let text = format!("{}  ({state_label})", entry.name);
                p.text(
                    Pos2::new(row.left() + 18.0, row.center().y),
                    Align2::LEFT_CENTER,
                    text,
                    mono_font(11.5),
                    pal.text_primary,
                );
                let rm = Rect::from_min_size(
                    Pos2::new(row.right() - 50.0, row.top() + 2.0),
                    egui::vec2(48.0, 20.0),
                );
                if modal_button(ui, rm, &tr("ui.social.remove"), pal, false, false).clicked() {
                    self.pending
                        .push(SocialCmd::RemoveFriend(entry.name.clone()));
                }
                ry += 27.0;
            }
        }
        y += list_h + 6.0;

        let input_r = Rect::from_min_size(
            Pos2::new(content.left(), y),
            egui::vec2(content.width() - 74.0, 24.0),
        );
        ui.put(
            input_r,
            egui::TextEdit::singleline(&mut self.draft_friend)
                .hint_text(tr("ui.social.add_placeholder"))
                .desired_width(input_r.width()),
        );
        let add_r =
            Rect::from_min_size(Pos2::new(input_r.right() + 6.0, y), egui::vec2(68.0, 24.0));
        if modal_button(ui, add_r, &tr("ui.social.add"), pal, true, false).clicked() {
            let name = self.draft_friend.trim().to_owned();
            if !name.is_empty() {
                self.pending.push(SocialCmd::AddFriend(name));
            }
        }
        y += 28.0;
        if let Some(err) = &self.error {
            p.text(
                Pos2::new(content.left(), y + 5.0),
                Align2::LEFT_CENTER,
                err,
                egui::FontId::proportional(11.0),
                pal.danger,
            );
            y += 14.0;
        }
        y
    }
}

impl NetHudState {
    pub(crate) fn social_open(&self) -> bool {
        self.social.borrow().open
    }
}
