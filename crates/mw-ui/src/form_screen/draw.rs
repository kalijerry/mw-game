//! 设置表单页的精密工控绘制：朝向/推拉徽标、分段开关、等宽数值步进与模糊搜索选择器。

use super::{FormField, FormScreen, COLS, STEPS};
use crate::console_frame::{
    draw_console_button, draw_console_card, draw_console_panel, draw_console_scrim, draw_icon_badge,
};
use crate::draw::{Align, DrawList, FontStyle, IconKind, Rect};
use crate::i18n::item_def_name;
use crate::theme::PAD;
use crate::tokens::FONT_CAPTION;
use crate::widgets::{
    draw_focus_ring, draw_segmented, slot, tooltip, ButtonVariant, SegmentedState,
};
use mw_items::{ItemId, ItemRegistry, ItemStack};

impl FormScreen {
    pub fn draw(&self, reg: &ItemRegistry, out: &mut DrawList) {
        let tokens = out.look.tokens();
        draw_console_scrim(out, self.size);
        draw_console_panel(out, self.rect, &self.title, Some(tokens.func_logistics.fg));

        // 标题栏右侧简洁方向徽标（有推/拉方向选项时可视化展示）。
        if let Some(FormField::Choice { options, at, .. }) = self.fields.first() {
            if options.len() == 2 {
                if let Some(dir_text) = options.get(*at) {
                    let (icon, sem) = if *at == 0 {
                        (IconKind::ArrowRight, tokens.func_logistics)
                    } else {
                        (IconKind::ArrowLeft, tokens.func_fluid)
                    };
                    draw_icon_badge(
                        out,
                        Rect::new(
                            self.rect.right() - PAD - 78.0,
                            self.rect.y + 4.0,
                            78.0,
                            17.0,
                        ),
                        Some(icon),
                        dir_text,
                        sem,
                        false,
                    );
                }
            }
        }

        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let stack = |id: ItemId| Some(ItemStack::new(id, 1));
        for (row, field) in self.fields.iter().enumerate() {
            let at = self.label_rect(row);
            let label = match field {
                FormField::Choice { label, .. }
                | FormField::Number { label, .. }
                | FormField::Items { label, .. } => label,
            };
            out.styled_text(
                at.x,
                at.y + 11.0,
                label,
                FONT_CAPTION,
                FontStyle::Regular,
                Some((at.w - 4.0).max(20.0)),
                tokens.text_secondary,
                Align::Left,
            );
            match field {
                FormField::Choice { options, at, .. } => {
                    let r = self.choice_rect(row);
                    if (2..=3).contains(&options.len()) {
                        let refs: Vec<&str> = options.iter().map(String::as_str).collect();
                        let state = SegmentedState::new(*at);
                        draw_segmented(out, r, &refs, &state, false);
                    } else {
                        let shown = options.get(*at).map_or("", String::as_str);
                        draw_console_button(
                            out,
                            r,
                            shown,
                            ButtonVariant::Secondary,
                            None,
                            hover(r),
                            true,
                        );
                    }
                }
                FormField::Number { value, .. } => {
                    let rects = self.step_rects(row);
                    for (r, (_, name)) in rects.into_iter().zip(STEPS) {
                        draw_console_button(
                            out,
                            r,
                            name,
                            ButtonVariant::Secondary,
                            None,
                            hover(r),
                            true,
                        );
                    }
                    let box_x = rects[1].right() + 2.0;
                    let box_w = (rects[2].x - box_x - 2.0).max(0.0);
                    let readout = Rect::new(box_x, rects[1].y, box_w, rects[1].h);
                    draw_console_card(out, readout, None);
                    out.styled_text(
                        readout.x + readout.w * 0.5,
                        readout.y + 7.0,
                        value.to_string(),
                        FONT_CAPTION,
                        FontStyle::MonoNumeric,
                        Some((readout.w - 4.0).max(12.0)),
                        tokens.text_primary,
                        Align::Center,
                    );
                }
                FormField::Items { items, .. } => {
                    if row == self.selected {
                        draw_focus_ring(out, at);
                    }
                    for (r, &id) in self.chips(row, items.len()).into_iter().zip(items) {
                        slot(out, reg, r, stack(id), hover(r), false);
                    }
                }
            }
        }

        let mut tip = None;
        if self.has_items() {
            out.styled_text(
                self.rect.x + PAD,
                self.row_y(self.fields.len()) + 2.0,
                crate::i18n::tr("ui.list.candidates"),
                FONT_CAPTION,
                FontStyle::Semibold,
                None,
                tokens.text_secondary,
                Align::Left,
            );
            let matched = self.picker.match_items(&self.candidates, None, Some(reg));
            let vis = self.picker.visible(&matched, COLS, self.vis_cand_rows());
            let total = if self.picker.show_all || !self.picker.query.trim().is_empty() {
                reg.len()
            } else {
                self.candidates.len()
            };
            self.picker
                .draw_bar(out, self.search_bar(), self.pointer, matched.len(), total);
            let taken: &[ItemId] = match self.fields.get(self.selected) {
                Some(FormField::Items { items, .. }) => items,
                _ => &[],
            };
            for (r, &(id, _)) in self.candidate_cells(vis.len()).into_iter().zip(vis) {
                let h = hover(r);
                slot(out, reg, r, stack(id), h, taken.contains(&id));
                if h && (id.0 as usize) < reg.len() {
                    tip = Some(item_def_name(reg.get(id)));
                }
            }
        }

        let (apply, remove, cancel) = self.buttons();
        let tr = crate::i18n::tr;
        draw_console_button(
            out,
            apply,
            &tr("ui.label.apply"),
            ButtonVariant::Primary,
            Some(IconKind::Check),
            hover(apply),
            true,
        );
        if let Some(r) = remove {
            draw_console_button(
                out,
                r,
                &tr("ui.form.remove"),
                ButtonVariant::Danger,
                Some(IconKind::Warn),
                hover(r),
                true,
            );
        }
        draw_console_button(
            out,
            cancel,
            &tr("ui.label.cancel"),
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
