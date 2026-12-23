//! 左侧收藏栏事件处理：点击、悬停、滚轮缩放、折叠、删除撤销与 `UiSound` 派发。

use mw_items::{BookmarkEntry, BookmarkStore, GroupMode};

use super::craft_btn::mode_from_mods;
use super::layout::{self, RailHit, RailLayout};
use super::reorder::entry_lookup;
use super::{scale_count, BookmarkRail, DragState, RailChainTrigger, RailOutcome};
use crate::input::{Button, Key, Modifiers, UiEvent};
use crate::layout_3col::RailMode;
use crate::ui_audio::UiSound;

const DRAG_THRESHOLD: f32 = 4.0;
const SCROLL_STEP: f32 = 24.0;

fn entry_count_mut(entry: &mut BookmarkEntry) -> &mut u32 {
    match entry {
        BookmarkEntry::PinnedItem { target_count, .. }
        | BookmarkEntry::SavedRecipe { target_count, .. } => target_count,
    }
}

fn consumed() -> RailOutcome {
    RailOutcome {
        consumed: true,
        ..RailOutcome::default()
    }
}

impl BookmarkRail {
    pub(crate) fn event(
        &mut self,
        mode: RailMode,
        ev: &UiEvent,
        store: &mut BookmarkStore,
        touch: bool,
    ) -> RailOutcome {
        match *ev {
            UiEvent::Press { shift, .. } | UiEvent::DoubleClick { shift } => {
                self.shift_held = shift;
            }
            UiEvent::PressMod { mods, .. }
            | UiEvent::KeyMod { mods, .. }
            | UiEvent::ScrollMod { mods, .. } => {
                self.shift_held = mods.shift;
            }
            _ => {}
        }
        if let UiEvent::Move { x, y } = *ev {
            self.pointer = (x, y);
            if let Some(drag) = &mut self.dragging {
                if (y - drag.start_y).abs() >= DRAG_THRESHOLD {
                    drag.active = true;
                }
                return RailOutcome {
                    consumed: drag.active,
                    ..RailOutcome::default()
                };
            }
            return RailOutcome::default();
        }
        if let UiEvent::Release {
            button: Button::Left,
        } = *ev
        {
            if let Some(drag) = self.dragging.take() {
                return self.finish_drag(mode, store, drag, touch);
            }
        }
        if let Some((key, mods)) = ev.key_info() {
            if key == Key::ChainAutoCraft {
                if let Some(t) = super::craft_btn::hotkey_target(self, mode, store, mods, touch) {
                    return RailOutcome {
                        consumed: true,
                        chain_craft: Some(t),
                        ..RailOutcome::default()
                    };
                }
            } else if matches!(key, Key::Up | Key::Down) && mods.alt {
                let delta = if key == Key::Up { -1 } else { 1 };
                if let Some(out) = self.keyboard_reorder(mode, store, delta, touch) {
                    return out;
                }
            }
        }
        if let Some((button, mods)) = ev.press_info() {
            if mode.toggle_rect().is_some_and(|t| {
                t.contains(self.pointer.0, self.pointer.1) && button == Button::Left
            }) {
                self.drawer_open = !self.drawer_open;
                self.push_sound(UiSound::Toggle(self.drawer_open));
                return consumed();
            }
            if let Some(lay) = self.current_layout(mode, store, touch) {
                if lay.body.contains(self.pointer.0, self.pointer.1) {
                    return self.press(&lay, button, mods, store);
                }
                if matches!(mode, RailMode::Drawer { .. }) {
                    self.drawer_open = false;
                    self.push_sound(UiSound::Back);
                    return consumed();
                }
            }
        }
        if let Some((delta, mods)) = ev.scroll_info() {
            if let Some(lay) = self.current_layout(mode, store, touch) {
                if lay.body.contains(self.pointer.0, self.pointer.1) {
                    return self.on_scroll(&lay, delta, mods, store);
                }
            }
        }
        RailOutcome::default()
    }

    pub(crate) fn activate_hit(
        &mut self,
        hit: RailHit,
        button: Button,
        mods: Modifiers,
        store: &mut BookmarkStore,
        allow_drag: bool,
    ) -> RailOutcome {
        let mut out = consumed();
        match hit {
            RailHit::NewGroup if button == Button::Left => {
                let n = (store.groups.len() + 1).to_string();
                let name = crate::i18n::tr_args("ui.bookmark.group_name", &[("n", &n)]);
                self.active_group = Some(store.create_group(name, GroupMode::ListMode));
                self.push_sound(UiSound::Click);
                out.changed = true;
            }
            RailHit::CloseDrawer if button == Button::Left => {
                self.drawer_open = false;
                self.push_sound(UiSound::Back);
            }
            RailHit::ImportPreset if button == Button::Left => self.open_import(),
            RailHit::UndoDelete if button == Button::Left => out.changed = self.undo_delete(store),
            RailHit::GroupToggle(gid) | RailHit::GroupStrip(gid) if button == Button::Left => {
                if let Some(g) = store.group_mut(&gid) {
                    g.collapsed = !g.collapsed;
                    self.active_group = Some(gid);
                    self.push_sound(UiSound::Toggle(!g.collapsed));
                    out.changed = true;
                }
            }
            RailHit::GroupChainCraft(gid) if button == Button::Left => {
                self.active_group = Some(gid.clone());
                out.chain_craft = Some(RailChainTrigger::Group {
                    group_id: gid,
                    mode: mode_from_mods(mods),
                });
            }
            RailHit::EntryCraft(gid, idx) if button == Button::Left => {
                self.active_group = Some(gid.clone());
                self.selected = Some((gid.clone(), idx));
                out.chain_craft = Some(RailChainTrigger::Entry {
                    group_id: gid,
                    entry_idx: idx,
                    mode: mode_from_mods(mods),
                });
            }
            RailHit::GroupPinHud(gid) if button == Button::Left => {
                out.changed = self.toggle_pin_hud(store, &gid);
            }
            RailHit::GroupMode(gid) if button == Button::Left => {
                out.changed = self.toggle_group_mode(store, &gid);
            }
            RailHit::GroupExport(gid) if button == Button::Left => {
                let _ = self.open_export(store, &gid);
            }
            RailHit::GroupDec(gid) if button == Button::Left => {
                out.changed = self.adjust_group(store, &gid, -1, mods);
            }
            RailHit::GroupInc(gid) if button == Button::Left => {
                out.changed = self.adjust_group(store, &gid, 1, mods);
            }
            RailHit::GroupDelete(gid) if button == Button::Left => {
                out.changed = self.delete_group(store, &gid);
            }
            RailHit::EntryDec(gid, idx) if button == Button::Left => {
                out.changed = self.adjust_entry(store, &gid, idx, -1, mods);
            }
            RailHit::EntryInc(gid, idx) if button == Button::Left => {
                out.changed = self.adjust_entry(store, &gid, idx, 1, mods);
            }
            RailHit::EntryRow(gid, idx) | RailHit::EntryCount(gid, idx) => {
                self.active_group = Some(gid.clone());
                self.selected = Some((gid.clone(), idx));
                if button == Button::Right || !allow_drag {
                    if let Some(e) = store.group(&gid).and_then(|g| g.entries.get(idx)) {
                        self.push_sound(UiSound::Click);
                        out.lookup = Some(entry_lookup(e, button == Button::Right));
                    }
                } else if button == Button::Left {
                    self.dragging = Some(DragState {
                        from_group: gid,
                        from_idx: idx,
                        start_y: self.pointer.1,
                        active: false,
                    });
                }
            }
            _ => {}
        }
        out
    }

    fn press(
        &mut self,
        lay: &RailLayout,
        button: Button,
        mods: Modifiers,
        store: &mut BookmarkStore,
    ) -> RailOutcome {
        match layout::hit_test(lay, self.pointer) {
            Some(hit) => self.activate_hit(hit, button, mods, store, true),
            None => consumed(),
        }
    }

    fn on_scroll(
        &mut self,
        lay: &RailLayout,
        delta: i32,
        mods: Modifiers,
        store: &mut BookmarkStore,
    ) -> RailOutcome {
        let mut out = consumed();
        let step = -delta.signum();
        match layout::hit_test(lay, self.pointer) {
            Some(
                RailHit::EntryRow(gid, idx)
                | RailHit::EntryCount(gid, idx)
                | RailHit::EntryDec(gid, idx)
                | RailHit::EntryInc(gid, idx),
            ) => {
                out.changed = self.adjust_entry(store, &gid, idx, step, mods);
            }
            Some(RailHit::GroupCount(gid) | RailHit::GroupDec(gid) | RailHit::GroupInc(gid)) => {
                out.changed = self.adjust_group(store, &gid, step, mods);
            }
            _ => {
                let before = self.scroll;
                self.scroll = (self.scroll + delta as f32 * SCROLL_STEP).clamp(0.0, lay.max_scroll);
                if (self.scroll - before).abs() > 0.5 {
                    self.push_sound(UiSound::Tick);
                }
            }
        }
        out
    }

    fn adjust_entry(
        &mut self,
        store: &mut BookmarkStore,
        gid: &str,
        idx: usize,
        step: i32,
        mods: Modifiers,
    ) -> bool {
        let Some(entry) = store.group_mut(gid).and_then(|g| g.entries.get_mut(idx)) else {
            return false;
        };
        let count = entry_count_mut(entry);
        let next = scale_count(*count, step, mods);
        if next == *count {
            self.push_sound(UiSound::Denied);
            return false;
        }
        *count = next;
        self.push_sound(UiSound::Tick);
        true
    }

    fn adjust_group(
        &mut self,
        store: &mut BookmarkStore,
        gid: &str,
        step: i32,
        mods: Modifiers,
    ) -> bool {
        let Some(cur) = store.group(gid).map(|g| g.batch_multiplier) else {
            return false;
        };
        let next = scale_count(cur, step, mods);
        if next == cur {
            self.push_sound(UiSound::Denied);
            return false;
        }
        store.scale_group_count(gid, next);
        self.push_sound(UiSound::Tick);
        true
    }
}
