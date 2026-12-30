//! 从 `events` 拆出：`press`。

use super::*;

impl LookupDock {
    pub(super) fn press(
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
        } else if button == Button::Left && self.press_page_track(rect, view, marks) {
            return actions;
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
