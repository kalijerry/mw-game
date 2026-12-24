//! 从 `lab` 拆出：`draw_lab`。

use super::*;

impl Menu {
    pub(in super::super) fn draw_lab(&self, out: &mut DrawList) {
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
        let reduced = self.settings.accessibility.reduces_motion();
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

        let rows = self.lab_rows();
        let column = self.column(rows);
        out.skin("panel", column, |out| {
            out.fill_rounded(column, panel_r, tokens.surface_base.with_alpha(238));
            if !classic {
                out.highlight_edge(column, panel_r, tokens.border_highlight);
            }
            out.frame_rounded(column, panel_r, tokens.border_default, 1.5);
        });
        out.styled_text(
            column.x + PAD,
            column.y + 8.0,
            crate::i18n::tr("ui.lab.title"),
            FONT_H2,
            FontStyle::Semibold,
            Some((column.w - 2.0 * PAD).max(60.0)),
            tokens.text_primary,
            Align::Left,
        );

        let (px, py) = self.pointer;
        let mut shown = None;
        for i in 0..rows {
            let r = self.row(rows, i);
            let hover = r.contains(px, py);
            let focused = self.main_focus == Some(i);
            let bench = i == self.lab.len();
            if let Some(item) = self.lab.get(i) {
                out.fill_rounded(
                    r,
                    card_r,
                    if hover || focused {
                        tokens.surface_elevated
                    } else {
                        tokens.surface_recessed.with_alpha(165)
                    },
                );
                out.frame_rounded(
                    r,
                    card_r,
                    if item.problem.is_some() {
                        tokens.func_danger.border
                    } else {
                        tokens.border_subtle
                    },
                    1.0,
                );
                out.styled_text(
                    r.x + 8.0,
                    r.y + (r.h - FONT_BODY) * 0.5,
                    &item.title,
                    FONT_BODY,
                    FontStyle::Semibold,
                    Some((r.w - 70.0).max(40.0)),
                    tokens.text_primary,
                    Align::Left,
                );
                if item.problem.is_some() {
                    out.icon(
                        Rect::new(
                            r.right() - TOGGLE_WIDTH - 24.0,
                            r.y + (r.h - 12.0) * 0.5,
                            12.0,
                            12.0,
                        ),
                        IconKind::Warn,
                        tokens.func_danger.fg,
                    );
                }
                let tog_r = Rect::new(
                    r.right() - TOGGLE_WIDTH - 6.0,
                    r.y + (r.h - TOGGLE_HEIGHT) * 0.5,
                    TOGGLE_WIDTH,
                    TOGGLE_HEIGHT,
                );
                let mut st = ToggleState::new(item.on);
                st.hover = hover;
                st.focused = focused;
                draw_toggle(out, tog_r, &st, reduced);
                if focused {
                    draw_focus_ring(out, r);
                }
                if hover || focused {
                    shown = Some((
                        item.problem.clone().unwrap_or_else(|| item.summary.clone()),
                        item.problem.is_some(),
                    ));
                }
            } else {
                let label = crate::i18n::tr(if bench { "ui.lab.bench" } else { "ui.lab.back" });
                let opts = ButtonOptions {
                    variant: if bench {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Ghost
                    },
                    state: ButtonState {
                        hover,
                        focused,
                        ..ButtonState::default()
                    },
                    reduced_motion: reduced,
                    breakpoint: bp,
                    ..ButtonOptions::default()
                };
                draw_button(out, r, &label, &opts);
                if (hover || focused) && bench {
                    shown = Some((crate::i18n::tr("ui.lab.bench_note"), false));
                }
            }
        }
        let (text, is_err) = shown.unwrap_or_else(|| (crate::i18n::tr("ui.lab.note"), false));
        let note_r = Rect::new(
            column.x,
            (column.bottom() + 8.0).min(self.size.1 - 24.0),
            column.w,
            22.0,
        );
        if is_err {
            out.fill_rounded(note_r, card_r, tokens.func_danger.bg);
            out.frame_rounded(note_r, card_r, tokens.func_danger.border, 1.0);
        }
        out.styled_text(
            note_r.x + note_r.w * 0.5,
            note_r.y + (note_r.h - FONT_CAPTION.min(FONT_MICRO + 2.0)) * 0.5,
            text,
            FONT_CAPTION,
            if is_err {
                FontStyle::Semibold
            } else {
                FontStyle::Regular
            },
            Some((note_r.w - 12.0).max(40.0)),
            if is_err {
                tokens.func_danger.fg
            } else {
                tokens.text_secondary
            },
            Align::Center,
        );
    }
}
