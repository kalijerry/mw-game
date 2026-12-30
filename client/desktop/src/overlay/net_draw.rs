//! 联机叠加界面：右上角状态徽标、`Tab` 统一表格玩家列表、方位指示条、好友邀请面板与断线弹窗。

mod api;
mod locator_bar;
mod social_invites;
mod social_panel;
pub use social_panel::{SocialCmd, SocialState};
use std::cell::RefCell;

use super::stage::to_layout;
use super::theme_bridge::{
    modal_button, mono_font, paint_hud_panel, paint_modal_card, semibold_font, HudPalette,
};
use super::Overlay;
use egui::{Align2, Area, Color32, Id, Order, Painter, Pos2, Rect};
use mw_hudlayout::{Layer, Stage};
use mw_ui::i18n::{tr, tr_args};

/// 联机弹窗按钮产生的动作，由窗口循环每帧取走处理。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetAction {
    /// 立即重置退避并重新连接服务端。
    Reconnect,
    /// 断开连接并返回标题界面。
    ReturnToTitle,
}

/// 联机状态徽标语义分类，决定显示配色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetBadgeKind {
    Connecting,
    Connected,
    Reconnecting,
    Disconnected,
}

/// 联机 HUD 所需的精简状态快照。
#[derive(Clone, Debug)]
pub struct NetHudState {
    pub kind: NetBadgeKind,
    pub label: String,
    pub detail: Option<String>,
    pub players: Vec<(u64, String)>,
    pub revision: u64,
    pub show_modal: bool,
    /// 本机最近一次测得的往返延迟（毫秒）。
    pub self_rtt_ms: Option<u32>,
    /// 服务端 `locatorBar` 游戏规则是否开启（默认开启）。
    pub locator_enabled: bool,
    /// 客户端设置里是否开启玩家方位指示条（默认开启）。
    pub show_locator_bar: bool,
    /// 同维度其他玩家的方位采样（含潜行与隐匿标志）。
    pub locator_samples: Vec<mw_ui::locator_bar::LocatorSample>,
    /// 好友列表与房主临时邀请码面板状态。
    pub social: RefCell<SocialState>,
}

impl NetHudState {
    pub fn connecting() -> Self {
        Self {
            kind: NetBadgeKind::Connecting,
            label: tr("desk.net.connecting"),
            detail: None,
            players: Vec::new(),
            revision: 0,
            show_modal: false,
            self_rtt_ms: None,
            locator_enabled: true,
            show_locator_bar: true,
            locator_samples: Vec::new(),
            social: RefCell::new(SocialState::default()),
        }
    }

    pub(super) fn color(&self, pal: &HudPalette) -> Color32 {
        match self.kind {
            NetBadgeKind::Connecting => pal.power,
            NetBadgeKind::Connected => pal.logistics,
            NetBadgeKind::Reconnecting => pal.accent,
            NetBadgeKind::Disconnected => pal.danger,
        }
    }
}

impl Overlay {
    pub fn set_net_status(
        &mut self,
        kind: NetBadgeKind,
        text: String,
        detail: Option<String>,
        show_modal: bool,
    ) {
        let state = self.net.get_or_insert_with(NetHudState::connecting);
        state.kind = kind;
        state.label = text;
        state.detail = detail;
        state.show_modal = show_modal;
    }

    pub fn set_net_roster(&mut self, revision: u64, players: Vec<(u64, String)>) {
        let state = self.net.get_or_insert_with(NetHudState::connecting);
        state.revision = revision;
        state.players = players;
        // 本地和远程共用后台会话的名单。只在收到名单时提取一次非空名字。
        let names = &mut self.chat.names.players;
        names.clear();
        names.extend(
            state
                .players
                .iter()
                .filter(|(_, n)| !n.is_empty())
                .map(|(_, n)| n.clone()),
        );
        let social = state.social.get_mut();
        if social.open {
            social.friends.sync_online(names);
        }
    }

    /// 聊天里称呼一名玩家：名单里的名字，名单上没有就用编号。
    pub fn player_name(&self, id: u64) -> String {
        let rows = self.net.iter().flat_map(|n| n.players.iter());
        rows.into_iter()
            .find(|(p, name)| *p == id && !name.is_empty())
            .map(|(_, name)| name.clone())
            .unwrap_or_else(|| tr_args("desk.net.player_row", &[("id", &id.to_string())]))
    }

    pub fn take_net_action(&mut self) -> Option<NetAction> {
        self.net_action.borrow_mut().take()
    }

    /// 切换联机弹窗按钮焦点。
    pub fn toggle_net_focus(&self) {
        self.net_focus.set(!self.net_focus.get());
    }

    /// 触发当前聚焦的联机弹窗按钮（默认「立即重连」）。
    pub fn confirm_net_focus(&self) -> NetAction {
        if self.net_focus.get() {
            NetAction::ReturnToTitle
        } else {
            NetAction::Reconnect
        }
    }

    /// 右上角联机状态徽标（语义圆点 + 等宽文字，登记至 `Stage`）。
    pub(super) fn draw_net_badge(
        &self,
        p: &Painter,
        stage: &mut Stage,
        pal: &HudPalette,
        screen: Rect,
        y: f32,
    ) -> f32 {
        let Some(net) = &self.net else {
            return y;
        };
        let color = net.color(pal);
        let galley = p.layout_no_wrap(net.label.clone(), mono_font(11.5), pal.text_primary);
        let pad_x = 8.0;
        let pad_y = 3.0;
        let dot_w = 10.0;
        let w = galley.size().x + dot_w + pad_x * 2.0;
        let h = galley.size().y + pad_y * 2.0;
        let outer = Rect::from_min_size(Pos2::new(screen.right() - 12.0 - w, y), egui::vec2(w, h));
        paint_hud_panel(p, outer, pal, pal.r1, None);
        p.circle_filled(
            Pos2::new(outer.left() + pad_x + 2.5, outer.center().y),
            3.0,
            color,
        );
        p.galley(
            Pos2::new(outer.left() + pad_x + dot_w, outer.top() + pad_y),
            galley,
            pal.text_primary,
        );
        stage.reserve("net_badge", Layer::Hud, to_layout(outer));
        outer.bottom() + 5.0
    }

    pub(super) fn draw_net_overlays(
        &self,
        ctx: &egui::Context,
        p: &Painter,
        pal: &HudPalette,
        screen: Rect,
    ) {
        let Some(net) = &self.net else {
            return;
        };
        if self.show_players && !net.show_modal && !net.social_open() {
            self.draw_players(p, pal, screen, net);
        }
        if net.social_open() && !net.show_modal {
            net.social.borrow_mut().draw(ctx, pal, screen);
        }
        if net.show_modal {
            self.draw_net_modal(ctx, pal, screen, net);
        }
    }

    fn draw_net_modal(
        &self,
        ctx: &egui::Context,
        pal: &HudPalette,
        screen: Rect,
        net: &NetHudState,
    ) {
        let scrim = ctx.layer_painter(egui::LayerId::new(
            Order::Foreground,
            Id::new("mw-net-scrim"),
        ));
        scrim.rect_filled(screen, 0.0, pal.bg_scrim);

        let title = if net.kind == NetBadgeKind::Disconnected {
            tr("desk.net.modal_disconnected")
        } else {
            tr("desk.net.modal_reconnecting")
        };
        let top_bar = if net.kind == NetBadgeKind::Disconnected {
            pal.danger
        } else {
            pal.accent
        };
        let card_w = (screen.width() - 32.0).clamp(250.0, 390.0);
        let card_h = if net.detail.is_some() { 168.0 } else { 136.0 };
        let card = Rect::from_center_size(screen.center(), egui::vec2(card_w, card_h));
        let focus_title = self.net_focus.get();

        Area::new(Id::new("mw-net-modal"))
            .order(Order::Foreground)
            .fixed_pos(card.min)
            .show(ctx, |ui| {
                ui.set_min_size(card.size());
                let p = ui.painter();
                paint_modal_card(p, card, pal, top_bar);
                p.text(
                    Pos2::new(card.center().x, card.top() + 30.0),
                    Align2::CENTER_CENTER,
                    title,
                    semibold_font(p.ctx(), 16.0),
                    pal.text_primary,
                );
                if let Some(detail) = &net.detail {
                    let g = p.layout(
                        detail.clone(),
                        mono_font(12.0),
                        pal.text_secondary,
                        card_w - 40.0,
                    );
                    let pos = Pos2::new(card.center().x - g.size().x * 0.5, card.top() + 56.0);
                    p.galley(pos, g, pal.text_secondary);
                }
                let gap = 12.0;
                let bw = (card_w - 48.0 - gap) * 0.5;
                let bh = 34.0;
                let by = card.bottom() - bh - 18.0;
                let btn_reconnect =
                    Rect::from_min_size(Pos2::new(card.left() + 24.0, by), egui::vec2(bw, bh));
                let btn_title = Rect::from_min_size(
                    Pos2::new(btn_reconnect.right() + gap, by),
                    egui::vec2(bw, bh),
                );
                if modal_button(
                    ui,
                    btn_reconnect,
                    &tr("desk.net.btn_reconnect"),
                    pal,
                    true,
                    !focus_title,
                )
                .clicked()
                {
                    *self.net_action.borrow_mut() = Some(NetAction::Reconnect);
                }
                if modal_button(
                    ui,
                    btn_title,
                    &tr("desk.net.btn_title"),
                    pal,
                    false,
                    focus_title,
                )
                .clicked()
                {
                    *self.net_action.borrow_mut() = Some(NetAction::ReturnToTitle);
                }
            });
    }
}
