//! 标题页崩溃横幅与只读报告查看器的「暮锻曜仪」绘制（`func_danger` 语义 + 等宽日志裁切滚动）。

use super::crash_banner::{banner_palette, CrashBannerView, LINE_H};
use crate::draw::{Align, DrawList, FontStyle, IconKind, Rect};
use crate::skin::Look;
use crate::theme::PAD;
use crate::tokens::{Breakpoint, Radius, FONT_BODY, FONT_CAPTION, FONT_H2};
use crate::widgets::{draw_button, scrollbar, ButtonOptions, ButtonState, ButtonVariant};

impl CrashBannerView {
    pub(super) fn draw_banner(&self, out: &mut DrawList) {
        let Some(banner) = self.banner.as_ref() else {
            return;
        };
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
        let bp = Breakpoint::from_size(self.size.0, self.size.1);
        let rad = if classic {
            Radius::R0.corners()
        } else {
            Radius::R3.corners()
        };
        let r = self.banner_rect();
        let (view, dismiss) = self.banner_buttons();
        let (bg, edge, ink) = banner_palette(out.look);
        out.fill_rounded(r, rad, bg);
        out.fill_rounded(r, rad, tokens.func_danger.bg);
        out.frame_rounded(r, rad, tokens.func_danger.border, 1.5);
        // 左侧 3px 绯红强调竖条 + 警示图标。
        out.fill(Rect::new(r.x, r.y, 3.0, r.h), edge);
        out.icon(
            Rect::new(r.x + 10.0, r.y + (r.h - 14.0) * 0.5, 14.0, 14.0),
            IconKind::Warn,
            tokens.func_danger.fg,
        );
        let msg = crate::i18n::tr_args("ui.title.crash_banner", &[("file", &banner.file_name)]);
        let max_w = (view.x - r.x - 36.0).max(40.0);
        out.styled_text(
            r.x + 30.0,
            r.y + (r.h - FONT_BODY) * 0.5,
            msg,
            FONT_BODY,
            FontStyle::Semibold,
            Some(max_w),
            ink,
            Align::Left,
        );
        let hover = |rect: Rect| rect.contains(self.pointer.0, self.pointer.1);
        for (rect, key, variant) in [
            (view, "ui.title.crash_view", ButtonVariant::Secondary),
            (dismiss, "ui.title.crash_dismiss", ButtonVariant::Ghost),
        ] {
            let opts = ButtonOptions {
                variant,
                state: ButtonState {
                    hover: hover(rect),
                    ..ButtonState::default()
                },
                breakpoint: bp,
                ..ButtonOptions::default()
            };
            draw_button(out, rect, &crate::i18n::tr(key), &opts);
        }
    }

    pub(super) fn draw_modal(&self, out: &mut DrawList) {
        let Some(banner) = self.banner.as_ref() else {
            return;
        };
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
        let p = self.modal_rect();
        out.skin("panel", p, |out| {
            out.fill_rounded(p, panel_r, tokens.surface_base);
            if !classic {
                out.highlight_edge(p, panel_r, tokens.border_highlight);
            }
            out.frame_rounded(p, panel_r, tokens.func_danger.border, 1.5);
        });
        let title = crate::i18n::tr_args(
            "ui.title.crash_viewer_title",
            &[("file", &banner.file_name)],
        );
        out.icon(
            Rect::new(p.x + PAD, p.y + 11.0, 14.0, 14.0),
            IconKind::Warn,
            tokens.func_danger.fg,
        );
        out.styled_text(
            p.x + PAD + 20.0,
            p.y + 10.0,
            title,
            FONT_H2,
            FontStyle::Semibold,
            Some((p.w - 2.0 * PAD - 20.0).max(60.0)),
            tokens.text_primary,
            Align::Left,
        );

        let body = Rect::new(
            p.x + PAD,
            p.y + 42.0,
            (p.w - 2.0 * PAD).max(80.0),
            (p.h - 90.0).max(40.0),
        );
        out.fill_rounded(body, body_r, tokens.surface_recessed);
        out.frame_rounded(body, body_r, tokens.border_subtle, 1.0);
        let count = self.visible_lines();
        let text_clip = Rect::new(
            body.x + 2.0,
            body.y + 2.0,
            (body.w - 14.0).max(40.0),
            (body.h - 4.0).max(16.0),
        );
        out.with_clip(text_clip, |out| {
            for (i, line) in self.lines.iter().skip(self.scroll).take(count).enumerate() {
                out.styled_text(
                    body.x + 8.0,
                    body.y + 6.0 + i as f32 * LINE_H,
                    line.clone(),
                    FONT_CAPTION,
                    FontStyle::MonoNumeric,
                    Some((body.w - 22.0).max(40.0)),
                    tokens.text_primary,
                    Align::Left,
                );
            }
        });
        if self.lines.len() > count {
            let track = Rect::new(body.right() - 8.0, body.y + 2.0, 6.0, body.h - 4.0);
            scrollbar(out, track, self.scroll, self.lines.len(), count, false);
        }

        let (dismiss, close) = self.modal_buttons();
        let hover = |rect: Rect| rect.contains(self.pointer.0, self.pointer.1);
        for (rect, key, variant) in [
            (dismiss, "ui.title.crash_dismiss", ButtonVariant::Danger),
            (close, "ui.title.crash_close", ButtonVariant::Primary),
        ] {
            let opts = ButtonOptions {
                variant,
                state: ButtonState {
                    hover: hover(rect),
                    ..ButtonState::default()
                },
                breakpoint: bp,
                ..ButtonOptions::default()
            };
            draw_button(out, rect, &crate::i18n::tr(key), &opts);
        }
    }
}
