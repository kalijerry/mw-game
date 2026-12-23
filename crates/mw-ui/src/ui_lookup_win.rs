//! 配方窗口事件分发（含前后历史与收藏卡片按钮）及左收藏栏热键/查询路由。

use mw_items::{Inventory, PlayerInv};

use crate::action::UiAction;
use crate::bookmark_rail::RailLookup;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::layout_3col::Layout3Col;
use crate::lookup_dock::{DockMode, Placement};
use crate::machine::MachineModel;
use crate::recipe_window::{Cell, Hit, Page};
use crate::ui::{Data, Ui};
use crate::ui_audio::UiSound;

impl Ui {
    /// 配方窗口开着时的输入。返回 `None` 表示交由左收藏栏或右查询栏处理。
    pub(crate) fn window_event(
        &mut self,
        lay: Layout3Col,
        place: Option<Placement>,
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
        let area = lay.recipe_area;
        let at = self.dock.pointer;
        let hit = self.dock.window.hit(area, &page, at);
        let in_dock =
            place.is_some_and(|p| p.rect.contains(at.0, at.1) || p.mark.contains(at.0, at.1));
        let in_rail = lay.rail.contains(at.0, at.1) || self.rail.is_dragging();
        if !self.dock.focus && !in_rail && !in_dock {
            if let Some(actions) = self.window_bookmark_key(area, &page, &hit, ev, data) {
                return Some(actions);
            }
        }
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
            _ if in_dock || in_rail => return None,
            UiEvent::Scroll(d) if hit.is_some() => {
                self.dock.window.act(&Hit::Page(d.signum()), false, &page);
            }
            UiEvent::Press { button, .. } => {
                self.dock.focus = false;
                let uses = button == Button::Right;
                match hit {
                    Some(Hit::Plus(i)) => return Some(self.fill_card(&page, i, data, player)),
                    Some(Hit::SaveRecipe(i)) => {
                        return Some(self.bookmark_card(&page, i, false, data));
                    }
                    Some(Hit::SaveChain(i)) => {
                        return Some(self.bookmark_card(&page, i, true, data));
                    }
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

    fn window_bookmark_key(
        &mut self,
        area: Rect,
        page: &Page,
        hit: &Option<Hit>,
        ev: &UiEvent,
        data: &Data,
    ) -> Option<Vec<UiAction>> {
        let (key, mods) = ev.key_info()?;
        let kind = match key {
            Key::BookmarkSaveChain => 2,
            Key::BookmarkSaveRecipe => 1,
            Key::BookmarkToggle if mods.ctrl && mods.shift => 2,
            Key::BookmarkToggle if mods.shift => 1,
            Key::BookmarkToggle => 0,
            _ => return None,
        };
        if kind == 0 {
            if let Some(Hit::Cell(Cell::Item { stack, .. })) = hit {
                let key = data.items.get(stack.item).key.clone();
                let gid = self
                    .rail
                    .active_group_id(&self.bookmarks)
                    .map(str::to_owned);
                let added = self.bookmarks.toggle_item(gid.as_deref(), &key);
                self.rail.push_sound(UiSound::Toggle(added));
                return Some(vec![UiAction::BookmarksChanged]);
            }
            return None;
        }
        let idx = self
            .dock
            .window
            .hovered_card(area, page, self.dock.pointer)
            .or_else(|| (page.cards.len() == 1).then_some(0))?;
        Some(self.bookmark_card(page, idx, kind == 2, data))
    }

    fn bookmark_card(&mut self, page: &Page, i: usize, chain: bool, data: &Data) -> Vec<UiAction> {
        let Some(card) = page.cards.get(i) else {
            return vec![];
        };
        let ok = if chain {
            self.rail.save_card_chain(&mut self.bookmarks, card, data)
        } else {
            self.rail.save_card_recipe(&mut self.bookmarks, card, data)
        };
        if ok {
            vec![UiAction::BookmarksChanged]
        } else {
            vec![]
        }
    }

    /// 执行左栏点击条目产出的配方/用途查询请求。
    pub(crate) fn apply_rail_lookup(&mut self, lookup: RailLookup, data: &Data, inv: &Inventory) {
        match lookup {
            RailLookup::Item { key, uses } => {
                if let Some(id) = data.items.id(&key) {
                    let mode = if uses {
                        DockMode::UsedFor
                    } else {
                        DockMode::HowToMake
                    };
                    self.dock.show(id, mode);
                }
            }
            RailLookup::SavedRecipe {
                recipe_id,
                output_key,
            } => {
                if let Some(id) = data.items.id(&output_key) {
                    self.dock
                        .window
                        .open_recipe(id, &recipe_id, data, inv, &self.dock.book);
                }
            }
        }
    }

    /// 处理悬停收藏快捷键：`A`、`Shift+A`、`Ctrl+Shift+A`。
    pub(crate) fn handle_bookmark_key(
        &mut self,
        lay: Layout3Col,
        ev: &UiEvent,
        data: &Data,
        player: &PlayerInv,
        machine: Option<&dyn MachineModel>,
    ) -> Option<Vec<UiAction>> {
        if self.dock.focus {
            return None;
        }
        let (key, mods) = ev.key_info()?;
        let action = match key {
            Key::BookmarkSaveChain => 2,
            Key::BookmarkSaveRecipe => 1,
            Key::BookmarkToggle if mods.ctrl && mods.shift => 2,
            Key::BookmarkToggle if mods.shift => 1,
            Key::BookmarkToggle => 0,
            _ => return None,
        };
        if action == 0 {
            if let Some((gid, idx)) = self
                .rail
                .hovered_entry(lay.rail, &self.bookmarks, self.touch)
            {
                if let Some(g) = self.bookmarks.group_mut(&gid) {
                    if idx < g.entries.len() {
                        g.entries.remove(idx);
                        self.rail.push_sound(UiSound::Toggle(false));
                        return Some(vec![UiAction::BookmarksChanged]);
                    }
                }
            }
            let item = self.hovered(data, player, machine)?;
            let key = data.items.get(item).key.clone();
            let gid = self
                .rail
                .active_group_id(&self.bookmarks)
                .map(str::to_owned);
            let added = self.bookmarks.toggle_item(gid.as_deref(), &key);
            self.rail.push_sound(UiSound::Toggle(added));
            return Some(vec![UiAction::BookmarksChanged]);
        }
        if action == 1 {
            if let Some(gid) = self
                .rail
                .hovered_group_header(lay.rail, &self.bookmarks, self.touch)
            {
                if self.rail.delete_group(&mut self.bookmarks, &gid) {
                    return Some(vec![UiAction::BookmarksChanged]);
                }
            }
        }
        let item = self.hovered(data, player, machine)?;
        let changed =
            self.rail
                .save_item_recipe(&mut self.bookmarks, item, action == 2, data, &player.inv);
        Some(if changed {
            vec![UiAction::BookmarksChanged]
        } else {
            vec![]
        })
    }
}
