//! 从 `ui_lookup_win` 拆出：`apply_rail_lookup`、`handle_bookmark_key`。

use super::*;

impl Ui {
    /// 执行左栏点击条目产出的配方/用途查询请求。
    pub(crate) fn apply_rail_lookup(
        &mut self,
        lookup: RailLookup,
        data: &Data,
        player: &PlayerInv,
    ) {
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
                    let stock = crate::card_stock::with_nearby(
                        &self.screen,
                        data,
                        player,
                        &self.nearby_stock,
                    );
                    self.dock.window.open_recipe(
                        id,
                        &recipe_id,
                        data,
                        &stock.total,
                        &self.dock.book,
                    );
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
        let stock = crate::card_stock::with_nearby(&self.screen, data, player, &self.nearby_stock);
        let changed =
            self.rail
                .save_item_recipe(&mut self.bookmarks, item, action == 2, data, &stock.total);
        Some(if changed {
            vec![UiAction::BookmarksChanged]
        } else {
            vec![]
        })
    }
}
