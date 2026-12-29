//! 配方查询页的绘制逻辑（复用统一 `recipe_card` 卡片组件、`search_field` 与 `tab_styled`）。

use mw_items::lookup::{how_to_make, used_for, Stock};
use mw_items::{ItemRegistry, ItemStack};

use super::{Mode, RecipeScreen, COLS};
use crate::draw::{Align, DrawList, FontStyle, IconKind, Rect};
use crate::measure::FallbackMeasure;
use crate::recipe_window::{sources, Card, Cell};
use crate::theme::{PAD, SLOT_GAP, SLOT_SIZE};
use crate::tokens::{Breakpoint, FONT_CAPTION, FONT_H2};
use crate::widgets::{grid_width, panel_with_skin, search_field, slot, tab_styled, TabLayout};
use crate::Data;

impl RecipeScreen {
    /// 绘制全屏配方查询页（零发声）。
    pub fn draw(&self, data: &Data, inv: &dyn Stock, out: &mut DrawList) {
        self.draw_with_stock(data, inv, inv, out);
    }

    /// 同 [`Self::draw`]，另传不含附近箱子的 `own` 库存以标注“附近箱子里有”。
    pub(crate) fn draw_with_stock(
        &self,
        data: &Data,
        inv: &dyn Stock,
        own: &dyn Stock,
        out: &mut DrawList,
    ) {
        let reg = data.items;
        let tokens = out.look.tokens();
        out.fill(
            Rect::new(0.0, 0.0, self.size.0, self.size.1),
            tokens.bg_scrim,
        );
        panel_with_skin(
            out,
            self.rect,
            &crate::i18n::tr("ui.recipe.title"),
            "panel_workbench",
        );
        let search_box = Rect::new(
            self.rect.x + PAD,
            self.rect.y + 28.0,
            grid_width(COLS),
            24.0,
        );
        let hint = crate::i18n::tr("ui.recipe.search_hint");
        let hover = search_box.contains(self.pointer.0, self.pointer.1);
        let bp = Breakpoint::from_size(self.size.0, self.size.1);
        search_field(
            out,
            search_box,
            &self.query,
            &hint,
            true,
            hover,
            &FallbackMeasure,
            bp,
        );

        let mut hovered_item = None;
        for (r, id) in self.cells() {
            let hover = r.contains(self.pointer.0, self.pointer.1);
            if hover {
                hovered_item = Some(id);
            }
            slot(
                out,
                reg,
                r,
                Some(ItemStack::new(id, 1)),
                hover,
                self.selected == Some(id),
            );
        }
        if self.results.is_empty() {
            out.styled_text(
                search_box.x,
                search_box.bottom() + 12.0,
                crate::i18n::tr("ui.widget.picker.no_match"),
                FONT_CAPTION,
                FontStyle::Regular,
                Some(search_box.w),
                tokens.text_secondary,
                Align::Left,
            );
        }
        for (i, key) in [
            "ui.recipe.tab.how",
            "ui.recipe.tab.used",
            "ui.recipe.tab.tree",
        ]
        .iter()
        .enumerate()
        {
            let active = i == self.mode as usize;
            let t = self.tab(i);
            let hover = t.contains(self.pointer.0, self.pointer.1);
            tab_styled(
                out,
                t,
                &crate::i18n::tr(key),
                TabLayout::Horizontal,
                active,
                hover,
                false,
            );
        }
        let x = self.rect.x + grid_width(COLS) + 2.0 * PAD;
        if let Some(item) = self.selected {
            let name = crate::i18n::item_def_name(reg.get(item));
            out.styled_text(
                x,
                self.rect.y + 62.0,
                name,
                FONT_H2 - 2.0,
                FontStyle::Semibold,
                Some(220.0),
                tokens.text_primary,
                Align::Left,
            );
            if self.mode == Mode::Tree {
                out.styled_text(
                    x,
                    self.rect.y + 90.0,
                    crate::i18n::tr("ui.recipe.tree.open"),
                    FONT_CAPTION,
                    FontStyle::Regular,
                    Some(310.0),
                    tokens.text_secondary,
                    Align::Left,
                );
            } else {
                let list = if self.mode == Mode::HowToMake {
                    how_to_make(data.recipes, item, inv)
                } else {
                    used_for(data.recipes, item, inv)
                };
                let uses = self.mode == Mode::UsedFor;
                let extra = sources::origins(&self.book.sources, reg, item, uses);
                let total = list.len() + extra.len();
                if total == 0 {
                    out.styled_text(
                        x,
                        self.rect.y + 90.0,
                        crate::i18n::tr(if uses {
                            "ui.recipe.none"
                        } else {
                            "ui.recipe.no_source"
                        }),
                        FONT_CAPTION,
                        FontStyle::Regular,
                        Some(310.0),
                        tokens.text_secondary,
                        Align::Left,
                    );
                } else {
                    let page = self.page.min(total - 1);
                    out.styled_text(
                        self.rect.right() - PAD,
                        self.rect.y + 62.0,
                        crate::i18n::tr_args(
                            "ui.recipe.page",
                            &[
                                ("page", &(page + 1).to_string()),
                                ("total", &total.to_string()),
                            ],
                        ),
                        FONT_CAPTION,
                        FontStyle::MonoNumeric,
                        Some(90.0),
                        tokens.text_secondary,
                        Align::Right,
                    );
                    if let Some((recipe, avail)) = list.get(page) {
                        let from_nearby = avail.craftable
                            && !mw_items::lookup::availability(recipe, own).craftable;
                        crate::recipe_card::draw_with_nearby(
                            out,
                            reg,
                            recipe,
                            avail,
                            from_nearby,
                            self.book.tier(&recipe.station),
                            x,
                            self.rect.y + 88.0,
                            self.rect.right() - PAD,
                        );
                    } else {
                        let card = sources::card(&extra[page - list.len()], reg);
                        origin(out, reg, &card, x, self.rect.y + 92.0);
                    }
                }
            }
        } else {
            out.styled_text(
                x,
                self.rect.y + 70.0,
                crate::i18n::tr("ui.recipe.pick_hint"),
                FONT_CAPTION,
                FontStyle::Regular,
                Some(310.0),
                tokens.text_secondary,
                Align::Left,
            );
        }
        if let Some(id) = hovered_item {
            crate::tips::draw_item_tooltip(
                out,
                reg,
                ItemStack::new(id, 1),
                self.pointer.0,
                self.pointer.1,
                self.size,
            );
        }
    }
}

/// 配方表之外的一种来历：说明文字，下面是需要的物品和得到的物品。
fn origin(out: &mut DrawList, reg: &ItemRegistry, card: &Card, x: f32, y: f32) {
    let tokens = out.look.tokens();
    out.styled_text(
        x,
        y,
        card.note.clone().unwrap_or_default(),
        FONT_CAPTION,
        FontStyle::Regular,
        Some(310.0),
        tokens.text_primary,
        Align::Left,
    );
    let stack = |c: &Cell| match c {
        Cell::Item { stack, .. } => Some(*stack),
        _ => None,
    };
    // 一排六格，灶台菜那样的长清单折到下一排。
    let mut at = x;
    let mut row = y + 24.0;
    let mut used = 0;
    for (cells, is_output) in [(&card.inputs, false), (&card.outputs, true)] {
        if is_output && !card.inputs.is_empty() && !card.outputs.is_empty() {
            let arrow = Rect::new(at + 4.0, row + (SLOT_SIZE - 16.0) / 2.0, 16.0, 16.0);
            out.icon(arrow, IconKind::ArrowRight, tokens.text_secondary);
            at += 24.0;
        }
        for s in cells.iter().filter_map(stack) {
            if used == 6 {
                (at, row, used) = (x, row + SLOT_SIZE + SLOT_GAP, 0);
            }
            slot(
                out,
                reg,
                Rect::new(at, row, SLOT_SIZE, SLOT_SIZE),
                Some(s),
                false,
                false,
            );
            at += SLOT_SIZE + SLOT_GAP;
            used += 1;
        }
    }
}
