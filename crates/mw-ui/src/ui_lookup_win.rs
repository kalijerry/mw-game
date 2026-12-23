//! 配方窗口打开时的输入分发、收藏卡片路由与合成格一键填充辅助。

use mw_items::PlayerInv;

use crate::action::UiAction;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::inventory_screen::fill::FillState;
use crate::layout_3col::Layout3Col;
use crate::lookup_dock::Placement;
use crate::recipe_window::{Cell, Hit, Page};
use crate::ui::{Data, Screen, Ui};
use crate::ui_audio::UiSound;

impl Ui {
    /// 背包或编码终端界面里这页每张卡的“摆进合成格”状态。
    pub(crate) fn fill_states(
        &self,
        data: &Data,
        player: &PlayerInv,
        page: &Page,
    ) -> Vec<Option<FillState>> {
        if matches!(self.screen, Screen::Pattern(_)) {
            let ready = |c: &crate::recipe_window::Card| {
                data.recipes
                    .get(c.recipe.as_ref()?)
                    .map(|_| FillState::Ready)
            };
            return page.cards.iter().map(ready).collect();
        }
        let Screen::Inventory(s) = &self.screen else {
            return Vec::new();
        };
        page.cards
            .iter()
            .map(|c| s.fill_state(player, data.recipes.get(c.recipe.as_ref()?)?))
            .collect()
    }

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
            UiEvent::Key(Key::Backspace | Key::LookupBack) if !self.dock.focus => {
                self.dock.window.go_back();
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

    fn fill_card(
        &mut self,
        page: &Page,
        i: usize,
        data: &Data,
        player: &mut PlayerInv,
    ) -> Vec<UiAction> {
        let recipe = page
            .cards
            .get(i)
            .and_then(|c| c.recipe.as_ref())
            .and_then(|id| data.recipes.get(id));
        if let (Screen::Pattern(s), Some(recipe)) = (&mut self.screen, recipe) {
            self.dock.window.close();
            return s.fill_recipe(recipe);
        }
        let (Screen::Inventory(s), Some(recipe)) = (&mut self.screen, recipe) else {
            return vec![];
        };
        if s.fill_state(player, recipe) != Some(FillState::Ready) {
            return vec![];
        }
        self.dock.window.close();
        s.fill(data, player, recipe)
    }
}
