//! 新建世界页游戏规则配置子面板的绘制。

use crate::draw::{Align, DrawList, FontStyle, Rect, UiRole};
use crate::skin::Look;
use crate::theme::PAD;
use crate::title::create_rules::RulesModal;
use crate::title::gamerules::{GameruleGroup, GameruleKind, GameruleSelection};
use crate::tokens::{Breakpoint, Radius, FONT_BODY, FONT_CAPTION, FONT_H2};
use crate::widgets::{
    draw_button, draw_segmented, draw_toggle, scrollbar, segment_rects, ButtonOptions, ButtonState,
    ButtonVariant, SegmentedState, ToggleState,
};

impl RulesModal {
    pub(super) fn draw(
        &self,
        size: (f32, f32),
        pointer: (f32, f32),
        rules: &GameruleSelection,
        out: &mut DrawList,
        reduced: bool,
    ) {
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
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
            crate::i18n::tr("ui.title.gamerules.title"),
            FONT_H2,
            FontStyle::Semibold,
            Some((p.w - 2.0 * PAD).max(60.0)),
            tokens.text_primary,
            Align::Left,
        );

        let tabs = self.tabs_rect(size);
        let tab_labels: Vec<String> = GameruleGroup::ALL
            .iter()
            .map(|g| crate::i18n::tr(g.label_key()))
            .collect();
        let tab_refs: Vec<&str> = tab_labels.iter().map(String::as_str).collect();
        let sel = GameruleGroup::ALL
            .iter()
            .position(|&g| g == self.group)
            .unwrap_or(0);
        let mut tab_st = SegmentedState::new(sel);
        if tabs.contains(pointer.0, pointer.1) {
            tab_st.hover = segment_rects(tabs, GameruleGroup::ALL.len())
                .iter()
                .position(|r| pointer.0 >= r.x && pointer.0 < r.right());
        }
        draw_segmented(out, tabs, &tab_refs, &tab_st, reduced);

        let body = self.body_rect(size);
        out.with_clip(body, |out| {
            let entries = GameruleSelection::group_indices(self.group);
            for (slot, (global_idx, spec)) in entries.into_iter().enumerate() {
                let row = self.row_rect(size, slot);
                let hovered =
                    body.contains(pointer.0, pointer.1) && row.contains(pointer.0, pointer.1);
                out.fill_rounded(
                    row,
                    card_r,
                    if hovered {
                        tokens.surface_elevated
                    } else {
                        tokens.surface_recessed.with_alpha(150)
                    },
                );
                out.frame_rounded(row, card_r, tokens.border_subtle, 1.0);
                let label = crate::i18n::tr(spec.label_key);
                out.styled_text(
                    row.x + 10.0,
                    row.y + (row.h - FONT_BODY) * 0.5,
                    &label,
                    FONT_BODY,
                    FontStyle::Regular,
                    Some((row.w - 140.0).max(40.0)),
                    tokens.text_primary,
                    Align::Left,
                );
                match spec.kind {
                    GameruleKind::Bool(_) => {
                        let on = rules
                            .value_at(global_idx)
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        let mut tog_st = ToggleState::new(on);
                        tog_st.hover = hovered;
                        draw_toggle(out, self.toggle_rect(row), &tog_st, reduced);
                        crate::draw::label_last_hint(out, UiRole::Toggle, || label.clone());
                    }
                    GameruleKind::Int { .. } => {
                        let n = rules
                            .value_at(global_idx)
                            .and_then(|v| v.as_int())
                            .unwrap_or(0);
                        let (minus, val_r, plus) = self.stepper_rects(row);
                        draw_button(
                            out,
                            minus,
                            "-",
                            &ButtonOptions {
                                variant: ButtonVariant::Secondary,
                                state: ButtonState {
                                    hover: minus.contains(pointer.0, pointer.1),
                                    ..ButtonState::default()
                                },
                                reduced_motion: reduced,
                                breakpoint: bp,
                                ..ButtonOptions::default()
                            },
                        );
                        out.styled_text(
                            val_r.x,
                            val_r.y + (val_r.h - FONT_CAPTION) * 0.5,
                            n.to_string(),
                            FONT_CAPTION,
                            FontStyle::Semibold,
                            Some(val_r.w),
                            tokens.text_primary,
                            Align::Center,
                        );
                        draw_button(
                            out,
                            plus,
                            "+",
                            &ButtonOptions {
                                variant: ButtonVariant::Secondary,
                                state: ButtonState {
                                    hover: plus.contains(pointer.0, pointer.1),
                                    ..ButtonState::default()
                                },
                                reduced_motion: reduced,
                                breakpoint: bp,
                                ..ButtonOptions::default()
                            },
                        );
                    }
                }
            }
        });

        if self.max_scroll(size) > 0.5 {
            let track = Rect::new(body.right() - 6.0, body.y, 6.0, body.h);
            scrollbar(
                out,
                track,
                self.scroll_px.round() as usize,
                self.content_height().ceil().max(1.0) as usize,
                body.h.floor().max(1.0) as usize,
                false,
            );
        }

        let (reset, done) = self.footer_buttons(size);
        draw_button(
            out,
            reset,
            &crate::i18n::tr("ui.title.gamerules.reset"),
            &ButtonOptions {
                variant: ButtonVariant::Secondary,
                state: ButtonState {
                    hover: reset.contains(pointer.0, pointer.1),
                    ..ButtonState::default()
                },
                reduced_motion: reduced,
                breakpoint: bp,
                ..ButtonOptions::default()
            },
        );
        draw_button(
            out,
            done,
            &crate::i18n::tr("ui.manage.back"),
            &ButtonOptions {
                variant: ButtonVariant::Primary,
                state: ButtonState {
                    hover: done.contains(pointer.0, pointer.1),
                    ..ButtonState::default()
                },
                reduced_motion: reduced,
                breakpoint: bp,
                ..ButtonOptions::default()
            },
        );
    }
}
