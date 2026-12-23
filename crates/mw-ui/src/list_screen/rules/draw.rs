//! 规则卡片编辑器的精密工控绘制：白/黑名单与全部/任一分段开关、放行计数徽章。

use super::{live, select, Editor, ListScreen};
use crate::console_frame::{
    draw_console_button, draw_console_card, draw_console_panel, draw_icon_badge,
};
use crate::draw::{Align, DrawList, FontStyle, IconKind, Rect};
use crate::i18n::{tr, tr_args};
use crate::theme::*;
use crate::tokens::FONT_CAPTION;
use crate::widgets::{
    draw_focus_ring, draw_segmented, grid_rects, slot, text_field, ButtonVariant, SegmentedState,
};
use mw_filter::{Cond, Join, Mode, Rule};
use mw_items::{ItemId, ItemRegistry, ItemStack};

fn passes(n: usize) -> String {
    tr_args("ui.rule.passes", &[("n", &n.to_string())])
}

fn mode_name(mode: Mode) -> String {
    tr(match mode {
        Mode::White => "ui.rule.white",
        Mode::Black => "ui.rule.black",
    })
}

/// 名单页上一行规则的摘要：名单类型和放行种数。
pub(in super::super) fn summary(text: &str, reg: &ItemRegistry) -> String {
    if text.starts_with(mw_filter::SCRIPT_PREFIX) {
        return tr("ui.rule.scripted");
    }
    match Rule::parse(text) {
        Ok(rule) => format!(
            "{} · {}",
            mode_name(rule.mode),
            passes(select(&rule, reg).len())
        ),
        Err(_) => tr("ui.rule.button"),
    }
}

/// 条件名与取值的显示。
fn describe(cond: &Cond, reg: &ItemRegistry) -> (String, String) {
    let (field, value) = match cond {
        Cond::Item(key) => (
            "ui.rule.item",
            reg.id(key)
                .map_or_else(|| key.clone(), |id| reg.get(id).name.clone()),
        ),
        Cond::Name(v) => ("ui.rule.name", v.clone()),
        Cond::Key(v) => ("ui.rule.key", v.clone()),
        Cond::Category(c) => ("ui.rule.cat", tr(&format!("ui.rule.cat_{c}"))),
        Cond::StackBelow(n) => ("ui.rule.stack", n.to_string()),
        Cond::Food => ("ui.rule.food", String::new()),
        Cond::Tool => ("ui.rule.tool", String::new()),
    };
    (tr(field), value)
}

impl ListScreen {
    pub(in super::super) fn draw_editor(
        &self,
        editor: &Editor,
        reg: &ItemRegistry,
        out: &mut DrawList,
    ) {
        let tokens = out.look.tokens();
        let l = self.layout(editor);
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let label = &self.rows[editor.row].label;
        draw_console_panel(
            out,
            l.panel,
            &tr_args("ui.rule.title", &[("row", label)]),
            Some(tokens.func_logistics.fg),
        );

        let w_txt = tr("ui.rule.white");
        let b_txt = tr("ui.rule.black");
        let mode_state = SegmentedState::new(usize::from(editor.rule.mode == Mode::Black));
        draw_segmented(out, l.mode, &[&w_txt, &b_txt], &mode_state, false);

        let all_txt = tr("ui.rule.all");
        let any_txt = tr("ui.rule.any");
        let join_state = SegmentedState::new(usize::from(editor.rule.join == Join::Any));
        draw_segmented(out, l.join, &[&all_txt, &any_txt], &join_state, false);

        for (i, ([not, field, value, del], card)) in
            l.cards.iter().zip(&editor.rule.cards).enumerate()
        {
            let yes = tr(if card.not {
                "ui.rule.no"
            } else {
                "ui.rule.yes"
            });
            let (name, text) = describe(&card.cond, reg);
            draw_console_button(
                out,
                *not,
                &yes,
                if card.not {
                    ButtonVariant::Danger
                } else {
                    ButtonVariant::Secondary
                },
                None,
                hover(*not),
                true,
            );
            draw_console_button(
                out,
                *field,
                &name,
                ButtonVariant::Secondary,
                None,
                hover(*field),
                true,
            );
            if !matches!(card.cond, Cond::Food | Cond::Tool) {
                let on = editor.focus == Some(i);
                if matches!(card.cond, Cond::Name(_) | Cond::Key(_)) {
                    let hint = tr("ui.rule.type");
                    text_field(out, *value, &text, &hint, on, hover(*value));
                } else {
                    draw_console_card(out, *value, on.then_some(tokens.border_focus));
                    if on {
                        draw_focus_ring(out, *value);
                    }
                    let (shown, color) = match (&card.cond, text.is_empty()) {
                        (Cond::Item(_), true) => (tr("ui.rule.pick"), tokens.text_secondary),
                        (_, true) if !on => (tr("ui.rule.type"), tokens.text_secondary),
                        _ => (text, tokens.text_primary),
                    };
                    out.styled_text(
                        value.x + 6.0,
                        value.y + 4.0,
                        shown,
                        FONT_CAPTION,
                        FontStyle::Regular,
                        Some((value.w - 10.0).max(20.0)),
                        color,
                        Align::Left,
                    );
                }
            }
            draw_console_button(
                out,
                *del,
                "×",
                ButtonVariant::Ghost,
                None,
                hover(*del),
                true,
            );
        }
        draw_console_button(
            out,
            l.add,
            &tr("ui.rule.add"),
            ButtonVariant::Secondary,
            Some(IconKind::Plus),
            hover(l.add),
            true,
        );
        self.draw_preview(editor, reg, out, (l.panel.x + PAD, l.preview_y));
        for (r, &id) in l.candidates.iter().zip(&self.candidates) {
            slot(out, reg, *r, Some(ItemStack::new(id, 1)), hover(*r), false);
        }
        let [ok, code, remove, back] = l.buttons;
        for (r, key, variant) in [
            (ok, "ui.rule.ok", ButtonVariant::Primary),
            (code, "ui.rule.code", ButtonVariant::Secondary),
            (remove, "ui.rule.remove", ButtonVariant::Danger),
            (back, "ui.rule.back", ButtonVariant::Ghost),
        ] {
            if r.w > 0.0 {
                draw_console_button(out, r, &tr(key), variant, None, hover(r), true);
            }
        }
    }

    /// 放行种数徽章与首批放行物品预览行。
    fn draw_preview(
        &self,
        editor: &Editor,
        reg: &ItemRegistry,
        out: &mut DrawList,
        (x, y): (f32, f32),
    ) {
        let tokens = out.look.tokens();
        let Some(rule) = live(&editor.rule) else {
            out.styled_text(
                x,
                y,
                tr("ui.rule.empty"),
                FONT_CAPTION,
                FontStyle::Regular,
                None,
                tokens.text_secondary,
                Align::Left,
            );
            return;
        };
        let mut cache = editor.preview.borrow_mut();
        if cache.as_ref().is_none_or(|c| c.0 != rule) {
            let ids = select(&rule, reg);
            *cache = Some((rule, ids));
        }
        let Some((_, ids)) = cache.as_ref() else {
            return;
        };
        let sem = if ids.is_empty() {
            tokens.func_power
        } else {
            tokens.func_logistics
        };
        draw_icon_badge(
            out,
            Rect::new(x, y - 2.0, 152.0, 16.0),
            Some(IconKind::Logistics),
            &passes(ids.len()),
            sem,
            true,
        );
        let cells = grid_rects(x, y + 18.0, super::super::COLS, 1);
        for (r, &id) in cells.into_iter().zip(ids) {
            let stack = Some(ItemStack::new(ItemId(id), 1));
            let hover = r.contains(self.pointer.0, self.pointer.1);
            slot(out, reg, r, stack, hover, false);
        }
    }
}
