//! 配方查询页的绘制逻辑（复用统一 `recipe_card` 卡片组件、`search_field` 与 `tab_styled`）。

use mw_items::lookup::{how_to_make, used_for};
use mw_items::{Inventory, ItemStack};

use super::{Mode, RecipeScreen, COLS};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::measure::FallbackMeasure;
use crate::theme::PAD;
use crate::tokens::{Breakpoint, FONT_CAPTION, FONT_H2};
use crate::widgets::{grid_width, panel_with_skin, search_field, slot, tab_styled, TabLayout};
use crate::Data;

impl RecipeScreen {
    /// 绘制全屏配方查询页（零发声）。
    pub fn draw(&self, data: &Data, inv: &Inventory, out: &mut DrawList) {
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
                if list.is_empty() {
                    out.styled_text(
                        x,
                        self.rect.y + 90.0,
                        crate::i18n::tr("ui.recipe.none"),
                        FONT_CAPTION,
                        FontStyle::Regular,
                        Some(310.0),
                        tokens.text_secondary,
                        Align::Left,
                    );
                } else {
                    let page = self.page.min(list.len() - 1);
                    out.styled_text(
                        self.rect.right() - PAD,
                        self.rect.y + 62.0,
                        crate::i18n::tr_args(
                            "ui.recipe.page",
                            &[
                                ("page", &(page + 1).to_string()),
                                ("total", &list.len().to_string()),
                            ],
                        ),
                        FONT_CAPTION,
                        FontStyle::MonoNumeric,
                        Some(90.0),
                        tokens.text_secondary,
                        Align::Right,
                    );
                    let (recipe, avail) = &list[page];
                    crate::recipe_card::draw(
                        out,
                        reg,
                        recipe,
                        avail,
                        self.book.tier(&recipe.station),
                        x,
                        self.rect.y + 88.0,
                        self.rect.right() - PAD,
                    );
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
