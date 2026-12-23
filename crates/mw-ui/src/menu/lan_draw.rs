//! “对局域网开放”页的绘制。

use super::lan::{LanPage, CHEATS, NAME, PASSWORD};
use super::Menu;
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::theme::PAD;
use crate::tokens::{Radius, FONT_BODY, FONT_CAPTION, FONT_H2};
use crate::widgets::{
    draw_button, draw_focus_ring, text_field, ButtonOptions, ButtonState, ButtonVariant,
};

impl Menu {
    pub(super) fn draw_lan(&self, out: &mut DrawList) {
        let Some(lan) = &self.lan else {
            return;
        };
        let tokens = out.look.tokens();
        let p = LanPage::panel(self.size);
        let inner = (p.w - 2.0 * PAD).max(60.0);
        out.skin("panel", p, |out| {
            out.fill_rounded(p, Radius::R3.corners(), tokens.surface_base.with_alpha(238));
            out.frame_rounded(p, Radius::R3.corners(), tokens.border_default, 1.5);
        });
        let line = |out: &mut DrawList, y: f32, text: String, size: f32, color| {
            let style = FontStyle::Regular;
            out.styled_text(
                p.x + PAD,
                y,
                text,
                size,
                style,
                Some(inner),
                color,
                Align::Left,
            );
        };
        let title = crate::i18n::tr("ui.menu.lan");
        line(out, p.y + 10.0, title, FONT_H2, tokens.text_primary);
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let count = lan.count();
        if let Some(address) = &lan.status.address {
            let found = crate::i18n::tr("ui.lan.found");
            line(out, p.y + 44.0, found, FONT_CAPTION, tokens.text_secondary);
            line(
                out,
                p.y + 62.0,
                address.clone(),
                FONT_H2,
                tokens.text_primary,
            );
            let players = if lan.status.players.is_empty() {
                crate::i18n::tr("ui.lan.nobody")
            } else {
                let names = lan.status.players.join("、");
                crate::i18n::tr_args("ui.lan.players", &[("names", &names)])
            };
            line(out, p.y + 100.0, players, FONT_BODY, tokens.text_primary);
            if lan.status.cheats {
                let on = crate::i18n::tr("ui.lan.cheats_open");
                line(out, p.y + 128.0, on, FONT_CAPTION, tokens.text_primary);
            }
            let running = crate::i18n::tr("ui.lan.running");
            line(
                out,
                p.y + 190.0,
                running,
                FONT_CAPTION,
                tokens.text_secondary,
            );
        } else {
            let fields = [
                (NAME, "ui.lan.name", lan.name.clone()),
                (
                    PASSWORD,
                    "ui.lan.password",
                    "*".repeat(lan.password.chars().count()),
                ),
            ];
            for (i, label, value) in fields {
                let r = lan.item(self.size, i);
                let label = crate::i18n::tr(label);
                line(out, r.y - 17.0, label, FONT_CAPTION, tokens.text_secondary);
                text_field(out, r, &value, "", lan.focus == i, hover(r));
                if lan.focus == i {
                    draw_focus_ring(out, r);
                }
            }
            let r = lan.item(self.size, CHEATS);
            let key = if lan.cheats {
                "ui.lan.cheats_on"
            } else {
                "ui.lan.cheats_off"
            };
            let opts = ButtonOptions {
                variant: ButtonVariant::Secondary,
                state: ButtonState {
                    hover: hover(r),
                    active: lan.cheats,
                    focused: lan.focus == CHEATS,
                    ..ButtonState::default()
                },
                ..ButtonOptions::default()
            };
            draw_button(out, r, &crate::i18n::tr(key), &opts);
            for (i, key) in ["ui.lan.note", "ui.lan.note_trust"].into_iter().enumerate() {
                let y = p.y + 182.0 + i as f32 * 17.0;
                let note = crate::i18n::tr(key);
                line(out, y, note, FONT_CAPTION, tokens.text_secondary);
            }
            let problem = lan.problem.map(crate::i18n::tr);
            if let Some(text) = problem.or_else(|| lan.status.error.clone()) {
                line(out, p.y + 226.0, text, FONT_CAPTION, tokens.func_danger.fg);
            }
        }
        let open = lan.status.is_open();
        let first = if open { "ui.lan.close" } else { "ui.lan.open" };
        let buttons = [
            (count - 2, first, ButtonVariant::Primary),
            (count - 1, "ui.lab.back", ButtonVariant::Ghost),
        ];
        for (i, key, variant) in buttons {
            let r = lan.item(self.size, i);
            let opts = ButtonOptions {
                variant,
                state: ButtonState {
                    hover: hover(r),
                    focused: lan.focus == i,
                    ..ButtonState::default()
                },
                ..ButtonOptions::default()
            };
            draw_button(out, r, &crate::i18n::tr(key), &opts);
        }
    }
}
