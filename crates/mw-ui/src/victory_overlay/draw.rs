//! 通用通关结算浮层绘制逻辑。

use super::{VictoryOverlay, ACTIONS};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::skin::Look;
use crate::theme::PAD;
use crate::tokens::{Breakpoint, Radius, FONT_BODY, FONT_H2, FONT_TITLE};
use crate::widgets::{draw_button, ButtonOptions, ButtonState, ButtonVariant};

impl VictoryOverlay {
    /// 绘制全屏半透明遮罩、居中结算面板、统计指标与三个操作按钮。
    pub fn draw(&self, out: &mut DrawList, reduced: bool) {
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
        let bp = Breakpoint::from_size(self.size.0, self.size.1);
        let panel_r = if classic {
            Radius::R0.corners()
        } else {
            Radius::R3.corners()
        };
        let box_r = if classic {
            Radius::R0.corners()
        } else {
            Radius::R2.corners()
        };

        out.fill(
            Rect::new(0.0, 0.0, self.size.0, self.size.1),
            tokens.bg_scrim,
        );
        let p = self.panel_rect();
        crate::draw::hint_dialog(out, "victory_dialog", p, &self.data.title);
        out.skin("panel_menu", p, |out| {
            out.fill_rounded(p, panel_r, tokens.surface_base);
            if !classic {
                out.highlight_edge(p, panel_r, tokens.border_highlight);
            }
            out.frame_rounded(p, panel_r, tokens.border_default, 1.5);
        });

        let max_text_w = (p.w - 2.0 * PAD).max(80.0);
        let badge = crate::i18n::tr(self.data.track.badge_key());
        out.styled_text(
            p.x + p.w * 0.5,
            p.y + PAD,
            badge,
            FONT_BODY,
            FontStyle::Semibold,
            Some(max_text_w),
            tokens.accent_primary.fg,
            Align::Center,
        );
        out.styled_text(
            p.x + p.w * 0.5,
            p.y + PAD + 22.0,
            self.data.title.clone(),
            FONT_H2,
            FontStyle::Semibold,
            Some(max_text_w),
            tokens.text_primary,
            Align::Center,
        );
        out.styled_text(
            p.x + p.w * 0.5,
            p.y + PAD + 58.0,
            self.data.summary.clone(),
            FONT_BODY,
            FontStyle::Regular,
            Some(max_text_w),
            tokens.text_secondary,
            Align::Center,
        );

        let mut y = p.y + PAD + 94.0;
        if !self.data.stats.is_empty() {
            let stats_h = (self.data.stats.len() as f32) * 24.0 + 12.0;
            let body = Rect::new(p.x + PAD, y, max_text_w, stats_h);
            out.skin("panel_inset", body, |out| {
                out.fill_rounded(body, box_r, tokens.surface_recessed);
                out.frame_rounded(body, box_r, tokens.border_subtle, 1.0);
            });
            y += 8.0;
            for stat in &self.data.stats {
                out.styled_text(
                    body.x + 10.0,
                    y,
                    stat.label.clone(),
                    FONT_TITLE,
                    FontStyle::Regular,
                    Some((body.w * 0.55).max(40.0)),
                    tokens.text_secondary,
                    Align::Left,
                );
                out.styled_text(
                    body.right() - 10.0,
                    y,
                    stat.value.clone(),
                    FONT_TITLE,
                    FontStyle::Semibold,
                    Some((body.w * 0.45).max(40.0)),
                    tokens.text_primary,
                    Align::Right,
                );
                y += 24.0;
            }
        }

        let labels = [
            self.data
                .credits_label
                .clone()
                .unwrap_or_else(|| crate::i18n::tr("ui.title.credits")),
            self.data
                .continue_label
                .clone()
                .unwrap_or_else(|| crate::i18n::tr("ui.victory.continue")),
            self.data
                .return_label
                .clone()
                .unwrap_or_else(|| crate::i18n::tr("ui.victory.return_title")),
        ];
        const BUTTON_IDS: [&str; 3] = [
            "victory_credits",
            "victory_continue",
            "victory_return_title",
        ];
        let rects = self.button_rects();
        for (i, ((rect, label), action)) in rects
            .iter()
            .zip(labels.iter())
            .zip(ACTIONS.iter())
            .enumerate()
        {
            let variant = if i == 1 {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            };
            let opts = ButtonOptions {
                variant,
                state: ButtonState {
                    hover: rect.contains(self.pointer.0, self.pointer.1),
                    focused: self.focus == Some(i),
                    ..ButtonState::default()
                },
                reduced_motion: reduced,
                breakpoint: bp,
                ..ButtonOptions::default()
            };
            let _ = action;
            draw_button(out, *rect, label, &opts);
            crate::draw::set_last_hint_id(out, crate::draw::UiRole::Button, BUTTON_IDS[i]);
        }
    }
}
