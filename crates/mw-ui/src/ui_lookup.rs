//! 查询栏和配方窗口的事件分发与叠画。

use mw_items::PlayerInv;

use crate::action::UiAction;
use crate::draw::{DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::lookup_dock::{DockMode, DockView, Placement};
use crate::machine::MachineModel;
use crate::recipe_window::Hit;
use crate::theme::SCRIM;
use crate::ui::{Data, Ui};
use crate::ui_audio::UiSound;
use crate::ui_overlay::window_area;

impl Ui {
    /// 配方窗口开着时的输入。返回 `None` 表示它不要，交给查询栏。
    fn window_event(
        &mut self,
        place: Placement,
        ev: &UiEvent,
        data: &Data,
        player: &mut PlayerInv,
    ) -> Option<Vec<UiAction>> {
        if !self.dock.window.is_open() {
            return None;
        }
        let page = self.dock.window.page(data, &player.inv, &self.dock.book)?;
        if !self.dock.focus {
            if let Some((key, mods)) = ev.key_info() {
                match key {
                    Key::LookupForward => {
                        let ok = self.dock.window.go_forward();
                        self.dock
                            .push_sound(if ok { UiSound::Click } else { UiSound::Denied });
                        return Some(vec![]);
                    }
                    Key::Backspace if mods.shift => {
                        let ok = self.dock.window.go_forward();
                        self.dock
                            .push_sound(if ok { UiSound::Click } else { UiSound::Denied });
                        return Some(vec![]);
                    }
                    Key::Backspace | Key::LookupBack => {
                        self.dock.window.go_back();
                        self.dock.push_sound(UiSound::Back);
                        return Some(vec![]);
                    }
                    _ => {}
                }
            }
        }
        let legacy = ev.legacy();
        if legacy == UiEvent::Key(Key::Tab) && !self.dock.focus {
            self.dock.push_sound(UiSound::Click);
            self.open_flow_from_window(data);
            return Some(vec![]);
        }
        let win_area = window_area(place, self.size);
        let at = self.dock.pointer;
        let hit = self.dock.window.hit(win_area, &page, at);
        let in_dock = place.rect.contains(at.0, at.1) || place.mark.contains(at.0, at.1);
        match legacy {
            UiEvent::Key(Key::Escape | Key::Inventory) if !self.dock.focus => {
                self.dock.window.close();
                self.dock.push_sound(UiSound::Back);
            }
            UiEvent::Key(Key::PrevPage | Key::Left) => {
                self.dock.window.act(&Hit::Page(-1), false, &page);
            }
            UiEvent::Key(Key::NextPage | Key::Right) => {
                self.dock.window.act(&Hit::Page(1), false, &page);
            }
            UiEvent::Key(k @ (Key::Recipes | Key::LookupRecipes | Key::LookupUses))
                if !self.dock.focus =>
            {
                match &hit {
                    Some(Hit::Cell(c)) if k == Key::LookupRecipes => {
                        self.dock.window.follow(c, false);
                    }
                    Some(Hit::Cell(c)) if k == Key::LookupUses => {
                        self.dock.window.follow(c, true);
                    }
                    Some(Hit::Cell(c)) => {
                        let before = self.dock.window.target().cloned();
                        self.dock.window.follow(c, false);
                        if self.dock.window.target().cloned() == before {
                            self.dock.window.follow(c, true);
                        }
                    }
                    _ => return None,
                }
            }
            _ if in_dock => return None,
            UiEvent::Scroll(d) if hit.is_some() => {
                self.dock.window.act(&Hit::Page(d.signum()), false, &page);
            }
            UiEvent::Press { button, .. } => {
                self.dock.focus = false;
                let uses = button == Button::Right;
                match hit {
                    Some(Hit::Plus(i)) => return Some(self.fill_card(&page, i, data, player)),
                    Some(Hit::Flow) => {
                        self.dock.push_sound(UiSound::Click);
                        self.open_flow_from_window(data);
                    }
                    Some(hit) => self.dock.window.act(&hit, uses, &page),
                    None => {
                        self.dock.window.close();
                        self.dock.push_sound(UiSound::Back);
                    }
                }
            }
            UiEvent::Move { .. } | UiEvent::Char(_) => return None,
            _ => {}
        }
        Some(vec![])
    }

    /// `machine` 仅在机器界面打开时使用。
    pub fn event(
        &mut self,
        ev: &UiEvent,
        data: &Data,
        player: &mut PlayerInv,
        machine: Option<&mut dyn MachineModel>,
    ) -> Vec<UiAction> {
        if let Some(flow) = self.flow.as_mut() {
            let mapped = crate::ui_dock::flow_event(ev);
            let close = flow.event(&mapped, &player.inv);
            let sounds = flow.take_sounds();
            self.sounds.extend(sounds);
            if close {
                self.flow = None;
            }
            return vec![];
        }
        if let Some(actions) = self.handle_overlay_toggle(ev) {
            self.drain_dock_sounds(&actions);
            return actions;
        }
        let Some(place) = self.placement() else {
            self.dock.focus = false;
            self.dock.window.close();
            return self.screen_event(ev, data, player, machine);
        };
        if let UiEvent::Move { x, y } = *ev {
            self.dock.pointer = (x, y);
        }
        let scoped = self.scope.cached_recipes(data.recipes, &self.dock.cache);
        let scoped_data = Data {
            items: data.items,
            recipes: &scoped,
        };
        if let Some(actions) = self.window_event(place, ev, &scoped_data, player) {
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
        let marks = &mut self.settings.bookmarks;
        let before = marks.len();
        let dock_ev = ev.legacy();
        let view = DockView {
            items: scoped_data.items,
            recipes: scoped_data.recipes,
            inv: &player.inv,
        };
        match self
            .dock
            .event(place, &dock_ev, view, marks, &mut self.bookmarks)
        {
            Some(mut actions) => {
                if self.settings.bookmarks.len() != before {
                    actions.push(UiAction::SettingsChanged(Box::new(self.settings.clone())));
                }
                self.drain_dock_sounds(&actions);
                actions
            }
            None => {
                let ev = match *ev {
                    UiEvent::Move { .. } if open => UiEvent::Move {
                        x: -1000.0,
                        y: -1000.0,
                    },
                    UiEvent::Move { x, y } => UiEvent::Move {
                        x: x - place.shift,
                        y,
                    },
                    other => other,
                };
                self.screen_event(&ev, data, player, machine)
            }
        }
    }

    /// 只画打开的界面，不画快捷栏和准星；支持的窗口旁再叠画查询栏和配方窗口。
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
        let Some(place) = self.placement() else {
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
        self.dock
            .draw(place, view, marks, &self.bookmarks.search_history, out);
        if let Some(page) = &page {
            let tier = page
                .categories
                .get(page.category)
                .and_then(|s| self.dock.book.tier(s));
            let fill = self.fill_states(&data, player, page);
            let win_area = window_area(place, self.size);
            crate::recipe_window::draw(
                out,
                data.items,
                win_area,
                page,
                tier,
                &fill,
                self.dock.window.can_go_forward(),
                self.dock.pointer,
            );
            self.dock.window.draw_tip(
                data.items,
                win_area,
                page,
                &fill,
                self.dock.pointer,
                self.size,
                out,
            );
        }
        self.dock.draw_tip(
            place,
            view,
            marks,
            &self.bookmarks.search_history,
            self.size,
            out,
        );
    }
}
