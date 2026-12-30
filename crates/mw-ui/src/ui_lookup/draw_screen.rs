//! 从 `ui_lookup` 拆出：`draw_screen`。

use super::*;

impl Ui {
    /// 只画打开的界面，不画快捷栏和准星；支持的窗口旁再叠画左收藏栏、右查询栏和配方窗口。
    pub fn draw_screen(
        &self,
        data: &Data,
        player: &PlayerInv,
        machine: Option<&dyn MachineModel>,
        out: &mut DrawList,
    ) {
        self.text_sel.begin(out);
        self.paint_screen(data, player, machine, out);
        self.text_sel.end(out);
    }

    fn paint_screen(
        &self,
        data: &Data,
        player: &PlayerInv,
        machine: Option<&dyn MachineModel>,
        out: &mut DrawList,
    ) {
        if let Some(flow) = &self.flow {
            out.set_look(self.settings.look());
            if let crate::ui::Screen::Vault(v) = &self.screen {
                let pool = v.ingredient_pool(data.items, player);
                flow.draw_with_pool(data.items, &pool, out);
            } else {
                flow.draw(data.items, &player.inv, out);
            }
            return;
        }
        let defer_workbench_tip = self.scope.recipe_panel && !self.overlay_hidden;
        let workbench_tip = self.shifted_screen(data, player, machine, out, defer_workbench_tip);
        let Some(lay) = self.layout_3col() else {
            if let Some((stack, x, y)) = workbench_tip {
                crate::tips::draw_item_tooltip(out, data.items, stack, x, y, self.size);
            }
            self.draw_overlay_restore(out);
            return;
        };
        let full_recipes = data.recipes;
        let scoped = self.scope.cached_recipes(data.recipes, &self.dock.cache);
        let data = Data {
            items: data.items,
            recipes: &scoped,
        };
        let marks = &self.settings.bookmarks;
        let view = DockView {
            items: data.items,
            recipes: data.recipes,
            inv: &player.inv,
        };
        out.set_look(self.settings.look());
        let stock = crate::card_stock::with_nearby(&self.screen, &data, player, &self.nearby_stock);
        let page =
            self.dock
                .window
                .page_with_stock(&data, &stock.total, &stock.own, &self.dock.book);
        if page.is_some() {
            out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        }
        let place = lay.right_dock.map(|r| placement_from(r, lay.center_shift));
        if let Some(place) = place {
            self.dock
                .draw(place, view, marks, &self.bookmarks.search_history, out);
        }
        self.rail.draw(
            lay.rail,
            &self.bookmarks,
            &data,
            &player.inv,
            self.touch,
            out,
        );
        let tier_now = crate::bookmark_rail::craft_btn::screen_tier(&self.screen);
        if let Some(page) = &page {
            let tier = page
                .categories
                .get(page.category)
                .and_then(|s| self.dock.book.tier(s));
            let extra = self.extra_container_snaps(data.items);
            let fill = fill_previews_for(
                &self.screen,
                machine,
                full_recipes,
                &data,
                player,
                page,
                &extra,
            );
            crate::recipe_window::draw(
                out,
                data.items,
                lay.recipe_area,
                page,
                tier,
                &fill,
                &self.bookmarks,
                self.dock.window.can_go_forward(),
                self.dock.pointer,
            );
            crate::bookmark_rail::craft_tip::draw_recipe_window_tip(
                &self.dock.window,
                lay.recipe_area,
                page,
                &fill,
                &self.bookmarks,
                &data,
                player,
                &extra,
                tier_now,
                self.dock.pointer,
                self.size,
                out,
            );
        }
        self.rail.draw_tip(
            lay.rail,
            &self.bookmarks,
            &data,
            player,
            tier_now,
            self.size,
            self.touch,
            out,
        );
        if let Some(place) = place {
            self.dock.draw_tip(
                place,
                view,
                marks,
                &self.bookmarks.search_history,
                self.size,
                out,
            );
        }
        self.draw_pad_atlas_overlay(lay, place, &data, player, out);
        if let Some((stack, x, y)) = workbench_tip {
            // 窄屏抽屉可以盖住工作台格子，此时让可见的控件接管提示。
            let covered = lay.rail.contains(x, y)
                || lay.right_dock.is_some_and(|r| r.contains(x, y))
                || lay.dock_toggle.is_some_and(|r| r.contains(x, y));
            if !covered
                && !self.dock.window.is_open()
                && !self.rail.is_dragging()
                && self.rail.preset.is_none()
                && self.col_nav.action_menu.is_none()
            {
                crate::tips::draw_item_tooltip(out, data.items, stack, x, y, self.size);
            }
        }
    }
}
