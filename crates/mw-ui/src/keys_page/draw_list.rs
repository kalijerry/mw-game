//! 按键页的动作列表：可改的动作行和写死的键。

use super::draw::{center_text, chip};
use super::layout::Geometry;
use super::tabs::Fixed;
use super::{KeysPage, Row, Tab};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::keybinds::key_label;
use crate::settings::Settings;
use crate::skin::Look;
use crate::tokens::{Radius, FONT_BODY, FONT_CAPTION};
use crate::widgets::{draw_focus_ring, scrollbar};

/// 写死的键：名称、键名，行尾写“不可改”。
fn fixed_row(g: &Geometry, line: usize, pointer: (f32, f32), f: &Fixed, out: &mut DrawList) {
    let tokens = out.look.tokens();
    let [row, key, reset, _] = KeysPage::row_rects(g, line);
    if row.contains(pointer.0, pointer.1) {
        out.fill_rounded(row, Radius::R1.corners(), tokens.surface_elevated);
    }
    let y = row.y + (row.h - FONT_BODY) * 0.5;
    out.styled_text(
        row.x + 6.0,
        y,
        crate::i18n::tr(f.name),
        FONT_BODY,
        FontStyle::Regular,
        Some(row.w * 0.4),
        tokens.text_secondary,
        Align::Left,
    );
    out.styled_text(
        key.right(),
        y,
        crate::i18n::tr(f.keys),
        FONT_CAPTION,
        FontStyle::MonoNumeric,
        Some(row.w * 0.5),
        tokens.text_secondary,
        Align::Right,
    );
    let tag = Rect::new(reset.x, row.y, row.right() - reset.x, row.h);
    center_text(
        out,
        tag,
        crate::i18n::tr("key.page.fixed.tag"),
        FontStyle::Regular,
        tokens.text_disabled,
    );
}

impl KeysPage {
    pub(super) fn draw_list(
        &self,
        g: &Geometry,
        pointer: (f32, f32),
        s: &Settings,
        out: &mut DrawList,
    ) {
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
            for (line, (i, row)) in rows
                .iter()
                .enumerate()
                .skip(start)
                .take(g.visible)
                .enumerate()
            {
                let a = match row {
                    Row::Action(a) => a,
                    Row::Fixed(f) => {
                        fixed_row(g, line, pointer, f, out);
                        if self.focus == Some(i) {
                            draw_focus_ring(out, Self::row_rects(g, line)[0]);
                        }
                        continue;
                    }
                };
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
                    if self.tab.holds(&a.scene) {
                        tokens.text_primary
                    } else {
                        tokens.text_secondary
                    },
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
                } else if let Some(t) = Tab::of(&a.scene) {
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
