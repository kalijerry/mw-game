//! 从 `events` 拆出：`press`、`on_scroll`、`adjust_entry` 等。

use super::*;

impl BookmarkRail {
    pub(super) fn press(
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

    pub(super) fn on_scroll(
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

    pub(super) fn adjust_entry(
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

    pub(super) fn adjust_group(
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
