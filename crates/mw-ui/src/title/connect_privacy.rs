//! 联机登录页的一键隐私切换按钮与地址栏脱敏展示辅助。

use super::connect::{ConnectPage, ADDR, PASSWORD, ROOM};
use crate::draw::{DrawList, Rect};
use crate::theme::PAD;
use crate::tokens::Breakpoint;
use crate::widgets::{draw_button, ButtonOptions, ButtonState, ButtonVariant};

/// 隐私模式开关按钮的固定宽高（留出足够空间给「记住登录」徽章）。
const PRIVACY_W: f32 = 86.0;
const PRIVACY_H: f32 = 20.0;

impl ConnectPage {
    /// 联机页顶栏右上角的隐私切换按钮区域。
    pub(super) fn privacy_rect(&self) -> Rect {
        let p = self.panel_rect();
        let right_offset = if self.is_remembered() { 96.0 } else { 0.0 };
        Rect::new(
            p.right() - PAD - right_offset - PRIVACY_W,
            p.y + 9.0,
            PRIVACY_W,
            PRIVACY_H,
        )
    }

    /// 按索引对联机输入框的展示文本脱敏：密码始终用 `*`，隐私模式下地址与房间码用固定占位。
    pub(super) fn masked_field_text(idx: usize, value: &str, privacy: bool) -> String {
        if idx == PASSWORD {
            "*".repeat(value.chars().count())
        } else if idx == ADDR || idx == ROOM {
            crate::privacy::mask_input(privacy, value)
        } else {
            value.to_owned()
        }
    }

    /// 绘制联机登录页右上角的「隐私：开/关」一键切换按钮。
    pub(super) fn draw_privacy_button(
        &self,
        out: &mut DrawList,
        privacy: bool,
        reduced: bool,
        bp: Breakpoint,
    ) {
        let r = self.privacy_rect();
        let key = if privacy {
            "ui.privacy.hide"
        } else {
            "ui.privacy.show"
        };
        let opts = ButtonOptions {
            variant: if privacy {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Ghost
            },
            state: ButtonState {
                hover: r.contains(self.pointer.0, self.pointer.1),
                active: privacy,
                ..ButtonState::default()
            },
            reduced_motion: reduced,
            breakpoint: bp,
            ..ButtonOptions::default()
        };
        draw_button(out, r, &crate::i18n::tr(key), &opts);
    }
}
