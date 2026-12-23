//! 将单条配方按 [`FlowBook`] 与 [`PreferredRecipe`] 展开为无环 `ChainMode` 配方组。

use std::collections::{BTreeMap, BTreeSet};

use mw_items::bom::CycleGuard;
use mw_items::flow::{FlowBook, Res};
use mw_items::{BookmarkEntry, GroupMode, PreferredRecipe, Recipe, RecipeGroup};

/// 将单条配方按 [`FlowBook`] 与 [`PreferredRecipe`] 展开为无环 `ChainMode` 配方组。
pub fn expand_chain_group(
    book: &FlowBook,
    recipe: &Recipe,
    preferred: &PreferredRecipe,
) -> RecipeGroup {
    let out_res = Res::Item(recipe.output.item);
    let root_key = book.id(&out_res).map_or_else(
        || format!("item:{}", recipe.output.item.0),
        |id| book.res_key(id).to_owned(),
    );
    let mut group = RecipeGroup::new(
        format!("chain:{}", recipe.id),
        root_key.clone(),
        GroupMode::ChainMode,
    );
    let mut seen = BTreeSet::new();
    let mut guard = CycleGuard::new();
    let mut push = |rid: &str, out_key: &str| {
        if seen.insert(rid.to_owned()) {
            group.entries.push(BookmarkEntry::SavedRecipe {
                recipe_id: rid.to_owned(),
                output_key: out_key.to_owned(),
                target_count: 1,
                pinned_inputs: BTreeMap::new(),
            });
        }
    };
    push(&recipe.id, &root_key);
    if let Some(root_id) = book.id(&out_res) {
        let _ = guard.enter(root_key);
        let root_w = book
            .ways(root_id)
            .iter()
            .position(|w| w.recipe_id.as_deref() == Some(recipe.id.as_str()));
        if let Some(w) = root_w {
            for &(in_res, _) in &book.ways(root_id)[w].inputs {
                collect_chain(book, in_res, preferred, &mut guard, &mut push);
            }
        }
        guard.leave();
    }
    group.clamped()
}

fn collect_chain(
    book: &FlowBook,
    res_id: usize,
    preferred: &PreferredRecipe,
    guard: &mut CycleGuard,
    push: &mut impl FnMut(&str, &str),
) {
    let key = book.res_key(res_id);
    if guard.enter(key.to_owned()).is_err() {
        return;
    }
    let ways = book.ways(res_id);
    let chosen = preferred
        .get(key)
        .and_then(|rid| {
            ways.iter()
                .position(|w| w.recipe_id.as_deref() == Some(rid.as_str()))
        })
        .or_else(|| (ways.len() == 1).then_some(0))
        .or_else(|| book.default_way(res_id));
    if let Some(idx) = chosen {
        let way = &ways[idx];
        if !way
            .inputs
            .iter()
            .any(|&(r, _)| guard.contains(book.res_key(r)))
        {
            if let Some(rid) = way.recipe_id.as_deref() {
                push(rid, key);
            }
            for &(in_res, _) in &way.inputs {
                collect_chain(book, in_res, preferred, guard, push);
            }
        }
    }
    guard.leave();
}

impl super::FlowView {
    /// 取出流程图顶栏按钮或 `Shift+C` 触发的连锁合成请求 `(目标键, 数量, 模式, 复用中间品)`。
    pub(crate) fn take_chain_request(
        &mut self,
    ) -> Option<(String, u64, mw_items::craft_plan::ChainModeKind, bool)> {
        let mode = self.pending_chain.take()?;
        Some((
            self.book.res_key(self.target).to_owned(),
            self.count,
            mode,
            self.reuse_held,
        ))
    }
}
