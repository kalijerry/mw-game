//! 物品名单页的精密工控绘制与模糊搜索物品选择器。

use super::*;
use crate::console_frame::{
    draw_console_button, draw_console_card, draw_console_panel, draw_console_scrim,
};
use crate::draw::{FontStyle, IconKind};
use crate::i18n::item_def_name;
use crate::tokens::FONT_CAPTION;
use crate::widgets::{draw_focus_ring, slot, tooltip, ButtonVariant};

impl ListScreen {
    pub fn draw(&self, reg: &ItemRegistry, out: &mut DrawList) {
        let tokens = out.look.tokens();
        draw_console_scrim(out, self.size);
        if let Some(editor) = &self.editor {
            return self.draw_editor(editor, reg, out);
        }
        draw_console_panel(out, self.rect, &self.title, Some(tokens.func_logistics.fg));
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let stack = |id: ItemId| Some(ItemStack::new(id, 1));
        for (n, row) in self.rows.iter().enumerate() {
            let label = self.row_label(n);
            let on = n == self.selected;
            draw_console_card(out, label, on.then_some(tokens.border_focus));
            if on {
                draw_focus_ring(out, label);
            }
            out.styled_text(
                label.x + 6.0,
                label.y + 11.0,
                &row.label,
                FONT_CAPTION,
                if on {
                    FontStyle::Semibold
                } else {
                    FontStyle::Regular
                },
                Some((label.w - 10.0).max(20.0)),
                tokens.text_primary,
                Align::Left,
            );
            let rb = self.rule_button(n);
            draw_console_button(
                out,
                rb,
                &crate::i18n::tr("ui.rule.button"),
                ButtonVariant::Secondary,
                None,
                hover(rb),
                true,
            );
            if let Some(text) = &row.rule {
                let r = self.summary(n);
                draw_console_button(
                    out,
                    r,
                    &rules::summary(text, reg),
                    ButtonVariant::Secondary,
                    Some(IconKind::Logistics),
                    hover(r),
                    true,
                );
                continue;
            }
            for (r, &id) in self.chips(n).into_iter().zip(&row.items) {
                slot(out, reg, r, stack(id), hover(r), false);
            }
        }
        out.styled_text(
            self.rect.x + PAD,
            self.row_y(self.rows.len()) + 2.0,
            crate::i18n::tr("ui.list.candidates"),
            FONT_CAPTION,
            FontStyle::Semibold,
            None,
            tokens.text_secondary,
            Align::Left,
        );
        let matched = self
            .picker
            .match_items(&self.candidates, Some(&self.keys), Some(reg));
        let vis = self.picker.visible(&matched, COLS, self.vis_cand_rows());
        let total = if self.picker.show_all || !self.picker.query.trim().is_empty() {
            reg.len()
        } else {
            self.candidates.len()
        };
        self.picker
            .draw_bar(out, self.search_bar(), self.pointer, matched.len(), total);
        let mut tip = None;
        for (r, &(id, _)) in self.candidate_cells(vis.len()).into_iter().zip(vis) {
            let taken = self.rows[self.selected].items.contains(&id);
            let h = hover(r);
            slot(out, reg, r, stack(id), h, taken);
            if h && (id.0 as usize) < reg.len() {
                tip = Some(item_def_name(reg.get(id)));
            }
        }
        let (apply, cancel) = self.buttons();
        draw_console_button(
            out,
            apply,
            &crate::i18n::tr("ui.label.apply"),
            ButtonVariant::Primary,
            Some(IconKind::Check),
            hover(apply),
            true,
        );
        draw_console_button(
            out,
            cancel,
            &crate::i18n::tr("ui.label.cancel"),
            ButtonVariant::Secondary,
            Some(IconKind::Close),
            hover(cancel),
            true,
        );
        if let Some(name) = tip {
            tooltip(out, &name, self.pointer.0, self.pointer.1, self.size);
        }
    }
}
