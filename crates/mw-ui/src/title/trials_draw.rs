//! 功能试玩页的「暮锻曜仪」绘制：响应式双列/单列卡片、类别徽标、场景数胶囊与裁切滚动。

use super::trials::TrialsPage;
use crate::draw::{Align, DrawList, FontStyle, IconKind, Rect};
use crate::measure::{FallbackMeasure, TextMeasure};
use crate::skin::Look;
use crate::theme::PAD;
use crate::tokens::{Breakpoint, Radius, FONT_CAPTION, FONT_H2, FONT_MICRO, FONT_TITLE};
use crate::widgets::{
    draw_button, draw_focus_ring, scrollbar, ButtonOptions, ButtonState, ButtonVariant,
};

impl TrialsPage {
    pub(super) fn draw(&self, out: &mut DrawList, reduced: bool) {
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
        let bp = Breakpoint::from_size(self.size.0, self.size.1);
        let panel_r = if classic {
            Radius::R0.corners()
        } else {
            Radius::R3.corners()
        };
        let card_r = if classic {
            Radius::R0.corners()
        } else {
            Radius::R2.corners()
        };
        let measure = FallbackMeasure;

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
        let mut title = crate::i18n::tr("ui.title.trials");
        if let Some(group) = self.opened() {
            let name = crate::i18n::tr(&format!("ui.trial.group.{}.name", group.id));
            title = format!("{title} · {name}");
        }
        out.styled_text(
            p.x + PAD,
            p.y + 10.0,
            title,
            FONT_H2,
            FontStyle::Semibold,
            Some(p.w - 2.0 * PAD),
            tokens.text_primary,
            Align::Left,
        );

        let vp = self.viewport();
        out.with_clip(vp, |out| {
            for i in 0..self.len() {
                let Some(r) = self.card_rect(i) else { continue };
                let focused = i == self.focus;
                let hover = r.contains(self.pointer.0, self.pointer.1);
                out.fill_rounded(
                    r,
                    card_r,
                    if focused || hover {
                        tokens.surface_elevated
                    } else {
                        tokens.surface_recessed.with_alpha(165)
                    },
                );
                out.frame_rounded(
                    r,
                    card_r,
                    if focused {
                        tokens.accent_primary.fg
                    } else {
                        tokens.border_subtle
                    },
                    1.0,
                );
                let (key, count) = match self.opened() {
                    Some(group) => (format!("ui.trial.{}", group.trials[i]), None),
                    None => (
                        format!("ui.trial.group.{}", self.groups[i].id),
                        Some(self.groups[i].trials.len()),
                    ),
                };
                out.icon(
                    Rect::new(r.x + 10.0, r.y + 10.0, 14.0, 14.0),
                    IconKind::Process,
                    tokens.accent_primary.fg,
                );
                let count_w = if let Some(n) = count {
                    let pill = Rect::new(r.right() - 42.0, r.y + 8.0, 34.0, 18.0);
                    out.fill_rounded(pill, Radius::R4.corners(), tokens.accent_primary.bg);
                    out.frame_rounded(
                        pill,
                        Radius::R4.corners(),
                        tokens.accent_primary.border,
                        1.0,
                    );
                    out.styled_text(
                        pill.x + pill.w * 0.5,
                        pill.y + 3.0,
                        format!("{n} ›"),
                        FONT_MICRO,
                        FontStyle::MonoNumeric,
                        None,
                        tokens.accent_primary.fg,
                        Align::Center,
                    );
                    46.0
                } else {
                    10.0
                };
                out.styled_text(
                    r.x + 28.0,
                    r.y + 9.0,
                    crate::i18n::tr(&format!("{key}.name")),
                    FONT_TITLE,
                    FontStyle::Semibold,
                    Some((r.w - 32.0 - count_w).max(30.0)),
                    tokens.text_primary,
                    Align::Left,
                );
                let desc = measure.ellipsize(
                    &crate::i18n::tr(&format!("{key}.desc")),
                    FontStyle::Regular,
                    FONT_CAPTION,
                    (r.w - 20.0).max(40.0),
                );
                out.styled_text(
                    r.x + 10.0,
                    r.y + 34.0,
                    desc,
                    FONT_CAPTION,
                    FontStyle::Regular,
                    Some((r.w - 20.0).max(40.0)),
                    tokens.text_secondary,
                    Align::Left,
                );
                if focused {
                    draw_focus_ring(out, r);
                }
            }
        });
        if self.total_rows() > self.visible_rows() {
            let track = Rect::new(vp.right() - 6.0, vp.y, 6.0, vp.h);
            scrollbar(
                out,
                track,
                self.scroll_row,
                self.total_rows(),
                self.visible_rows(),
                false,
            );
        }
        let back = self.back_rect();
        let back_opts = ButtonOptions {
            variant: ButtonVariant::Secondary,
            state: ButtonState {
                hover: back.contains(self.pointer.0, self.pointer.1),
                ..ButtonState::default()
            },
            reduced_motion: reduced,
            breakpoint: bp,
            ..ButtonOptions::default()
        };
        draw_button(out, back, &crate::i18n::tr("ui.manage.back"), &back_opts);
    }
}
