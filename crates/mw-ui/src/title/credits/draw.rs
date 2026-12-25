//! 致谢与开源许可证页绘制：顶部分段切换器、裁切滚动正文与统一按钮。

use super::{CreditsPage, Kind, LINE};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::skin::Look;
use crate::theme::PAD;
use crate::tokens::{Breakpoint, Radius, FONT_BODY, FONT_H2, FONT_TITLE};
use crate::widgets::{
    draw_button, draw_segmented, scrollbar, ButtonOptions, ButtonState, ButtonVariant,
    SegmentedState,
};

impl CreditsPage {
    /// 绘制致谢与开源许可页（含可选无障碍/代理语义节点）。
    pub fn draw(&self, out: &mut DrawList, reduced: bool) {
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
        let bp = Breakpoint::from_size(self.size.0, self.size.1);
        let panel_r = if classic {
            Radius::R0.corners()
        } else {
            Radius::R3.corners()
        };
        let body_r = if classic {
            Radius::R0.corners()
        } else {
            Radius::R2.corners()
        };

        out.fill(
            Rect::new(0.0, 0.0, self.size.0, self.size.1),
            tokens.bg_scrim,
        );
        let p = self.panel_rect();
        let title_key = if self.licenses {
            "ui.title.licenses"
        } else {
            "ui.title.credits"
        };
        let title_text = crate::i18n::tr(title_key);
        crate::draw::hint_dialog(out, "credits_dialog", p, &title_text);
        out.skin("panel_menu", p, |out| {
            out.fill_rounded(p, panel_r, tokens.surface_base);
            if !classic {
                out.highlight_edge(p, panel_r, tokens.border_highlight);
            }
            out.frame_rounded(p, panel_r, tokens.border_default, 1.5);
        });
        let seg = self.toggle_rect();
        out.styled_text(
            p.x + PAD,
            p.y + 10.0,
            title_text,
            FONT_H2,
            FontStyle::Semibold,
            Some((seg.x - p.x - PAD - 8.0).max(40.0)),
            tokens.text_primary,
            Align::Left,
        );
        let labels = [
            crate::i18n::tr("ui.title.credits"),
            crate::i18n::tr("ui.title.licenses"),
        ];
        let refs = [labels[0].as_str(), labels[1].as_str()];
        let mut st = SegmentedState::new(usize::from(self.licenses));
        st.focused = self.focus == Some(0);
        let tabs_start = out.hints().len();
        draw_segmented(out, seg, &refs, &st, reduced);
        crate::draw::set_hint_ids_from(
            out,
            tabs_start,
            crate::draw::UiRole::Tab,
            &["credits_tab_credits", "credits_tab_licenses"],
        );

        let body = self.body_rect();
        out.skin("panel_inset", body, |out| {
            out.fill_rounded(body, body_r, tokens.surface_recessed);
            out.frame_rounded(body, body_r, tokens.border_subtle, 1.0);
        });
        let clip = Rect::new(
            body.x + 2.0,
            body.y + 2.0,
            (body.w - 12.0).max(40.0),
            (body.h - 4.0).max(20.0),
        );
        out.with_clip(clip, |out| {
            for (i, (kind, line)) in self
                .lines
                .iter()
                .skip(self.scroll)
                .take(self.visible())
                .enumerate()
            {
                let (size, style, color) = match kind {
                    Kind::Heading => (FONT_TITLE, FontStyle::Semibold, tokens.accent_primary.fg),
                    Kind::Body => (FONT_BODY, FontStyle::Regular, tokens.text_primary),
                };
                out.styled_text(
                    body.x + 8.0,
                    body.y + 4.0 + i as f32 * LINE,
                    line.clone(),
                    size,
                    style,
                    Some((body.w - 20.0).max(40.0)),
                    color,
                    Align::Left,
                );
            }
        });
        if self.max_scroll() > 0 {
            let track = Rect::new(body.right() - 8.0, body.y + 2.0, 6.0, body.h - 4.0);
            scrollbar(
                out,
                track,
                self.scroll,
                self.lines.len(),
                self.visible(),
                false,
            );
        }
        let back = self.back_rect();
        let opts = ButtonOptions {
            variant: ButtonVariant::Secondary,
            state: ButtonState {
                hover: back.contains(self.pointer.0, self.pointer.1),
                focused: self.focus == Some(1),
                ..ButtonState::default()
            },
            reduced_motion: reduced,
            breakpoint: bp,
            ..ButtonOptions::default()
        };
        draw_button(out, back, &crate::i18n::tr("ui.manage.back"), &opts);
        crate::draw::set_last_hint_id(out, crate::draw::UiRole::Button, "credits_back");
    }
}
