//! 联机登录页的「暮锻曜仪」绘制：前缀图标、房间码栏、记住登录徽章、协议分段器与中继地址栏。

use super::connect::{
    ConnectPage, FOCUS_ADVANCED, FOCUS_BACK, FOCUS_LOGIN, FOCUS_MODE, FOCUS_REGISTER, FOCUS_RELAY,
    HINTS, LABELS, MODES, PASSWORD,
};
use crate::draw::{Align, DrawList, FontStyle, IconKind, Rect};
use crate::skin::Look;
use crate::theme::PAD;
use crate::tokens::{Breakpoint, Radius, FONT_CAPTION, FONT_H2, FONT_MICRO};
use crate::widgets::{
    draw_button, draw_focus_ring, draw_segmented, text_field, ButtonOptions, ButtonState,
    ButtonVariant, SegmentedState,
};
mod draw_with_motion;

const FIELD_ICONS: [IconKind; 5] = [
    IconKind::Logistics,
    IconKind::Unlock,
    IconKind::Info,
    IconKind::Lock,
    IconKind::Star,
];

impl ConnectPage {
    pub(super) fn advanced_buttons(&self) -> [Rect; 2] {
        let p = self.panel_rect();
        let y = p.y + 300.0;
        let toggle = Rect::new(p.x + PAD, y, 118.0, 26.0);
        let mode_w = (p.right() - PAD - (toggle.right() + 8.0)).clamp(120.0, 240.0);
        [toggle, Rect::new(toggle.right() + 8.0, y, mode_w, 26.0)]
    }

    pub(super) fn relay_rect(&self) -> Rect {
        let p = self.panel_rect();
        Rect::new(p.x + PAD, p.y + 348.0, (p.w - 2.0 * PAD).max(120.0), 26.0)
    }

    pub(super) fn panel_rect(&self) -> Rect {
        let side = self.lan_width();
        let w = (self.size.0 - 20.0 - side)
            .clamp(240.0, 560.0)
            .min(self.size.0.max(120.0));
        let h = 444.0f32.min(self.size.1.max(240.0));
        Rect::new(
            ((self.size.0 - w - side) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    pub(super) fn field_rect(&self, idx: usize) -> Rect {
        let p = self.panel_rect();
        Rect::new(
            p.x + PAD,
            p.y + 54.0 + idx as f32 * 49.0,
            (p.w - 2.0 * PAD).max(120.0),
            26.0,
        )
    }

    /// 登录、注册、返回。
    pub(super) fn buttons(&self) -> [Rect; 3] {
        let p = self.panel_rect();
        let y = p.bottom() - PAD - 30.0;
        let gap = 8.0;
        let max_btn = ((p.w - 2.0 * PAD - gap * 2.0) / 3.0).clamp(64.0, 108.0);
        let back = Rect::new(p.right() - PAD - max_btn, y, max_btn, 30.0);
        let register = Rect::new(back.x - gap - max_btn, y, max_btn, 30.0);
        let login = Rect::new(register.x - gap - max_btn, y, max_btn, 30.0);
        [login, register, back]
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) fn draw(&self, out: &mut DrawList) {
        self.draw_with_privacy(out, false, false);
    }
}
