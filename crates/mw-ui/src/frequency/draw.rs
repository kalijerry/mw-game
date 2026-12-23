//! 同频箱与随身袋工控绘制：3 位等宽数码管式频码读数框、配对/充能语义态与背包翻页徽标。

use super::*;
use crate::console_frame::{
    draw_console_button, draw_console_card, draw_console_panel, draw_console_scrim, draw_icon_badge,
};
use crate::draw::{FontStyle, IconKind};
use crate::skin::Look;
use crate::tokens::{Radius, FONT_CAPTION, FONT_MICRO, FONT_TITLE};
use crate::widgets::{draw_focus_ring, slot, tooltip, ButtonVariant};

impl FrequencyScreen {
    pub(crate) fn draw(&self, reg: &ItemRegistry, p: &PlayerInv, out: &mut DrawList) {
        let tokens = out.look.tokens();
        draw_console_scrim(out, self.size);
        let title = match self.view.charge {
            Some(n) => tr_args("ui.freq.pouch", &[("charge", &n.to_string())]),
            None => tr("ui.freq.chest"),
        };
        let frame = if self.opened() {
            self.panel
        } else {
            self.rect(0., 0., 372., 88.)
        };
        let state_sem = if self.waiting || self.edit != self.view.code {
            tokens.func_power
        } else if self.opened() || self.view.paired {
            tokens.func_logistics
        } else {
            tokens.func_danger
        };
        draw_console_panel(out, frame, &title, Some(tokens.func_vault.fg));

        // 标题栏右侧 3 位等宽数码管式频码框（位于关闭钮左侧）。
        let code_str = format!("{:03}", self.edit);
        let dig_rad = if out.look == Look::Classic {
            Radius::R0.corners()
        } else {
            Radius::R1.corners()
        };
        for (idx, ch) in code_str.chars().enumerate() {
            let dr = self.rect(268. + idx as f32 * 21., 4., 19., 19.);
            out.fill_rounded(dr, dig_rad, tokens.surface_recessed);
            out.frame_rounded(dr, dig_rad, state_sem.border, 1.0);
            out.styled_text(
                dr.x + dr.w * 0.5,
                dr.y + 2.0,
                ch.to_string(),
                FONT_TITLE,
                FontStyle::MonoNumeric,
                None,
                state_sem.fg,
                Align::Center,
            );
        }

        draw_console_button(
            out,
            self.close(),
            "",
            ButtonVariant::Ghost,
            Some(IconKind::Close),
            self.hover(self.close()),
            true,
        );
        for (i, d) in STEPS.iter().enumerate() {
            let r = self.step(i);
            draw_console_button(
                out,
                r,
                &format!("{d:+}"),
                ButtonVariant::Secondary,
                None,
                self.hover(r),
                !self.waiting,
            );
        }
        let apply = self.apply();
        let label = if self.verb() == Some("open") {
            tr("ui.freq.open")
        } else {
            tr("ui.label.apply")
        };
        let can_apply = self.verb().is_some() && !self.waiting;
        draw_console_button(
            out,
            apply,
            &label,
            if can_apply {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            },
            Some(if self.verb() == Some("open") {
                IconKind::Unlock
            } else {
                IconKind::Check
            }),
            self.hover(apply),
            can_apply,
        );
        if can_apply && self.edit != self.view.code {
            draw_focus_ring(out, apply);
        }

        let (hint, hint_icon) = if self.waiting {
            ("ui.freq.wait", IconKind::Refresh)
        } else if self.edit != self.view.code {
            ("ui.freq.choose", IconKind::Info)
        } else if self.opened() {
            ("ui.freq.help", IconKind::Success)
        } else if self.view.charge == Some(0) {
            ("ui.freq.empty", IconKind::Warn)
        } else if self.view.paired {
            ("ui.freq.cost", IconKind::Power)
        } else {
            ("ui.freq.missing", IconKind::Warn)
        };
        let status_r = self.rect(10., 57., 352., 20.);
        draw_console_card(out, status_r, Some(state_sem.border));
        out.fill(
            Rect::new(status_r.x + 1., status_r.y + 1., 3., status_r.h - 2.),
            state_sem.fg,
        );
        out.icon(
            Rect::new(status_r.x + 8., status_r.y + 4., 12., 12.),
            hint_icon,
            state_sem.fg,
        );
        out.styled_text(
            status_r.x + 24.,
            status_r.y + 4.,
            tr(hint),
            FONT_CAPTION,
            FontStyle::Regular,
            Some((status_r.w - 30.).max(40.)),
            tokens.text_primary,
            Align::Left,
        );
        if !self.opened() {
            return;
        }

        let (x, y) = (self.panel.x + 12., self.panel.y);
        out.styled_text(
            x,
            y + 164.,
            tr("ui.freq.bag"),
            FONT_CAPTION,
            FontStyle::Semibold,
            None,
            tokens.text_secondary,
            Align::Left,
        );
        if p.inv.len() > 36 {
            let pager = format!("{}/{}", self.page + 1, p.inv.len().div_ceil(36));
            draw_icon_badge(
                out,
                Rect::new(self.panel.right() - 56., y + 161., 44., 16.),
                None,
                &pager,
                tokens.func_vault,
                true,
            );
        }

        let mut tip = None;
        for i in 0..54 {
            let stack = self.stack(i, p);
            let r = self.cell(i);
            slot(out, reg, r, stack, self.hover(r), false);
            if self.hover(r) {
                tip = stack.map(|s| {
                    if s.data.is_some() {
                        tr("ui.freq.data")
                    } else {
                        item_def_name(reg.get(s.item))
                    }
                });
            }
        }
        if let Some(text) = tip {
            tooltip(out, &text, self.pointer.0, self.pointer.1, self.size);
        }
        let _ = FONT_MICRO;
    }
}
