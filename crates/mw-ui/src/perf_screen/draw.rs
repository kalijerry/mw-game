//! 性能测试页的「暮锻曜仪」绘制：主次测试卡片、实时等宽进度与帧率分档色标结果表。

use super::table_draw::draw_done_table;
use super::{PerfAction, PerfScreen, PerfView, HEAD, LINE};
use crate::draw::{Align, DrawList, FontStyle, GradientDir, IconKind, Rect};
use crate::settings::Settings;
use crate::skin::Look;
use crate::theme::PAD;
use crate::tokens::{Breakpoint, Radius, FONT_BODY, FONT_CAPTION, FONT_H2, FONT_TITLE};
use crate::widgets::{draw_button, ButtonOptions, ButtonState, ButtonVariant};

impl PerfScreen {
    /// 绘制性能测试页（零发声，适配暗色「暮锻」、浅色「瓷昼」与兼容「经典」档）。
    pub fn draw(&self, size: (f32, f32), settings: &Settings, out: &mut DrawList) {
        out.look = settings.look();
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
        let reduced = settings.accessibility.reduces_motion();
        let bp = Breakpoint::from_size(size.0, size.1);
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

        out.fill(Rect::new(0.0, 0.0, size.0, size.1), tokens.bg_scrim);
        let p = self.panel_rect(size);
        out.skin("panel", p, |out| {
            out.fill_rounded(p, panel_r, tokens.surface_base);
            if !classic {
                out.highlight_edge(p, panel_r, tokens.border_highlight);
            }
            out.frame_rounded(p, panel_r, tokens.border_default, 1.5);
        });
        out.styled_text(
            p.x + PAD,
            p.y + 10.0,
            crate::i18n::tr("ui.perf.title"),
            FONT_H2,
            FontStyle::Semibold,
            Some((p.w - 2.0 * PAD).max(60.0)),
            tokens.text_primary,
            Align::Left,
        );

        let mut y = p.y + HEAD;
        match &self.view {
            PerfView::Ready => {
                out.styled_text(
                    p.x + PAD,
                    y,
                    crate::i18n::tr("ui.perf.intro"),
                    FONT_BODY,
                    FontStyle::Regular,
                    Some((p.w - 2.0 * PAD).max(60.0)),
                    tokens.text_primary,
                    Align::Left,
                );
                y += LINE + 4.0;
                // 主次测试模式说明卡片。
                let cw = ((p.w - 2.0 * PAD - 8.0) * 0.5).max(80.0);
                let ch = 48.0;
                let quick_card = Rect::new(p.x + PAD, y, cw, ch);
                let full_card = Rect::new(quick_card.right() + 8.0, y, cw, ch);
                for (r, title_k, desc_k, accent) in [
                    (quick_card, "ui.perf.quick", "ui.perf.quick_desc", true),
                    (full_card, "ui.perf.full", "ui.perf.full_desc", false),
                ] {
                    out.fill_rounded(
                        r,
                        card_r,
                        if accent {
                            tokens.accent_primary.bg
                        } else {
                            tokens.surface_recessed
                        },
                    );
                    out.frame_rounded(
                        r,
                        card_r,
                        if accent {
                            tokens.accent_primary.border
                        } else {
                            tokens.border_subtle
                        },
                        1.0,
                    );
                    out.styled_text(
                        r.x + 8.0,
                        r.y + 6.0,
                        crate::i18n::tr(title_k),
                        FONT_TITLE,
                        FontStyle::Semibold,
                        Some((r.w - 16.0).max(30.0)),
                        if accent {
                            tokens.accent_primary.fg
                        } else {
                            tokens.text_primary
                        },
                        Align::Left,
                    );
                    out.styled_text(
                        r.x + 8.0,
                        r.y + 26.0,
                        crate::i18n::tr(desc_k),
                        FONT_CAPTION,
                        FontStyle::Regular,
                        Some((r.w - 16.0).max(30.0)),
                        tokens.text_secondary,
                        Align::Left,
                    );
                }
                y += ch + 8.0;
                out.styled_text(
                    p.x + PAD,
                    y,
                    crate::i18n::tr("ui.perf.occlusion_desc"),
                    FONT_CAPTION,
                    FontStyle::Regular,
                    Some((p.w - 2.0 * PAD).max(60.0)),
                    tokens.text_secondary,
                    Align::Left,
                );
                y += LINE;
                out.icon(
                    Rect::new(p.x + PAD, y + 1.0, 12.0, 12.0),
                    IconKind::Warn,
                    tokens.func_power.fg,
                );
                out.styled_text(
                    p.x + PAD + 16.0,
                    y,
                    crate::i18n::tr("ui.perf.intro_close"),
                    FONT_CAPTION,
                    FontStyle::Regular,
                    Some((p.w - 2.0 * PAD - 16.0).max(40.0)),
                    tokens.func_power.fg,
                    Align::Left,
                );
            }
            PerfView::Running { done, status } => {
                out.styled_text(
                    p.x + PAD,
                    y,
                    crate::i18n::tr("ui.perf.running"),
                    FONT_TITLE,
                    FontStyle::Semibold,
                    Some((p.w - 2.0 * PAD - 56.0).max(60.0)),
                    tokens.text_primary,
                    Align::Left,
                );
                out.styled_text(
                    p.right() - PAD,
                    y,
                    format!("{:3.0}%", (done.clamp(0.0, 1.0) * 100.0).round()),
                    FONT_TITLE,
                    FontStyle::MonoNumeric,
                    None,
                    tokens.accent_primary.fg,
                    Align::Right,
                );
                y += LINE + 2.0;
                out.styled_text(
                    p.x + PAD,
                    y,
                    status,
                    FONT_CAPTION,
                    FontStyle::MonoNumeric,
                    Some((p.w - 2.0 * PAD).max(60.0)),
                    tokens.text_secondary,
                    Align::Left,
                );
                y += LINE + 4.0;
                let bar_r = Rect::new(p.x + PAD, y, p.w - 2.0 * PAD, 12.0);
                out.fill_rounded(bar_r, card_r, tokens.surface_recessed);
                let fw = (bar_r.w * done.clamp(0.0, 1.0)).max(0.0);
                if fw > 0.0 {
                    out.gradient(
                        Rect::new(bar_r.x, bar_r.y, fw, bar_r.h),
                        card_r,
                        GradientDir::Horizontal,
                        tokens.accent_dim,
                        tokens.accent_primary.fg,
                    );
                }
                out.frame_rounded(bar_r, card_r, tokens.border_default, 1.0);
            }
            PerfView::Done {
                adapter,
                columns,
                rows,
            } => draw_done_table(out, p, y, adapter, columns, rows),
            PerfView::Failed(why) => {
                out.styled_text(
                    p.x + PAD,
                    y,
                    crate::i18n::tr("ui.perf.failed"),
                    FONT_TITLE,
                    FontStyle::Semibold,
                    Some(p.w - 2.0 * PAD),
                    tokens.func_danger.fg,
                    Align::Left,
                );
                y += LINE + 2.0;
                for line in why.lines() {
                    out.styled_text(
                        p.x + PAD,
                        y,
                        line,
                        FONT_CAPTION,
                        FontStyle::MonoNumeric,
                        Some(p.w - 2.0 * PAD),
                        tokens.text_secondary,
                        Align::Left,
                    );
                    y += LINE;
                }
            }
        }

        for (i, (action, key)) in self.buttons().iter().enumerate() {
            let r = self.button_rect(size, i);
            let variant = match action {
                PerfAction::Quick | PerfAction::OpenFolder => ButtonVariant::Primary,
                PerfAction::Cancel => ButtonVariant::Danger,
                PerfAction::Back => ButtonVariant::Ghost,
                PerfAction::Full | PerfAction::Occlusion => ButtonVariant::Secondary,
            };
            let opts = ButtonOptions {
                variant,
                state: ButtonState {
                    hover: r.contains(self.pointer.0, self.pointer.1),
                    focused: self.focus == Some(i),
                    ..ButtonState::default()
                },
                reduced_motion: reduced,
                breakpoint: bp,
                ..ButtonOptions::default()
            };
            draw_button(out, r, &crate::i18n::tr(key), &opts);
        }
    }
}
