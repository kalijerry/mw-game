//! 游戏内网页控制台配对卡片：在暂停菜单/联网界面展示本地端口、8 位配对码与过期倒计时，
//! 支持一键复制链接、复制配对码与重新签发配对码，无需翻查 stderr 日志。

use super::theme_bridge::{modal_button, mono_font, paint_modal_card, semibold_font, HudPalette};
use super::Overlay;
use egui::{Align2, Area, Id, Order, Pos2, Rect};
use mw_ui::i18n::{tr, tr_args};
use mw_ui::skin::Look;

/// 本机网页控制台只读状态与配对码快照（供暂停/联网面板渲染）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebConsoleStatus {
    /// 控制台访问链接（如 `http://127.0.0.1:8080/`）。
    pub url: String,
    /// 当前绑定的本地回环端口。
    pub port: u16,
    /// 网关服务是否处于运行态。
    pub running: bool,
    /// 最近签发的 8 位配对码（过期后为 `None`）。
    pub pair_code: Option<String>,
    /// 配对码剩余有效秒数（过期为 `0`）。
    pub expires_in_secs: u64,
}

/// 配对卡片本帧产生的瞬时动作。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum WebPairingCmd {
    CopyUrl(String),
    CopyCode(String),
    Reissue,
}

impl Overlay {
    /// 读取本机网页控制台只读状态；未启用 `MW_WEB_CONSOLE_PORT` 时返回 `None`。
    pub fn web_console_status(&self) -> Option<WebConsoleStatus> {
        self.web
            .as_ref()
            .map(super::web_console::WebConsole::status)
    }

    /// 重新签发本机网页控制台配对码并返回最新快照。
    pub fn reissue_web_pair_code(&mut self) -> Option<WebConsoleStatus> {
        self.web.as_mut()?.reissue_pair_code()
    }

    /// 暂停菜单或联网面板打开时绘制「暮锻曜仪」网页控制台配对卡片。
    pub fn draw_web_pairing_card(&self, ctx: &egui::Context, look: Look) {
        let Some(status) = self.web_console_status() else {
            return;
        };
        let pal = HudPalette::for_look(look);
        let screen = ctx.content_rect();
        let card_w = 248.0_f32.min((screen.width() - 24.0).max(196.0));
        let card_h = 186.0;
        // 桌面宽屏停靠于居中暂停菜单右侧；窄屏落于右下角，避免覆盖主菜单按钮。
        let right_of_menu = screen.center().x + 172.0;
        let x = if right_of_menu + card_w + 12.0 <= screen.right() {
            right_of_menu
        } else {
            (screen.right() - card_w - 12.0).max(12.0)
        };
        let y = if right_of_menu + card_w + 12.0 <= screen.right() {
            (screen.center().y - card_h * 0.5).max(12.0)
        } else {
            (screen.bottom() - card_h - 12.0).max(12.0)
        };
        let card = Rect::from_min_size(Pos2::new(x, y), egui::vec2(card_w, card_h));

        Area::new(Id::new("mw-web-pairing-card"))
            .order(Order::Foreground)
            .fixed_pos(card.min)
            .show(ctx, |ui| {
                ui.set_min_size(card.size());
                let p = ui.painter();
                let bar = if status.running {
                    pal.logistics
                } else {
                    pal.danger
                };
                paint_modal_card(p, card, &pal, bar);

                // 标题与运行态芯片。
                p.text(
                    Pos2::new(card.left() + 14.0, card.top() + 20.0),
                    Align2::LEFT_CENTER,
                    tr("desk.web.title"),
                    semibold_font(p.ctx(), 13.5),
                    pal.text_primary,
                );
                let state_txt = if status.running {
                    let port_shown = mw_ui::privacy::mask_port(self.privacy, status.port);
                    tr_args("desk.web.running", &[("port", &port_shown)])
                } else {
                    tr("desk.web.stopped")
                };
                p.text(
                    Pos2::new(card.right() - 14.0, card.top() + 20.0),
                    Align2::RIGHT_CENTER,
                    state_txt,
                    mono_font(10.5),
                    bar,
                );

                // 本地地址。
                let url_shown = mw_ui::privacy::mask_addr(self.privacy, &status.url);
                p.text(
                    Pos2::new(card.left() + 14.0, card.top() + 42.0),
                    Align2::LEFT_CENTER,
                    url_shown,
                    mono_font(11.0),
                    pal.text_secondary,
                );

                // 内凹配对码读数框 + 过期倒计时。
                let code_box = Rect::from_min_size(
                    Pos2::new(card.left() + 14.0, card.top() + 56.0),
                    egui::vec2(card_w - 28.0, 40.0),
                );
                p.rect_filled(code_box, pal.r2, pal.surface_recessed);
                let code_str = status.pair_code.as_deref().unwrap_or("--------");
                p.text(
                    Pos2::new(code_box.left() + 10.0, code_box.center().y),
                    Align2::LEFT_CENTER,
                    code_str,
                    mono_font(17.0),
                    if status.pair_code.is_some() {
                        pal.accent
                    } else {
                        pal.text_disabled
                    },
                );
                let ttl_txt = if status.expires_in_secs > 0 {
                    format!(
                        "{:02}:{:02}",
                        status.expires_in_secs / 60,
                        status.expires_in_secs % 60
                    )
                } else {
                    tr("desk.web.expired")
                };
                p.text(
                    Pos2::new(code_box.right() - 10.0, code_box.center().y),
                    Align2::RIGHT_CENTER,
                    ttl_txt,
                    mono_font(11.0),
                    if status.expires_in_secs > 30 {
                        pal.text_secondary
                    } else {
                        pal.danger
                    },
                );

                // 第一行：复制链接 / 复制配对码。
                let gap = 8.0;
                let half_w = (card_w - 28.0 - gap) * 0.5;
                let row1_y = card.top() + 106.0;
                let copy_url_r = Rect::from_min_size(
                    Pos2::new(card.left() + 14.0, row1_y),
                    egui::vec2(half_w, 30.0),
                );
                let copy_code_r = Rect::from_min_size(
                    Pos2::new(copy_url_r.right() + gap, row1_y),
                    egui::vec2(half_w, 30.0),
                );
                if modal_button(ui, copy_url_r, &tr("desk.web.copy_url"), &pal, false, false)
                    .clicked()
                {
                    *self.web_pairing_cmd.borrow_mut() =
                        Some(WebPairingCmd::CopyUrl(status.url.clone()));
                }
                if modal_button(
                    ui,
                    copy_code_r,
                    &tr("desk.web.copy_code"),
                    &pal,
                    status.pair_code.is_some(),
                    false,
                )
                .clicked()
                {
                    if let Some(code) = status.pair_code.clone() {
                        *self.web_pairing_cmd.borrow_mut() = Some(WebPairingCmd::CopyCode(code));
                    }
                }

                // 第二行：重新签发配对码。
                let reissue_r = Rect::from_min_size(
                    Pos2::new(card.left() + 14.0, row1_y + 38.0),
                    egui::vec2(card_w - 28.0, 30.0),
                );
                if modal_button(ui, reissue_r, &tr("desk.web.reissue"), &pal, false, false)
                    .clicked()
                {
                    *self.web_pairing_cmd.borrow_mut() = Some(WebPairingCmd::Reissue);
                }
            });
    }

    /// 执行本帧网页控制台配对卡片触发的按钮操作，返回提示消息。
    pub fn apply_web_pairing_cmd(&mut self) -> Option<String> {
        let cmd = self.web_pairing_cmd.borrow_mut().take()?;
        match cmd {
            WebPairingCmd::CopyUrl(url) => {
                self.clipboard = Some(url);
                Some(tr("desk.web.copied_url"))
            }
            WebPairingCmd::CopyCode(code) => {
                self.clipboard = Some(code);
                Some(tr("desk.web.copied_code"))
            }
            WebPairingCmd::Reissue => self.reissue_web_pair_code().map(|s| {
                tr_args(
                    "desk.web.reissued",
                    &[("code", s.pair_code.as_deref().unwrap_or(""))],
                )
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::web_console::WebConsole;

    #[test]
    fn web_console_status_and_reissue_expose_8_char_code_and_ttl() {
        let mut overlay = Overlay::new(None);
        overlay.web = Some(WebConsole::start_for_test());
        let st = overlay.web_console_status().expect("web console active");
        assert!(st.running);
        assert!(st.port > 0);
        assert!(st.url.starts_with("http://127.0.0.1:"));
        let first = st.pair_code.clone().expect("initial code");
        assert_eq!(first.len(), 8);
        assert!(st.expires_in_secs > 0 && st.expires_in_secs <= 300);

        let next = overlay.reissue_web_pair_code().expect("reissued");
        let second = next.pair_code.expect("new code");
        assert_eq!(second.len(), 8);
        assert_ne!(first, second);
    }
}
