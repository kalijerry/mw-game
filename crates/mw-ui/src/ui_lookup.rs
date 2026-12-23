//! 左侧收藏栏、右侧查询栏和配方窗口的主事件分发与叠画入口。

use mw_items::PlayerInv;

use crate::action::UiAction;
use crate::draw::{DrawList, Rect};
use crate::input::{Key, UiEvent};
use crate::inventory_screen::fill::fill_previews_for;
use crate::lookup_dock::{placement_from, DockMode, DockView};
use crate::machine::MachineModel;
use crate::theme::SCRIM;
use crate::ui::{Data, Ui};
use crate::ui_audio::UiSound;

impl Ui {
    /// `machine` 仅在机器界面打开时使用。
    pub fn event(
        &mut self,
        ev: &UiEvent,
        data: &Data,
        player: &mut PlayerInv,
        machine: Option<&mut dyn MachineModel>,
    ) -> Vec<UiAction> {
        if let UiEvent::Tick { dt } = *ev {
            self.rail.tick(dt);
        }
        if let Some(flow) = self.flow.as_mut() {
            let close = flow.event(&crate::ui_dock::flow_event(ev), &player.inv);
            let chain_req = flow.take_chain_request();
            self.sounds.extend(flow.take_sounds());
            if close {
                self.flow = None;
            }
            if let Some((key, count, mode, reuse_held)) = chain_req {
                return self.trigger_flow_chain(&key, count, mode, reuse_held, data, player);
            }
            return vec![];
        }
        if let Some(mut dlg) = self.rail.preset.take() {
            let scoped = self.scope.cached_recipes(data.recipes, &self.dock.cache);
            let sd = Data {
                items: data.items,
                recipes: &scoped,
            };
            let out = dlg.event(self.size, self.touch, ev, &sd, &mut self.bookmarks);
            self.sounds.extend(dlg.take_sounds());
            if let Some(gid) = out.imported_group_id {
                self.rail.active_group = Some(gid);
            }
            if !out.close {
                self.rail.preset = Some(dlg);
            }
            let mut actions = out.actions;
            if out.changed {
                actions.push(UiAction::BookmarksChanged);
            }
            return actions;
        }
        if let Some(actions) = self.handle_overlay_toggle(ev) {
            self.drain_dock_sounds(&actions);
            return actions;
        }
        let Some(lay) = self.layout_3col() else {
            self.dock.focus = false;
            self.dock.window.close();
            return self.screen_event(ev, data, player, machine);
        };
        if let UiEvent::Move { x, y } = *ev {
            self.dock.pointer = (x, y);
        }
        let place = lay.right_dock.map(|r| placement_from(r, lay.center_shift));
        let scoped = self.scope.cached_recipes(data.recipes, &self.dock.cache);
        let scoped_data = Data {
            items: data.items,
            recipes: &scoped,
        };
        if let Some(actions) = self.window_event(lay, place, ev, &scoped_data, player) {
            self.drain_dock_sounds(&actions);
            return actions;
        }
        if let Some(actions) = self.handle_dock_drawer_toggle(lay, ev) {
            self.drain_dock_sounds(&actions);
            return actions;
        }
        if let Some(actions) =
            self.handle_three_col_pad(lay, place, ev, &scoped_data, player, machine.as_deref())
        {
            self.drain_dock_sounds(&actions);
            return actions;
        }
        let was_rail_drawer = self.rail.drawer_open();
        let rail_out = self
            .rail
            .event(lay.rail, ev, &mut self.bookmarks, self.touch);
        if !was_rail_drawer && self.rail.drawer_open() {
            self.dock.set_drawer_open(false);
        }
        if rail_out.consumed {
            if let Some(lookup) = rail_out.lookup {
                self.apply_rail_lookup(lookup, &scoped_data, &player.inv);
            }
            let mut actions = rail_out.actions;
            if let Some(trigger) = rail_out.chain_craft {
                actions.extend(self.trigger_rail_chain(trigger, &scoped_data, player));
            }
            if rail_out.changed {
                actions.push(UiAction::BookmarksChanged);
            }
            self.drain_dock_sounds(&actions);
            return actions;
        }
        if let Some(actions) =
            self.handle_bookmark_key(lay, ev, &scoped_data, player, machine.as_deref())
        {
            self.drain_dock_sounds(&actions);
            return actions;
        }
        let open = self.dock.window.is_open();
        if let Some((key @ (Key::Recipes | Key::LookupRecipes | Key::LookupUses), _)) =
            ev.key_info()
        {
            if !self.dock.focus && !open {
                if let Some(item) = self.hovered(&scoped_data, player, machine.as_deref()) {
                    match key {
                        Key::LookupRecipes => self.dock.show(item, DockMode::HowToMake),
                        Key::LookupUses => self.dock.show(item, DockMode::UsedFor),
                        _ => self.dock.look_up(item),
                    }
                    let sounds = self.dock.take_sounds();
                    if sounds.is_empty() {
                        self.push_sound(UiSound::Click);
                    } else {
                        self.sounds.extend(sounds);
                    }
                    return vec![];
                }
            }
        }
        if let Some(place) = place {
            let marks = &mut self.settings.bookmarks;
            let before = marks.len();
            let view = DockView {
                items: scoped_data.items,
                recipes: scoped_data.recipes,
                inv: &player.inv,
            };
            if let Some(mut actions) =
                self.dock
                    .event(place, &ev.legacy(), view, marks, &mut self.bookmarks)
            {
                if self.settings.bookmarks.len() != before {
                    actions.push(UiAction::SettingsChanged(Box::new(self.settings.clone())));
                }
                self.drain_dock_sounds(&actions);
                return actions;
            }
        }
        let ev = match ev {
            UiEvent::Move { .. } if open => UiEvent::Move {
                x: -1000.0,
                y: -1000.0,
            },
            UiEvent::Move { x, y } => UiEvent::Move {
                x: x - lay.center_shift,
                y: *y,
            },
            other => other.clone(),
        };
        self.screen_event(&ev, data, player, machine)
    }

    /// 只画打开的界面，不画快捷栏和准星；支持的窗口旁再叠画左收藏栏、右查询栏和配方窗口。
    pub fn draw_screen(
        &self,
        data: &Data,
        player: &PlayerInv,
        machine: Option<&dyn MachineModel>,
        out: &mut DrawList,
    ) {
        if let Some(flow) = &self.flow {
            out.set_look(self.settings.look());
            flow.draw(data.items, &player.inv, out);
            return;
        }
        self.shifted_screen(data, player, machine, out);
        let Some(lay) = self.layout_3col() else {
            self.draw_overlay_restore(out);
            return;
        };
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
        let page = self.dock.window.page(&data, &player.inv, &self.dock.book);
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
            let fill = fill_previews_for(&self.screen, &data, player, page);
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
            if let Some(crate::recipe_window::Hit::Chain(i)) =
                self.dock
                    .window
                    .hit(lay.recipe_area, page, self.dock.pointer)
            {
                if let Some(recipe) = page
                    .cards
                    .get(i)
                    .and_then(|c| c.recipe.as_deref())
                    .and_then(|id| data.recipes.get(id))
                {
                    let res = crate::bookmark_rail::craft_btn::plan_for_recipe(
                        recipe,
                        &self.bookmarks,
                        &data,
                        player,
                        tier_now,
                        mw_items::craft_plan::ChainModeKind::Once,
                    );
                    let lines = crate::bookmark_rail::craft_btn::format_plan_tip(&res);
                    crate::flow_view::bom_tip::draw_bom_tooltip(
                        out,
                        &lines,
                        self.dock.pointer.0,
                        self.dock.pointer.1,
                        self.size,
                    );
                }
            } else {
                self.dock.window.draw_tip(
                    data.items,
                    lay.recipe_area,
                    page,
                    &fill,
                    self.dock.pointer,
                    self.size,
                    out,
                );
            }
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
    }
}
