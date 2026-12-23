//! 左侧收藏栏拖拽落位、键盘 `Alt+Up/Down` 重排与悬停定位辅助。

use mw_items::{BookmarkEntry, BookmarkStore};

use super::layout::{self, RailHit, RailLayout};
use super::{BookmarkRail, DragState, RailLookup, RailOutcome};
use crate::layout_3col::RailMode;
use crate::ui_audio::UiSound;

pub(crate) fn entry_lookup(entry: &BookmarkEntry, uses: bool) -> RailLookup {
    if uses {
        return RailLookup::Item {
            key: entry.item_key().to_owned(),
            uses: true,
        };
    }
    match entry {
        BookmarkEntry::PinnedItem { item_key, .. } => RailLookup::Item {
            key: item_key.clone(),
            uses: false,
        },
        BookmarkEntry::SavedRecipe {
            recipe_id,
            output_key,
            ..
        } => RailLookup::SavedRecipe {
            recipe_id: recipe_id.clone(),
            output_key: output_key.clone(),
        },
    }
}

impl BookmarkRail {
    pub(crate) fn current_layout(
        &self,
        mode: RailMode,
        store: &BookmarkStore,
        touch: bool,
    ) -> Option<RailLayout> {
        let body = mode.panel_rect()?;
        let is_drawer = matches!(mode, RailMode::Drawer { .. });
        Some(layout::build(
            body,
            store,
            self.scroll,
            self.undo.is_some(),
            is_drawer,
            touch,
        ))
    }

    pub(crate) fn hovered_entry(
        &self,
        mode: RailMode,
        store: &BookmarkStore,
        touch: bool,
    ) -> Option<(String, usize)> {
        let lay = self.current_layout(mode, store, touch)?;
        match layout::hit_test(&lay, self.pointer) {
            Some(
                RailHit::EntryRow(g, i)
                | RailHit::EntryCount(g, i)
                | RailHit::EntryDec(g, i)
                | RailHit::EntryInc(g, i),
            ) => Some((g, i)),
            _ => None,
        }
    }

    pub(crate) fn hovered_group_header(
        &self,
        mode: RailMode,
        store: &BookmarkStore,
        touch: bool,
    ) -> Option<String> {
        let lay = self.current_layout(mode, store, touch)?;
        match layout::hit_test(&lay, self.pointer) {
            Some(
                RailHit::GroupToggle(g)
                | RailHit::GroupStrip(g)
                | RailHit::GroupChainCraft(g)
                | RailHit::GroupPinHud(g)
                | RailHit::GroupMode(g)
                | RailHit::GroupExport(g)
                | RailHit::GroupDec(g)
                | RailHit::GroupCount(g)
                | RailHit::GroupInc(g)
                | RailHit::GroupDelete(g),
            ) => Some(g),
            _ => None,
        }
    }

    pub(crate) fn finish_drag(
        &mut self,
        mode: RailMode,
        store: &mut BookmarkStore,
        drag: DragState,
        touch: bool,
    ) -> RailOutcome {
        let mut out = RailOutcome {
            consumed: true,
            ..RailOutcome::default()
        };
        if !drag.active {
            if let Some(entry) = store
                .group(&drag.from_group)
                .and_then(|g| g.entries.get(drag.from_idx))
            {
                self.push_sound(UiSound::Click);
                out.lookup = Some(entry_lookup(entry, false));
            }
            return out;
        }
        let Some(lay) = self.current_layout(mode, store, touch) else {
            return out;
        };
        let target = match layout::hit_test(&lay, self.pointer) {
            Some(
                RailHit::EntryRow(g, i)
                | RailHit::EntryCount(g, i)
                | RailHit::EntryDec(g, i)
                | RailHit::EntryInc(g, i),
            ) => Some((g, i)),
            Some(
                RailHit::GroupToggle(g)
                | RailHit::GroupStrip(g)
                | RailHit::GroupChainCraft(g)
                | RailHit::GroupPinHud(g)
                | RailHit::GroupMode(g)
                | RailHit::GroupExport(g)
                | RailHit::GroupDec(g)
                | RailHit::GroupCount(g)
                | RailHit::GroupInc(g)
                | RailHit::GroupDelete(g),
            ) => {
                let len = store.group(&g).map_or(0, |grp| grp.entries.len());
                Some((g, len))
            }
            _ => None,
        };
        if let Some((to_g, to_i)) = target {
            if (to_g != drag.from_group || to_i != drag.from_idx)
                && store.move_entry(&drag.from_group, drag.from_idx, &to_g, to_i)
            {
                let max_i = store
                    .group(&to_g)
                    .map_or(0, |g| g.entries.len().saturating_sub(1));
                self.active_group = Some(to_g.clone());
                self.selected = Some((to_g, to_i.min(max_i)));
                self.push_sound(UiSound::Click);
                out.changed = true;
            }
        }
        out
    }

    pub(crate) fn keyboard_reorder(
        &mut self,
        mode: RailMode,
        store: &mut BookmarkStore,
        delta: i32,
        touch: bool,
    ) -> Option<RailOutcome> {
        let (gid, idx) = self
            .hovered_entry(mode, store, touch)
            .or_else(|| self.selected.clone())?;
        let gi = store.groups.iter().position(|g| g.id == gid)?;
        let len = store.groups[gi].entries.len();
        if idx >= len {
            return None;
        }
        let mut out = RailOutcome {
            consumed: true,
            ..RailOutcome::default()
        };
        let moved = if delta < 0 && idx > 0 {
            store.move_entry(&gid, idx, &gid, idx - 1);
            self.selected = Some((gid, idx - 1));
            true
        } else if delta > 0 && idx + 1 < len {
            store.move_entry(&gid, idx, &gid, idx + 1);
            self.selected = Some((gid, idx + 1));
            true
        } else if delta < 0 && gi > 0 {
            let dst = store.groups[gi - 1].id.clone();
            let pos = store.groups[gi - 1].entries.len();
            store.move_entry(&gid, idx, &dst, pos);
            self.active_group = Some(dst.clone());
            self.selected = Some((dst, pos));
            true
        } else if delta > 0 && gi + 1 < store.groups.len() {
            let dst = store.groups[gi + 1].id.clone();
            store.move_entry(&gid, idx, &dst, 0);
            self.active_group = Some(dst.clone());
            self.selected = Some((dst, 0));
            true
        } else {
            false
        };
        self.push_sound(if moved {
            UiSound::Tick
        } else {
            UiSound::Denied
        });
        out.changed = moved;
        Some(out)
    }
}
