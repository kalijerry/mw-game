//! 手柄改键页绘制实现：分段分组切换、裁切滚动动作列表、手柄键帽徽章与右侧示意图。

use super::diagram::draw_diagram;
use super::layout::{PadGeo, ROW_GAP, ROW_H};
use super::{PadBindsPage, PAD_GROUPS};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::measure::FallbackMeasure;
use crate::settings::Settings;
use crate::skin::Look;
use crate::theme::PAD;
use crate::tokens::{Radius, FONT_BODY, FONT_CAPTION, FONT_H2};
use crate::widgets::{
    draw_button, draw_focus_ring, draw_pad_badge, draw_segmented, scrollbar, ButtonOptions,
    ButtonState, ButtonVariant, SegmentedState,
};

impl PadBindsPage {
    /// 绘制手柄按键设置页（零发声，适配暗色「暮锻」、浅色「瓷昼」与兼容「经典」档）。
    pub fn draw(&self, size: (f32, f32), pointer: (f32, f32), s: &Settings, out: &mut DrawList) {
        let g = PadGeo::compute(size);
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
        let reduced = s.accessibility.reduces_motion();
        let panel_r = if classic {
            Radius::R0.corners()
        } else {
            Radius::R3.corners()
        };

        out.skin("panel", g.panel, |out| {
            out.fill_rounded(g.panel, panel_r, tokens.surface_base);
            if !classic {
                out.highlight_edge(g.panel, panel_r, tokens.border_highlight);
            }
            out.frame_rounded(g.panel, panel_r, tokens.border_default, 1.5);
        });
        let title = crate::i18n::tr_args(
            "ui.pad.title",
            &[("group", &crate::i18n::tr(PAD_GROUPS[self.group]))],
        );
        out.styled_text(
            g.panel.x + PAD,
            g.panel.y + 8.0,
            title,
            FONT_H2,
            FontStyle::Semibold,
            Some((g.panel.w - 2.0 * PAD).max(60.0)),
            tokens.text_primary,
            Align::Left,
        );

        let scene = self.scene();
        let rows = self.rows();
        let n = rows.len();
        let group_labels: Vec<String> = PAD_GROUPS.iter().map(|k| crate::i18n::tr(k)).collect();
        let group_refs: Vec<&str> = group_labels.iter().map(String::as_str).collect();
        let mut seg_state = SegmentedState::new(self.group);
        seg_state.focused = self.focus == Some(n);
        draw_segmented(out, g.segmented, &group_refs, &seg_state, reduced);

        // 裁切滚动动作列表。
        let content_h = n as f32 * (ROW_H + ROW_GAP);
        let max_scroll = (content_h - g.list.h).max(0.0);
        let scroll = self.scroll_px.clamp(0.0, max_scroll);
        let measure = FallbackMeasure;
        let card_r = if classic {
            Radius::R0.corners()
        } else {
            Radius::R2.corners()
        };

        let mut highlight_btn = None;
        let mut highlight_name = None;

        out.with_clip(g.list, |out| {
            for (row_idx, &entry) in rows.iter().enumerate() {
                let r = g.row_rect(row_idx, scroll);
                if r.bottom() < g.list.y || r.y > g.list.bottom() {
                    continue;
                }
                let listening = self.listening == Some(row_idx);
                let hover =
                    g.list.contains(pointer.0, pointer.1) && r.contains(pointer.0, pointer.1);
                let focused = self.focus == Some(row_idx);
                let bound = entry.button(&s.pad_binds, scene);
                let name = entry.label();

                if listening || hover || focused {
                    highlight_btn = bound;
                    highlight_name = Some(name.clone());
                }

                let bg = if listening {
                    tokens.accent_primary.bg
                } else if hover || focused {
                    tokens.surface_elevated
                } else {
                    tokens.surface_recessed.with_alpha(150)
                };
                out.fill_rounded(r, card_r, bg);
                out.frame_rounded(
                    r,
                    card_r,
                    if listening {
                        tokens.accent_primary.fg
                    } else {
                        tokens.border_subtle
                    },
                    if listening { 1.5 } else { 1.0 },
                );
                out.styled_text(
                    r.x + 8.0,
                    r.y + (r.h - FONT_BODY) * 0.5,
                    &name,
                    FONT_BODY,
                    if listening || focused {
                        FontStyle::Semibold
                    } else {
                        FontStyle::Regular
                    },
                    Some((r.w - 96.0).max(30.0)),
                    tokens.text_primary,
                    Align::Left,
                );
                if listening {
                    out.styled_text(
                        r.right() - 8.0,
                        r.y + (r.h - FONT_CAPTION) * 0.5,
                        crate::i18n::tr("ui.pad.press"),
                        FONT_CAPTION,
                        FontStyle::Semibold,
                        Some(88.0),
                        tokens.accent_primary.fg,
                        Align::Right,
                    );
                } else if let Some(btn) = bound {
                    let badge_x = r.right() - 34.0;
                    let badge_y = r.y + (r.h - 20.0) * 0.5;
                    draw_pad_badge(out, badge_x, badge_y, btn, &measure);
                } else {
                    out.styled_text(
                        r.right() - 8.0,
                        r.y + (r.h - FONT_CAPTION) * 0.5,
                        crate::i18n::tr("ui.pad.unbound"),
                        FONT_CAPTION,
                        FontStyle::Regular,
                        Some(72.0),
                        tokens.text_disabled,
                        Align::Right,
                    );
                }
                if focused {
                    draw_focus_ring(out, r);
                }
            }
        });

        if max_scroll > 0.5 {
            let track = Rect::new(g.list.right() - 6.0, g.list.y, 6.0, g.list.h);
            scrollbar(
                out,
                track,
                scroll.round() as usize,
                content_h.ceil().max(1.0) as usize,
                g.list.h.floor().max(1.0) as usize,
                false,
            );
        }

        if let Some(area) = g.diagram {
            draw_diagram(
                out,
                area,
                scene,
                rows,
                s,
                highlight_btn,
                highlight_name.as_deref(),
            );
        }

        let reset_opts = ButtonOptions {
            variant: ButtonVariant::Secondary,
            state: ButtonState {
                hover: g.reset_btn.contains(pointer.0, pointer.1),
                focused: self.focus == Some(n + 1),
                ..ButtonState::default()
            },
            reduced_motion: reduced,
            breakpoint: g.breakpoint,
            ..ButtonOptions::default()
        };
        draw_button(
            out,
            g.reset_btn,
            &crate::i18n::tr("ui.pad.reset"),
            &reset_opts,
        );

        let back_opts = ButtonOptions {
            variant: ButtonVariant::Primary,
            state: ButtonState {
                hover: g.back_btn.contains(pointer.0, pointer.1),
                focused: self.focus == Some(n + 2),
                ..ButtonState::default()
            },
            reduced_motion: reduced,
            breakpoint: g.breakpoint,
            ..ButtonOptions::default()
        };
        draw_button(
            out,
            g.back_btn,
            &crate::i18n::tr("ui.manage.back"),
            &back_opts,
        );

        if !self.note.is_empty() {
            out.styled_text(
                g.panel.x + g.panel.w * 0.5,
                g.note_y,
                &self.note,
                FONT_CAPTION,
                FontStyle::Regular,
                Some((g.panel.w - 2.0 * PAD).max(40.0)),
                tokens.accent_primary.fg,
                Align::Center,
            );
        }
    }
}
