//! 调度窗口与手持请求器的精密工控绘制：模块槽、模糊物品选择器、数量步进与按钮。

use super::*;
use crate::console_frame::{
    draw_console_button, draw_console_card, draw_console_panel, draw_console_scrim,
};
use crate::draw::{Align, DrawList, FontStyle, IconKind};
use crate::i18n::item_def_name;
use crate::theme::PAD;
use crate::tokens::FONT_CAPTION;
use crate::widgets::{draw_focus_ring, slot, tooltip, ButtonVariant};
use mw_items::ItemStack;

impl RouteScreen {
    /// 按普通调度页或请求器页绘制。
    pub fn draw(&self, reg: &ItemRegistry, out: &mut DrawList) {
        let tokens = out.look.tokens();
        draw_console_scrim(out, self.size);
        draw_console_panel(out, self.rect, &self.title, Some(tokens.func_logistics.fg));
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let matched = self.matched_items(Some(reg));
        let vis = self.picker.visible(&matched, COLS, self.vis_cand_rows());
        let total = if self.picker.show_all
            || self
                .order
                .as_ref()
                .map_or(!self.picker.query.trim().is_empty(), |o| {
                    !o.typed.trim().is_empty() && self.pick.is_none()
                }) {
            reg.len()
        } else {
            self.candidates.len()
        };

        if let Some(order) = &self.order {
            self.draw_order(out, order, matched.len(), total);
            if !order.bound {
                return;
            }
        } else {
            for i in 0..self.capacity() {
                let r = self.mod_row(i);
                let has = self.mods.get(i).is_some();
                draw_console_card(out, r, has.then_some(tokens.func_logistics.border));
                if let Some(m) = self.mods.get(i) {
                    out.styled_text(
                        r.x + 6.0,
                        r.y + 2.0,
                        m,
                        FONT_CAPTION,
                        FontStyle::MonoNumeric,
                        Some((r.w - 10.0).max(20.0)),
                        tokens.text_primary,
                        Align::Left,
                    );
                    let db = self.del_btn(i);
                    draw_console_button(out, db, "×", ButtonVariant::Danger, None, hover(db), true);
                }
            }
        }

        let y = self.param_y();
        out.styled_text(
            self.rect.x + PAD,
            y + 3.0,
            crate::i18n::tr_args("ui.route.amount", &[("n", &self.amount.to_string())]),
            FONT_CAPTION,
            FontStyle::MonoNumeric,
            Some(144.0),
            tokens.text_primary,
            Align::Left,
        );
        for (r, step) in self.step_btns().into_iter().zip(STEPS) {
            draw_console_button(
                out,
                r,
                &format!("{step:+}"),
                ButtonVariant::Secondary,
                None,
                hover(r),
                true,
            );
        }

        if self.order.is_none() {
            self.picker
                .draw_bar(out, self.search_bar(), self.pointer, matched.len(), total);
        }

        let mut tip = None;
        for (r, (id, key)) in self.cand_cells_for(vis.len()).into_iter().zip(vis) {
            let stack = Some(ItemStack::new(*id, 1));
            let h = hover(r);
            slot(out, reg, r, stack, h, false);
            if self.pick.as_ref().is_some_and(|(pid, _)| pid == id) {
                draw_focus_ring(out, r);
            }
            if h && (id.0 as usize) < reg.len() {
                tip = Some(format!("{} ({key})", item_def_name(reg.get(*id))));
            }
        }

        if self.order.is_some() {
            if let Some(name) = tip {
                tooltip(out, &name, self.pointer.0, self.pointer.1, self.size);
            }
            return;
        }

        let can_add = self.mods.len() < self.capacity();
        for (r, kind) in self.add_btns().into_iter().zip(ADDS) {
            let label = crate::i18n::tr(&format!("ui.route.add.{kind}"));
            draw_console_button(
                out,
                r,
                &label,
                ButtonVariant::Secondary,
                None,
                hover(r),
                can_add,
            );
        }
        let (minus, plus) = self.kit_btns();
        out.styled_text(
            self.rect.x + PAD,
            minus.y + 3.0,
            crate::i18n::tr_args("ui.route.kits", &[("n", &self.kits.to_string())]),
            FONT_CAPTION,
            FontStyle::MonoNumeric,
            Some(86.0),
            tokens.text_secondary,
            Align::Left,
        );
        draw_console_button(
            out,
            minus,
            "-",
            ButtonVariant::Secondary,
            None,
            hover(minus),
            true,
        );
        draw_console_button(
            out,
            plus,
            "+",
            ButtonVariant::Secondary,
            None,
            hover(plus),
            true,
        );
        self.draw_hand(out);
        let (apply, cancel) = self.bottom_btns();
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
