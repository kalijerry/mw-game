//! 单独静音子页绘制：沿用设置页风格，适配暗/浅/经典三档外观。

use super::layout::BUTTONS;
use super::{SoundMutePage, SoundMuteState};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::measure::FallbackMeasure;
use crate::settings::Settings;
use crate::skin::Look;
use crate::tokens::{Breakpoint, Radius, FONT_BODY, FONT_CAPTION, FONT_H2, FONT_MICRO};
use crate::widgets::{
    draw_button, draw_focus_ring, draw_toggle, scrollbar, search_field, ButtonOptions, ButtonState,
    ButtonVariant, ToggleState,
};

impl SoundMutePage {
    /// 绘制单独静音列表子页（零发声）。
    pub(crate) fn draw(
        &self,
        size: (f32, f32),
        pointer: (f32, f32),
        state: &SoundMuteState,
        s: &Settings,
        out: &mut DrawList,
    ) {
        let g = Self::geometry(size);
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
        let reduced = s.accessibility.reduces_motion();
        let bp = Breakpoint::from_size(size.0, size.1);
        let panel_r = if classic {
            Radius::R0.corners()
        } else {
            Radius::R3.corners()
        };
        let row_r = if classic {
            Radius::R0.corners()
        } else {
            Radius::R1.corners()
        };
        let hover = |r: Rect| r.contains(pointer.0, pointer.1);

        out.skin("panel_menu", g.panel, |out| {
            out.fill_rounded(g.panel, panel_r, tokens.surface_base);
            if !classic {
                out.highlight_edge(g.panel, panel_r, tokens.border_highlight);
            }
            out.frame_rounded(g.panel, panel_r, tokens.border_default, 1.5);
        });
        out.styled_text(
            g.panel.x + crate::theme::PAD,
            g.panel.y + 9.0,
            crate::i18n::tr("settings.mute.title"),
            FONT_H2,
            FontStyle::Semibold,
            Some((g.search.x - g.panel.x - 20.0).max(60.0)),
            tokens.text_primary,
            Align::Left,
        );
        search_field(
            out,
            g.search,
            &self.search,
            &crate::i18n::tr("settings.mute.search"),
            self.search_focus,
            hover(g.search),
            &FallbackMeasure,
            bp,
        );

        let rows = self.rows(state, s);
        let start = self.scroll.min(rows.len().saturating_sub(g.visible));
        if rows.is_empty() {
            out.styled_text(
                g.list.x + g.list.w * 0.5,
                g.list.y + g.list.h * 0.5 - FONT_BODY * 0.5,
                crate::i18n::tr("settings.mute.empty"),
                FONT_BODY,
                FontStyle::Regular,
                Some(g.list.w),
                tokens.text_secondary,
                Align::Center,
            );
        } else {
            let preview_lbl = crate::i18n::tr("settings.mute.preview");
            let muted_lbl = crate::i18n::tr("settings.mute.muted");
            let active_lbl = crate::i18n::tr("settings.mute.active");
            let recent_lbl = crate::i18n::tr("settings.mute.recent");
            out.with_clip(g.list, |out| {
                for (line, (idx, row)) in rows
                    .iter()
                    .enumerate()
                    .skip(start)
                    .take(g.visible)
                    .enumerate()
                {
                    let (r, preview, mute_hit, toggle) = Self::row_rects(&g, line);
                    let row_hover = hover(r);
                    let bg = if row.muted {
                        tokens.surface_recessed.with_alpha(190)
                    } else if row_hover {
                        tokens.surface_elevated
                    } else {
                        tokens.surface_recessed.with_alpha(130)
                    };
                    out.fill_rounded(r, row_r, bg);
                    out.frame_rounded(r, row_r, tokens.border_subtle, 1.0);

                    let mut text_x = r.x + 8.0;
                    if row.recent {
                        let pw = (crate::widgets::text_width_at(&recent_lbl, FONT_MICRO) + 10.0)
                            .min(48.0);
                        let pill = Rect::new(text_x, r.y + (r.h - 16.0) * 0.5, pw, 16.0);
                        out.fill_rounded(pill, Radius::R4.corners(), tokens.accent_primary.bg);
                        out.frame_rounded(
                            pill,
                            Radius::R4.corners(),
                            tokens.accent_primary.border,
                            1.0,
                        );
                        out.styled_text(
                            pill.x + pill.w * 0.5,
                            pill.y + (pill.h - FONT_MICRO) * 0.5,
                            &recent_lbl,
                            FONT_MICRO,
                            FontStyle::Semibold,
                            Some((pill.w - 4.0).max(8.0)),
                            tokens.accent_primary.fg,
                            Align::Center,
                        );
                        text_x = pill.right() + 6.0;
                    }

                    let avail = (preview.x - text_x - 8.0).max(40.0);
                    let name_w = (avail * 0.58).max(40.0);
                    out.styled_text(
                        text_x,
                        r.y + (r.h - FONT_BODY) * 0.5,
                        &row.name,
                        FONT_BODY,
                        if row.muted {
                            FontStyle::Regular
                        } else {
                            FontStyle::Semibold
                        },
                        Some(name_w),
                        if row.muted {
                            tokens.text_secondary
                        } else {
                            tokens.text_primary
                        },
                        Align::Left,
                    );
                    let id_x = text_x
                        + (crate::widgets::text_width_at(&row.name, FONT_BODY) + 8.0).min(name_w);
                    if preview.x - id_x > 46.0 {
                        out.styled_text(
                            id_x,
                            r.y + (r.h - FONT_MICRO) * 0.5,
                            &row.id,
                            FONT_MICRO,
                            FontStyle::MonoNumeric,
                            Some((preview.x - id_x - 6.0).max(20.0)),
                            tokens.text_secondary,
                            Align::Left,
                        );
                    }

                    let preview_opts = ButtonOptions {
                        variant: ButtonVariant::Secondary,
                        state: ButtonState {
                            hover: hover(preview),
                            ..ButtonState::default()
                        },
                        reduced_motion: reduced,
                        breakpoint: bp,
                        ..ButtonOptions::default()
                    };
                    draw_button(out, preview, &preview_lbl, &preview_opts);

                    let state_lbl = if row.muted { &muted_lbl } else { &active_lbl };
                    out.styled_text(
                        toggle.x - 5.0,
                        r.y + (r.h - FONT_CAPTION) * 0.5,
                        state_lbl,
                        FONT_CAPTION,
                        FontStyle::Regular,
                        Some(44.0),
                        if row.muted {
                            tokens.func_danger.fg
                        } else {
                            tokens.text_secondary
                        },
                        Align::Right,
                    );
                    let mut st = ToggleState::new(row.muted);
                    st.hover = hover(mute_hit);
                    draw_toggle(out, toggle, &st, reduced);

                    if self.focus == Some(idx) {
                        draw_focus_ring(out, r);
                    }
                }
            });
            if rows.len() > g.visible {
                let track = Rect::new(g.list.right() - 6.0, g.list.y, 6.0, g.list.h);
                scrollbar(out, track, start, rows.len(), g.visible, false);
            }
        }

        let muted_count = s.audio.muted_sounds.len();
        let labels = ["settings.mute.reset_all", "settings.mute.back"];
        let first = rows.len();
        for (i, key) in labels.iter().enumerate().take(BUTTONS) {
            let opts = ButtonOptions {
                variant: if i == 1 {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
                state: ButtonState {
                    hover: hover(g.buttons[i]),
                    focused: self.focus == Some(first + i),
                    enabled: i == 1 || muted_count > 0,
                    ..ButtonState::default()
                },
                reduced_motion: reduced,
                breakpoint: bp,
                ..ButtonOptions::default()
            };
            draw_button(out, g.buttons[i], &crate::i18n::tr(key), &opts);
        }

        let (msg, color) = if let Some(warn) = state.notice.as_deref() {
            (
                warn.to_owned(),
                out.look.palette().map_or(crate::theme::WARN, |p| p.warn),
            )
        } else if !self.note.is_empty() {
            (self.note.clone(), tokens.text_secondary)
        } else if muted_count > 0 {
            let count = muted_count.to_string();
            (
                crate::i18n::tr_args("settings.mute.count", &[("count", &count)]),
                tokens.text_secondary,
            )
        } else {
            (crate::i18n::tr("settings.mute.help"), tokens.text_secondary)
        };
        out.styled_text(
            g.panel.x + g.panel.w * 0.5,
            g.panel.bottom() - 18.0,
            msg,
            FONT_CAPTION,
            FontStyle::Regular,
            Some((g.panel.w - 24.0).max(40.0)),
            color,
            Align::Center,
        );
    }
}
