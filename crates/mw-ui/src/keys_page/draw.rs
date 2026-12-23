//! 键盘改键页的「暮锻曜仪」绘制：等宽键帽、柔和冲突徽标、裁切滚动与底部键盘热力图。

use super::layout::{Geometry, BUTTONS};
use super::KeysPage;
use crate::draw::{Align, Color, DrawList, FontStyle, Rect};
use crate::keybinds::key_label;
use crate::settings::Settings;
use crate::skin::Look;
use crate::tokens::{Breakpoint, Radius, FONT_BODY, FONT_CAPTION, FONT_H2};
use crate::widgets::{
    draw_button, draw_focus_ring, scrollbar, tab_styled, text_field, ButtonOptions, ButtonState,
    ButtonVariant, TabLayout,
};

pub(super) fn center_text(
    out: &mut DrawList,
    r: Rect,
    label: impl Into<String>,
    style: FontStyle,
    color: Color,
) {
    out.styled_text(
        r.x + r.w * 0.5,
        r.y + (r.h - FONT_CAPTION) * 0.5,
        label,
        FONT_CAPTION,
        style,
        Some((r.w - 4.0).max(8.0)),
        color,
        Align::Center,
    );
}

fn chip(out: &mut DrawList, r: Rect, label: impl Into<String>, on: bool, hover: bool) {
    let tokens = out.look.tokens();
    let rad = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };
    let bg = if on {
        tokens.accent_primary.bg
    } else if hover {
        tokens.surface_elevated
    } else {
        tokens.surface_recessed
    };
    let border = if on {
        tokens.accent_primary.fg
    } else if hover {
        tokens.border_subtle
    } else {
        tokens.border_default
    };
    out.fill_rounded(r, rad, bg);
    out.frame_rounded(r, rad, border, if on { 1.5 } else { 1.0 });
    center_text(
        out,
        r,
        label,
        if on {
            FontStyle::Semibold
        } else {
            FontStyle::Regular
        },
        if on {
            tokens.accent_primary.fg
        } else {
            tokens.text_secondary
        },
    );
}

impl KeysPage {
    /// 绘制键盘改键页（零发声，适配暗/浅/经典三档主题）。
    pub fn draw(&self, size: (f32, f32), pointer: (f32, f32), s: &Settings, out: &mut DrawList) {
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
        let hover = |r: Rect| r.contains(pointer.0, pointer.1);

        out.skin("panel", g.panel, |out| {
            out.fill_rounded(g.panel, panel_r, tokens.surface_base);
            if !classic {
                out.highlight_edge(g.panel, panel_r, tokens.border_highlight);
            }
            out.frame_rounded(g.panel, panel_r, tokens.border_default, 1.5);
        });
        out.styled_text(
            g.panel.x + crate::theme::PAD,
            g.panel.y + 6.0,
            crate::i18n::tr("key.page.title"),
            FONT_H2,
            FontStyle::Semibold,
            Some((g.panel.w - 24.0).max(60.0)),
            tokens.text_primary,
            Align::Left,
        );
        text_field(
            out,
            g.search,
            &self.search,
            &crate::i18n::tr("key.page.search"),
            self.search_focus,
            hover(g.search),
        );
        chip(
            out,
            g.conflicts,
            crate::i18n::tr("key.page.only_conflicts"),
            self.only_conflicts,
            hover(g.conflicts),
        );
        for (i, tab) in self.tabs(s).into_iter().enumerate() {
            let r = Self::tab_rect(&g, i);
            tab_styled(
                out,
                r,
                &crate::i18n::tr(tab.label_key()),
                TabLayout::Horizontal,
                self.tab == tab,
                hover(r),
                false,
            );
        }
        self.draw_list(&g, pointer, s, out);
        let labels = ["reset", "export", "import", "back"];
        let first = self.rows(s).len();
        for (i, key) in labels.iter().enumerate().take(BUTTONS) {
            let label = crate::i18n::tr(&format!("key.page.{key}"));
            let opts = ButtonOptions {
                variant: if i + 1 == BUTTONS {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
                state: ButtonState {
                    hover: hover(g.buttons[i]),
                    focused: self.focus == Some(first + i),
                    ..ButtonState::default()
                },
                reduced_motion: reduced,
                breakpoint: bp,
                ..ButtonOptions::default()
            };
            draw_button(out, g.buttons[i], &label, &opts);
        }
        let note = if self.note.is_empty() {
            crate::i18n::tr("key.page.help")
        } else {
            self.note.clone()
        };
        out.styled_text(
            g.panel.x + g.panel.w * 0.5,
            g.panel.bottom() - 16.0,
            note,
            FONT_CAPTION,
            FontStyle::Regular,
            Some((g.panel.w - 24.0).max(40.0)),
            tokens.text_secondary,
            Align::Center,
        );
        self.draw_board(&g, size, pointer, s, out);
    }

    fn draw_list(&self, g: &Geometry, pointer: (f32, f32), s: &Settings, out: &mut DrawList) {
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
        let rad = if classic {
            Radius::R0.corners()
        } else {
            Radius::R1.corners()
        };
        let map = s.keys.keymap();
        let rows = self.rows(s);
        if rows.is_empty() {
            center_text(
                out,
                g.list,
                crate::i18n::tr("key.page.empty"),
                FontStyle::Regular,
                tokens.text_secondary,
            );
            return;
        }
        let start = self.scroll.min(rows.len().saturating_sub(g.visible));
        out.with_clip(g.list, |out| {
            for (line, (i, a)) in rows
                .iter()
                .enumerate()
                .skip(start)
                .take(g.visible)
                .enumerate()
            {
                let [row, key, reset, unbind] = Self::row_rects(g, line);
                let listening = self.listening.as_deref() == Some(a.id.as_str());
                if listening {
                    out.fill_rounded(row, rad, tokens.accent_primary.bg);
                } else if row.contains(pointer.0, pointer.1) {
                    out.fill_rounded(row, rad, tokens.surface_elevated);
                }
                let y = row.y + (row.h - FONT_BODY) * 0.5;
                let name = crate::i18n::tr(&a.name);
                out.styled_text(
                    row.x + 6.0,
                    y,
                    name,
                    FONT_BODY,
                    FontStyle::Regular,
                    Some((key.x - row.x - 16.0).max(30.0)),
                    tokens.text_primary,
                    Align::Left,
                );
                let clash = map.conflicts(&a.id);
                if let Some(o) = clash.first() {
                    let other = crate::i18n::tr(&o.name);
                    let msg = crate::i18n::tr_args("key.page.clash", &[("other", &other)]);
                    let pill_w = (crate::widgets::text_width_at(&msg, FONT_CAPTION) + 10.0)
                        .min((key.x - row.x) * 0.45);
                    let pill = Rect::new(key.x - pill_w - 6.0, row.y + 2.0, pill_w, row.h - 4.0);
                    out.fill_rounded(pill, Radius::R4.corners(), tokens.func_danger.bg);
                    out.frame_rounded(pill, Radius::R4.corners(), tokens.func_danger.border, 1.0);
                    center_text(out, pill, msg, FontStyle::Semibold, tokens.func_danger.fg);
                } else {
                    let tab = self
                        .tabs(s)
                        .into_iter()
                        .find(|t| *t != super::Tab::All && t.holds(&a.scene));
                    if let Some(t) = tab {
                        out.styled_text(
                            key.x - 8.0,
                            y,
                            crate::i18n::tr(t.label_key()),
                            FONT_CAPTION,
                            FontStyle::Regular,
                            None,
                            tokens.text_secondary,
                            Align::Right,
                        );
                    }
                }
                let bound = if listening {
                    crate::i18n::tr("key.page.listen")
                } else {
                    key_label(map.binding(&a.id))
                };
                out.fill_rounded(key, rad, tokens.surface_recessed);
                out.frame_rounded(
                    key,
                    rad,
                    if listening {
                        tokens.accent_primary.fg
                    } else if !clash.is_empty() {
                        tokens.func_danger.border
                    } else {
                        tokens.border_subtle
                    },
                    1.0,
                );
                let key_fg = if clash.is_empty() {
                    tokens.accent_primary.fg
                } else {
                    tokens.func_danger.fg
                };
                center_text(out, key, bound, FontStyle::MonoNumeric, key_fg);
                chip(
                    out,
                    reset,
                    crate::i18n::tr("key.page.reset_one"),
                    false,
                    reset.contains(pointer.0, pointer.1),
                );
                chip(
                    out,
                    unbind,
                    "×",
                    false,
                    unbind.contains(pointer.0, pointer.1),
                );
                if self.focus == Some(i) {
                    draw_focus_ring(out, row);
                }
            }
        });
        if rows.len() > g.visible {
            let track = Rect::new(g.list.right() - 6.0, g.list.y, 6.0, g.list.h);
            scrollbar(out, track, start, rows.len(), g.visible, false);
        }
    }
}
