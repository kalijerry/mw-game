//! 收藏动作路由：保存锁定配方、创建工艺链组、响应 `A`/`Shift+A`/`Ctrl+Shift+A`。

use std::collections::BTreeMap;

use mw_items::lookup::how_to_make;
use mw_items::{BookmarkStore, GroupMode, ItemId, Recipe};

use super::BookmarkRail;
use crate::recipe_window::Card;
use crate::ui::Data;
use crate::ui_audio::UiSound;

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
        inv: &dyn mw_items::lookup::Stock,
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
}
