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

    pub(super) fn draw_with_privacy(&self, out: &mut DrawList, reduced: bool, privacy: bool) {
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
        let bp = Breakpoint::from_size(self.size.0, self.size.1);
        let panel_r = if classic {
            Radius::R0.corners()
        } else {
            Radius::R3.corners()
        };

        out.fill(
            Rect::new(0.0, 0.0, self.size.0, self.size.1),
            tokens.bg_scrim,
        );
        let p = self.panel_rect();
        out.skin("panel_menu", p, |out| {
            out.fill_rounded(p, panel_r, tokens.surface_base);
            if !classic {
                out.highlight_edge(p, panel_r, tokens.border_highlight);
            }
            out.frame_rounded(p, panel_r, tokens.border_default, 1.5);
        });
        out.styled_text(
            p.x + PAD,
            p.y + 10.0,
            crate::i18n::tr("ui.title.connect_title"),
            FONT_H2,
            FontStyle::Semibold,
            Some((p.w - 130.0).max(60.0)),
            tokens.text_primary,
            Align::Left,
        );
        if self.is_remembered() {
            let lbl = crate::i18n::tr("ui.title.connect_badge_remembered");
            let bw = (crate::widgets::text_width_at(&lbl, FONT_MICRO) + 16.0).min(120.0);
            let pill = Rect::new(p.right() - PAD - bw, p.y + 10.0, bw, 18.0);
            out.fill_rounded(pill, Radius::R4.corners(), tokens.func_logistics.bg);
            out.frame_rounded(
                pill,
                Radius::R4.corners(),
                tokens.func_logistics.border,
                1.0,
            );
            out.styled_text(
                pill.x + pill.w * 0.5,
                pill.y + (pill.h - FONT_MICRO) * 0.5,
                lbl,
                FONT_MICRO,
                FontStyle::Semibold,
                Some((pill.w - 8.0).max(20.0)),
                tokens.func_logistics.fg,
                Align::Center,
            );
        }

        self.draw_privacy_button(out, privacy, reduced, bp);
        self.draw_lan(out, privacy);
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        for (i, value) in self.fields.iter().enumerate() {
            let r = self.field_rect(i);
            let active = self.focus == i;
            out.icon(
                Rect::new(p.x + PAD, r.y - 16.0, 12.0, 12.0),
                FIELD_ICONS[i],
                if active {
                    tokens.accent_primary.fg
                } else {
                    tokens.text_secondary
                },
            );
            out.styled_text(
                p.x + PAD + 16.0,
                r.y - 17.0,
                crate::i18n::tr(LABELS[i]),
                FONT_CAPTION,
                FontStyle::Semibold,
                Some((r.w - 110.0).max(40.0)),
                tokens.text_secondary,
                Align::Left,
            );
            if i == PASSWORD && !value.is_empty() {
                out.styled_text(
                    r.right(),
                    r.y - 17.0,
                    crate::i18n::tr("ui.title.connect_masked"),
                    FONT_MICRO,
                    FontStyle::Regular,
                    Some(120.0),
                    tokens.func_fluid.fg,
                    Align::Right,
                );
            }
            let masked = Self::masked_field_text(i, value, privacy);
            let placeholder = if i == PASSWORD && self.is_remembered() {
                crate::i18n::tr("ui.title.connect_remembered")
            } else {
                crate::i18n::tr(HINTS[i])
            };
            text_field(out, r, &masked, &placeholder, active, hover(r));
            if active {
                draw_focus_ring(out, r);
            }
        }

        let [toggle, mode] = self.advanced_buttons();
        let adv_opts = ButtonOptions {
            variant: ButtonVariant::Ghost,
            state: ButtonState {
                hover: hover(toggle),
                active: self.advanced,
                focused: self.focus == FOCUS_ADVANCED,
                ..ButtonState::default()
            },
            reduced_motion: reduced,
            breakpoint: bp,
            ..ButtonOptions::default()
        };
        draw_button(
            out,
            toggle,
            &crate::i18n::tr("ui.title.connect_advanced"),
            &adv_opts,
        );

        if self.shows_mode() {
            let labels: Vec<String> = MODES
                .iter()
                .map(|m| crate::i18n::tr(m.label_key()))
                .collect();
            let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
            let sel = MODES.iter().position(|&m| m == self.mode()).unwrap_or(0);
            let mut st = SegmentedState::new(sel);
            st.focused = self.focus == FOCUS_MODE;
            draw_segmented(out, mode, &refs, &st, reduced);
        }
        if self.advanced {
            let r = self.relay_rect();
            let active = self.focus == FOCUS_RELAY;
            out.styled_text(
                p.x + PAD,
                r.y - 16.0,
                crate::i18n::tr("ui.title.connect_relay"),
                FONT_CAPTION,
                FontStyle::Semibold,
                Some(r.w),
                tokens.text_secondary,
                Align::Left,
            );
            let relay_shown = crate::privacy::mask_input(privacy, &self.relay);
            text_field(
                out,
                r,
                &relay_shown,
                &crate::i18n::tr("ui.title.connect_relay_hint"),
                active,
                hover(r),
            );
            if active {
                draw_focus_ring(out, r);
            }
        }

        let buttons = self.buttons();
        if let Some(key) = self.error_key {
            let y = buttons[0].y - 20.0;
            out.icon(
                Rect::new(p.x + PAD, y, 12.0, 12.0),
                IconKind::Warn,
                tokens.func_danger.fg,
            );
            out.styled_text(
                p.x + PAD + 16.0,
                y,
                crate::i18n::tr(key),
                FONT_CAPTION,
                FontStyle::Semibold,
                Some((p.w - 2.0 * PAD - 16.0).max(40.0)),
                tokens.func_danger.fg,
                Align::Left,
            );
        }
        let specs = [
            (
                buttons[0],
                "ui.title.connect_btn",
                ButtonVariant::Primary,
                FOCUS_LOGIN,
            ),
            (
                buttons[1],
                "ui.title.connect_register",
                ButtonVariant::Secondary,
                FOCUS_REGISTER,
            ),
            (
                buttons[2],
                "ui.manage.back",
                ButtonVariant::Ghost,
                FOCUS_BACK,
            ),
        ];
        for (rect, key, variant, fidx) in specs {
            let opts = ButtonOptions {
                variant,
                state: ButtonState {
                    hover: hover(rect),
                    focused: self.focus == fidx,
                    ..ButtonState::default()
                },
                reduced_motion: reduced,
                breakpoint: bp,
                ..ButtonOptions::default()
            };
            draw_button(out, rect, &crate::i18n::tr(key), &opts);
        }
    }
}
