//! 查询栏输入：检索打字、↑/↓ 搜索历史切换与下拉列表、筛选/排序切换与变体组展开。

use mw_items::search::CatalogSlot;
use mw_items::{BookmarkStore, ItemId};

use super::toolbar::{
    commit_history, group_badge_rect, history_button, history_dropdown, history_row_rect,
    remove_history_at, toolbar_rects, MAX_HISTORY_ROWS,
};
use super::{DockMode, DockView, LookupDock, Placement};
use crate::action::UiAction;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::recipe_window::Target;
use crate::ui_audio::UiSound;

impl LookupDock {
    /// 处理查询栏事件；返回 `Some(actions)` 表示已消费，可能附带 `UiAction::BookmarksChanged`。
    pub(crate) fn event(
        &mut self,
        place: Placement,
        ev: &UiEvent,
        view: DockView<'_>,
        marks: &mut Vec<String>,
        bookmarks: &mut BookmarkStore,
    ) -> Option<Vec<UiAction>> {
        let (x, y) = self.pointer;
        let in_dropdown = self.toolbar.history_open
            && history_dropdown(place.rect, bookmarks.search_history.len())
                .is_some_and(|r| r.contains(x, y));
        let inside = place.rect.contains(x, y) || place.mark.contains(x, y) || in_dropdown;
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                None
            }
            UiEvent::Char(c) if self.focus && !c.is_control() => {
                self.requery(|q| q.push(c));
                Some(vec![])
            }
            UiEvent::Key(Key::Backspace) if self.focus => {
                self.requery(|q| {
                    q.pop();
                });
                Some(vec![])
            }
            UiEvent::Key(Key::Up) if self.focus => {
                if self
                    .toolbar
                    .step_history(-1, &mut self.query, &bookmarks.search_history)
                {
                    self.page = 0;
                    self.push_sound(UiSound::Tick);
                }
                Some(vec![])
            }
            UiEvent::Key(Key::Down) if self.focus => {
                if self
                    .toolbar
                    .step_history(1, &mut self.query, &bookmarks.search_history)
                {
                    self.page = 0;
                    self.push_sound(UiSound::Tick);
                }
                Some(vec![])
            }
            UiEvent::Key(Key::Enter) if self.focus => {
                let mut actions = Vec::new();
                if commit_history(bookmarks, &self.query) {
                    actions.push(UiAction::BookmarksChanged);
                }
                self.toolbar.reset_cursor();
                self.toolbar.history_open = false;
                self.focus = false;
                self.push_sound(UiSound::Click);
                Some(actions)
            }
            UiEvent::Key(Key::Escape) if self.focus || self.toolbar.history_open => {
                self.focus = false;
                self.toolbar.history_open = false;
                self.push_sound(UiSound::Back);
                Some(vec![])
            }
            UiEvent::Scroll(d) if inside => {
                let pages = self.pages(place.rect, view, marks);
                let before = self.page;
                self.turn(d.signum(), pages);
                if self.page != before {
                    self.push_sound(UiSound::Tick);
                }
                Some(vec![])
            }
            UiEvent::Press { button, shift } if inside => {
                if let Some(actions) = self.press_history_popup(place.rect, button, bookmarks) {
                    return Some(actions);
                }
                let bookmark = shift || button == Button::Middle;
                if bookmark && self.toggle_mark(place, view, marks) {
                    return Some(vec![]);
                }
                Some(self.press(place, button, view, marks, bookmarks))
            }
            UiEvent::Press { .. } => {
                self.focus = false;
                self.toolbar.history_open = false;
                None
            }
            UiEvent::Release { .. } | UiEvent::DoubleClick { .. } if inside => Some(vec![]),
            _ => None,
        }
    }

    fn press_history_popup(
        &mut self,
        rect: Rect,
        button: Button,
        bookmarks: &mut BookmarkStore,
    ) -> Option<Vec<UiAction>> {
        if !self.toolbar.history_open {
            return None;
        }
        let drop = history_dropdown(rect, bookmarks.search_history.len())?;
        let (x, y) = self.pointer;
        if !drop.contains(x, y) {
            return None;
        }
        let shown = bookmarks.search_history.len().min(MAX_HISTORY_ROWS);
        for idx in 0..shown {
            if history_row_rect(drop, idx).contains(x, y) {
                if button == Button::Right {
                    let mut actions = Vec::new();
                    if remove_history_at(bookmarks, idx) {
                        actions.push(UiAction::BookmarksChanged);
                    }
                    if bookmarks.search_history.is_empty() {
                        self.toolbar.history_open = false;
                    }
                    self.push_sound(UiSound::Back);
                    return Some(actions);
                }
                let chosen = bookmarks.search_history[idx].clone();
                self.requery(|q| *q = chosen);
                let mut actions = Vec::new();
                if commit_history(bookmarks, &self.query) {
                    actions.push(UiAction::BookmarksChanged);
                }
                self.toolbar.history_open = false;
                self.push_sound(UiSound::Click);
                return Some(actions);
            }
        }
        Some(vec![])
    }

    fn cell_slot_at(
        &self,
        place: Placement,
        view: DockView<'_>,
        marks: &[String],
    ) -> Option<(Rect, CatalogSlot)> {
        let (x, y) = self.pointer;
        self.cells(place.rect, view, marks)
            .into_iter()
            .find(|(r, _)| r.contains(x, y))
    }

    fn toggle_mark(
        &mut self,
        place: Placement,
        view: DockView<'_>,
        marks: &mut Vec<String>,
    ) -> bool {
        let Some((_, slot)) = self.cell_slot_at(place, view, marks) else {
            return false;
        };
        let id: ItemId = slot.item_id();
        let key = &view.items.get(id).key;
        let added = match marks.iter().position(|k| k == key) {
            Some(i) => {
                marks.remove(i);
                false
            }
            None => {
                marks.push(key.clone());
                true
            }
        };
        self.push_sound(UiSound::Toggle(added));
        true
    }

    fn press(
        &mut self,
        place: Placement,
        button: Button,
        view: DockView<'_>,
        marks: &[String],
        bookmarks: &mut BookmarkStore,
    ) -> Vec<UiAction> {
        let (x, y) = self.pointer;
        let rect = place.rect;
        let was_focus = self.focus;
        self.focus = Self::search_box(rect, place.mark).contains(x, y);
        let (prev, next) = Self::arrows(rect);
        let (filter_btn, sort_btn) = toolbar_rects(rect);
        let hist_btn = history_button(rect);
        let mut actions = Vec::new();
        if hist_btn.contains(x, y) {
            self.toolbar.history_open =
                !self.toolbar.history_open && !bookmarks.search_history.is_empty();
            self.push_sound(if bookmarks.search_history.is_empty() {
                UiSound::Denied
            } else {
                UiSound::Click
            });
            return actions;
        }
        self.toolbar.history_open = false;
        if place.mark.contains(x, y) {
            self.only_marks = !self.only_marks;
            self.page = 0;
            self.push_sound(UiSound::Toggle(self.only_marks));
        } else if filter_btn.contains(x, y) {
            self.toolbar.filter = self.toolbar.filter.next();
            self.page = 0;
            self.push_sound(UiSound::Tab);
        } else if sort_btn.contains(x, y) {
            self.toolbar.sort = self.toolbar.sort.next();
            self.page = 0;
            self.push_sound(UiSound::Tab);
        } else if let Some((cell, slot)) = self.cell_slot_at(place, view, marks) {
            let toggle_group = match &slot {
                CatalogSlot::CollapsedGroup { group_key, .. } => group_badge_rect(cell)
                    .contains(x, y)
                    .then(|| group_key.clone()),
                CatalogSlot::ExpandedMember {
                    group_key,
                    is_head: true,
                    ..
                } => group_badge_rect(cell)
                    .contains(x, y)
                    .then(|| group_key.clone()),
                _ => None,
            };
            if let Some(gk) = toggle_group {
                let opened = self.toolbar.toggle_group(&gk);
                self.push_sound(UiSound::Toggle(opened));
                return actions;
            }
            if commit_history(bookmarks, &self.query) {
                actions.push(UiAction::BookmarksChanged);
            }
            let mode = if button == Button::Right {
                DockMode::UsedFor
            } else {
                DockMode::HowToMake
            };
            self.show(slot.item_id(), mode);
            self.push_sound(UiSound::Click);
        } else if prev.contains(x, y) {
            let pages = self.pages(rect, view, marks);
            self.turn(-1, pages);
            self.push_sound(if pages > 1 {
                UiSound::Tab
            } else {
                UiSound::Denied
            });
        } else if next.contains(x, y) {
            let pages = self.pages(rect, view, marks);
            self.turn(1, pages);
            self.push_sound(if pages > 1 {
                UiSound::Tab
            } else {
                UiSound::Denied
            });
        } else if Self::fluids_button(rect).contains(x, y) {
            self.window.open(Target::AllFluids);
            self.push_sound(UiSound::Click);
        } else if self.focus && !was_focus {
            self.push_sound(UiSound::Click);
        }
        actions
    }
}
