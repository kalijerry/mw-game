//! 设置页单条控件（Toggle / 分段器 / 滑块 / 设备卡）与固定底部说明栏绘制。

use super::layout::Geometry;
use super::picture_ui;
use super::sections::{control_kind, lock_reason, ControlKind};
use super::segmented::segmented_options;
use super::*;
use crate::draw::{Align, DrawList, FontStyle, IconKind, Rect};
use crate::skin::Look;
use crate::tokens::{Radius, FONT_BODY, FONT_CAPTION};
use crate::widgets::{
    draw_button, draw_focus_ring, draw_segmented, draw_toggle, slider_with_ticks, ButtonOptions,
    ButtonState, ButtonVariant, SegmentedState, ToggleState,
};

impl SettingsPage {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_entry(
        &self,
        out: &mut DrawList,
        r: Rect,
        idx: usize,
        entry: &Entry,
        pointer: (f32, f32),
        s: &Settings,
        reduced: bool,
        g: &Geometry,
    ) {
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
        let card_r = if classic {
            Radius::R0.corners()
        } else {
            Radius::R2.corners()
        };
        let hover = g.viewport.contains(pointer.0, pointer.1) && r.contains(pointer.0, pointer.1);
        let focused = self.focus.is_some_and(|f| f.index == idx);
        match entry {
            Entry::Cell(
                Cell::Keys | Cell::PadBinds | Cell::SoundMute | Cell::PerfTest | Cell::ShaderPacks,
            ) => {
                let key = match entry {
                    Entry::Cell(Cell::Keys) => "settings.keys_btn",
                    Entry::Cell(Cell::PadBinds) => "settings.pad_btn",
                    Entry::Cell(Cell::SoundMute) => "settings.audio.mute_btn",
                    Entry::Cell(Cell::ShaderPacks) => "shaderpack.open",
                    _ => "settings.perf_btn",
                };
                let opts = ButtonOptions {
                    variant: ButtonVariant::Secondary,
                    state: ButtonState {
                        hover,
                        focused,
                        ..ButtonState::default()
                    },
                    reduced_motion: reduced,
                    breakpoint: g.breakpoint,
                    ..ButtonOptions::default()
                };
                draw_button(out, r, &crate::i18n::tr(key), &opts);
                return;
            }
            Entry::Cell(Cell::Renderer(x)) => {
                lighting_draw::draw_card(out, r, *x, hover, focused, s);
                return;
            }
            Entry::Cell(Cell::Restart(why)) => {
                let over = hover && lighting::restart_button(r).contains(pointer.0, pointer.1);
                lighting_draw::draw_restart(out, r, *why, (over, focused, reduced), s, g);
                return;
            }
            Entry::Cell(Cell::FixedLook) => {
                lighting_draw::draw_note(out, r, focused, s);
                return;
            }
            Entry::Cell(Cell::Pic(pic)) => {
                self.draw_pic(out, r, *pic, hover, focused, s, reduced, g);
                return;
            }
            Entry::Cell(Cell::Field(f)) => {
                let locked = lock_reason(*f, s).is_some();
                let bg = if hover && !locked {
                    tokens.surface_elevated
                } else {
                    tokens.surface_recessed.with_alpha(150)
                };
                out.fill_rounded(r, card_r, bg);
                out.frame_rounded(r, card_r, tokens.border_subtle, 1.0);
                let name_color = if locked {
                    tokens.text_disabled
                } else {
                    tokens.text_primary
                };
                match control_kind(*f) {
                    ControlKind::Toggle => {
                        let on = s.fraction(*f) >= 0.5;
                        out.styled_text(
                            r.x + 8.0,
                            r.y + (r.h - FONT_BODY) * 0.5,
                            label(*f),
                            FONT_BODY,
                            FontStyle::Regular,
                            Some((r.w - 58.0).max(20.0)),
                            name_color,
                            Align::Left,
                        );
                        let mut st = ToggleState::new(on);
                        st.hover = hover;
                        st.focused = focused;
                        st.enabled = !locked;
                        draw_toggle(out, Self::toggle_rect(r), &st, reduced);
                        return;
                    }
                    ControlKind::Segmented => {
                        out.styled_text(
                            r.x + 6.0,
                            r.y + 2.0,
                            picture_ui::field_title(*f, s),
                            FONT_CAPTION,
                            FontStyle::Regular,
                            Some((r.w - 12.0).max(20.0)),
                            name_color,
                            Align::Left,
                        );
                        if let Some((labels, sel)) = segmented_options(*f, s) {
                            let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
                            let mut st = SegmentedState::new(sel);
                            st.focused = focused;
                            st.enabled = !locked;
                            draw_segmented(out, Self::segmented_rect(r), &refs, &st, reduced);
                        }
                        return;
                    }
                    ControlKind::Slider => {
                        out.styled_text(
                            r.x + 6.0,
                            r.y + 4.0,
                            label(*f),
                            FONT_BODY,
                            FontStyle::Regular,
                            Some((r.w * 0.62).max(20.0)),
                            name_color,
                            Align::Left,
                        );
                        out.styled_text(
                            r.right() - 6.0,
                            r.y + 4.0,
                            s.value_text(*f),
                            FONT_BODY,
                            FontStyle::MonoNumeric,
                            Some((r.w * 0.36).max(20.0)),
                            if locked {
                                tokens.text_disabled
                            } else {
                                tokens.accent_primary.fg
                            },
                            Align::Right,
                        );
                        slider_with_ticks(
                            out,
                            Self::slider(r),
                            s.fraction(*f),
                            "",
                            5,
                            hover,
                            focused,
                            !locked,
                            g.breakpoint,
                        );
                    }
                }
            }
            Entry::Device(dev) => {
                let selected = s.output_device.as_deref() == dev.as_deref();
                out.fill_rounded(
                    r,
                    card_r,
                    if selected || hover {
                        tokens.surface_elevated
                    } else {
                        tokens.surface_recessed.with_alpha(150)
                    },
                );
                out.frame_rounded(
                    r,
                    card_r,
                    if selected {
                        tokens.accent_primary.border
                    } else {
                        tokens.border_subtle
                    },
                    1.0,
                );
                if selected {
                    out.fill(Rect::new(r.x, r.y, 3.0, r.h), tokens.accent_primary.fg);
                    out.styled_text(
                        r.right() - 26.0,
                        r.y + (r.h - FONT_BODY) * 0.5,
                        crate::i18n::tr("settings.audio.device_selected"),
                        FONT_CAPTION,
                        FontStyle::Semibold,
                        None,
                        tokens.accent_primary.fg,
                        Align::Right,
                    );
                    out.icon(
                        Rect::new(r.right() - 20.0, r.y + (r.h - 14.0) * 0.5, 14.0, 14.0),
                        IconKind::Check,
                        tokens.func_logistics.fg,
                    );
                }
                let name = dev
                    .clone()
                    .unwrap_or_else(|| crate::i18n::tr("settings.audio.device_default"));
                let prefix = crate::i18n::tr("settings.audio.device_label");
                out.styled_text(
                    r.x + 10.0,
                    r.y + (r.h - FONT_BODY) * 0.5,
                    format!("{prefix}: {name}"),
                    FONT_BODY,
                    if selected {
                        FontStyle::Semibold
                    } else {
                        FontStyle::Regular
                    },
                    Some((r.w - 72.0).max(20.0)),
                    if selected {
                        tokens.text_primary
                    } else {
                        tokens.text_secondary
                    },
                    Align::Left,
                );
            }
        }
        if focused {
            draw_focus_ring(out, r);
        }
    }
}
