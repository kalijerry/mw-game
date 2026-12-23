//! 收藏动作路由：保存锁定配方、创建工艺链组、响应 `A`/`Shift+A`/`Ctrl+Shift+A`。

use std::collections::BTreeMap;

use mw_items::lookup::how_to_make;
use mw_items::{BookmarkStore, GroupMode, Inventory, ItemId, Recipe};

use super::BookmarkRail;
use crate::hud_tracker::MAX_PINNED_HUD_GROUPS;
use crate::input::Modifiers;
use crate::recipe_window::Card;
use crate::ui::Data;
use crate::ui_audio::UiSound;

fn entry_count_mut(entry: &mut mw_items::BookmarkEntry) -> &mut u32 {
    match entry {
        mw_items::BookmarkEntry::PinnedItem { target_count, .. }
        | mw_items::BookmarkEntry::SavedRecipe { target_count, .. } => target_count,
    }
}

impl BookmarkRail {
    /// 当前是否处于拖拽按下或拖拽移动中（防止释放时误关配方弹窗）。
    pub(crate) fn is_dragging(&self) -> bool {
        self.dragging.is_some()
    }

    /// 保存指定配方卡片为 `SavedRecipe` 到当前活动分组（等效 `Shift+A`）。
    pub(crate) fn save_card_recipe(
        &mut self,
        store: &mut BookmarkStore,
        card: &Card,
        data: &Data,
    ) -> bool {
        let Some(rid) = card.recipe.as_deref() else {
            self.push_sound(UiSound::Denied);
            return false;
        };
        let Some(recipe) = data.recipes.get(rid) else {
            self.push_sound(UiSound::Denied);
            return false;
        };
        self.save_recipe(store, recipe, data)
    }

    /// 以指定配方卡片为根创建新的 `ChainMode` 配方组（等效 `Ctrl+Shift+A`）。
    pub(crate) fn save_card_chain(
        &mut self,
        store: &mut BookmarkStore,
        card: &Card,
        data: &Data,
    ) -> bool {
        let Some(rid) = card.recipe.as_deref() else {
            self.push_sound(UiSound::Denied);
            return false;
        };
        let Some(recipe) = data.recipes.get(rid) else {
            self.push_sound(UiSound::Denied);
            return false;
        };
        self.save_chain(store, recipe, data)
    }

    /// 为悬停物品选择首选或首条制作配方，保存为锁定配方或新建工艺链组。
    pub(crate) fn save_item_recipe(
        &mut self,
        store: &mut BookmarkStore,
        item: ItemId,
        chain: bool,
        data: &Data,
        inv: &Inventory,
    ) -> bool {
        let key = &data.items.get(item).key;
        let recipe = store
            .preferred
            .get(key)
            .and_then(|rid| data.recipes.get(rid))
            .or_else(|| {
                how_to_make(data.recipes, item, inv)
                    .into_iter()
                    .next()
                    .map(|(r, _)| r)
            });
        let Some(recipe) = recipe else {
            self.push_sound(UiSound::Denied);
            return false;
        };
        if chain {
            self.save_chain(store, recipe, data)
        } else {
            self.save_recipe(store, recipe, data)
        }
    }

    fn save_recipe(&mut self, store: &mut BookmarkStore, recipe: &Recipe, data: &Data) -> bool {
        let out_key = &data.items.get(recipe.output.item).key;
        let gid = self.active_group_id(store).map(str::to_owned);
        let ok = store.add_saved_recipe(gid.as_deref(), &recipe.id, out_key, 1, BTreeMap::new());
        self.push_sound(if ok {
            UiSound::Toggle(true)
        } else {
            UiSound::Denied
        });
        ok
    }

    fn save_chain(&mut self, store: &mut BookmarkStore, recipe: &Recipe, data: &Data) -> bool {
        let def = data.items.get(recipe.output.item);
        let name = crate::i18n::item_def_name(def);
        let book = mw_items::flow::FlowBook::new(data.items, data.recipes, &[]);
        let expanded =
            crate::flow_view::bom_tip::expand_chain_group(&book, recipe, &store.preferred);
        let gid = store.create_group(name, GroupMode::ChainMode);
        let mut added_any = false;
        for entry in expanded.entries {
            if let mw_items::BookmarkEntry::SavedRecipe {
                recipe_id,
                output_key,
                target_count,
                pinned_inputs,
            } = entry
            {
                added_any |= store.add_saved_recipe(
                    Some(&gid),
                    &recipe_id,
                    &output_key,
                    target_count,
                    pinned_inputs,
                );
            }
        }
        if !added_any {
            added_any =
                store.add_saved_recipe(Some(&gid), &recipe.id, &def.key, 1, BTreeMap::new());
        }
        self.active_group = Some(gid);
        self.push_sound(if added_any {
            UiSound::Click
        } else {
            UiSound::Denied
        });
        added_any
    }

    /// 切换指定 `ChainMode` 配方组的 HUD 备料追踪钉选状态（最多保留 2 组）。
    pub fn toggle_pin_hud(&mut self, store: &mut BookmarkStore, group_id: &str) -> bool {
        let Some(idx) = store.groups.iter().position(|g| g.id == group_id) else {
            self.push_sound(UiSound::Denied);
            return false;
        };
        if store.groups[idx].mode != GroupMode::ChainMode {
            self.push_sound(UiSound::Denied);
            return false;
        }
        let next = !store.groups[idx].pinned_hud;
        if next {
            let mut pinned_ids: Vec<usize> = store
                .groups
                .iter()
                .enumerate()
                .filter(|(i, g)| *i != idx && g.pinned_hud && g.mode == GroupMode::ChainMode)
                .map(|(i, _)| i)
                .collect();
            while pinned_ids.len() >= MAX_PINNED_HUD_GROUPS {
                let oldest = pinned_ids.remove(0);
                store.groups[oldest].pinned_hud = false;
            }
        }
        store.groups[idx].pinned_hud = next;
        self.active_group = Some(group_id.to_owned());
        self.push_sound(UiSound::Toggle(next));
        true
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
        let next = super::scale_count(*count, step, mods);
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
        let next = super::scale_count(cur, step, mods);
        if next == cur {
            self.push_sound(UiSound::Denied);
            return false;
        }
        store.scale_group_count(gid, next);
        self.push_sound(UiSound::Tick);
        true
    }
}
