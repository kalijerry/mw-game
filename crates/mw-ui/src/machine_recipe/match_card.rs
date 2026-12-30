//! 把配方查询卡片匹配到当前打开的加工机器的可选配方。

use mw_items::{ItemId, RecipeRegistry};

use super::RecipePick;
use crate::recipe_window::{Card, Cell};

type SplitCells = (Vec<(ItemId, u32)>, Vec<(String, u32)>);

fn split_cells(cells: &[Cell]) -> SplitCells {
    let mut items = Vec::new();
    let mut fluids = Vec::new();
    for cell in cells {
        match cell {
            Cell::Empty => {}
            Cell::Item { stack, .. } => items.push((stack.item, stack.count)),
            Cell::Fluid { key, ml } => fluids.push((key.clone(), *ml)),
        }
    }
    items.sort_unstable_by_key(|&(id, n)| (id.0, n));
    fluids.sort();
    (items, fluids)
}

fn sorted_items(list: &[(ItemId, u32)]) -> Vec<(ItemId, u32)> {
    let mut out = list.to_vec();
    out.sort_unstable_by_key(|&(id, n)| (id.0, n));
    out
}

fn sorted_fluids(list: &[(String, u32)]) -> Vec<(String, u32)> {
    let mut out = list.to_vec();
    out.sort();
    out
}

/// 匹配卡片对应的机器配方编号；不适用于当前机器时返回 `None`。
///
/// 物品配方按完整配方表 `full_recipes` 的下标匹配（避免范围过滤后下标错位）；
/// 流体配方没有 `card.recipe` 时，按物品与流体的进出清单匹配。
pub(crate) fn match_card(
    full_recipes: &RecipeRegistry,
    card: &Card,
    pick: &RecipePick,
) -> Option<u32> {
    if let Some(id) = card.recipe.as_deref() {
        let index = full_recipes.all().iter().position(|r| r.id == id)?;
        let raw = u32::try_from(index).ok()?;
        return pick.options.iter().find(|o| o.id == raw).map(|o| o.id);
    }
    if card.process.is_none() || card.note.is_some() {
        return None;
    }
    let (want_in, want_fin) = split_cells(&card.inputs);
    let (want_out, want_fout) = split_cells(&card.outputs);
    pick.options
        .iter()
        .find(|o| {
            sorted_items(&o.inputs) == want_in
                && sorted_items(&o.outputs) == want_out
                && sorted_fluids(&o.fluid_inputs) == want_fin
                && sorted_fluids(&o.fluid_outputs) == want_fout
        })
        .map(|o| o.id)
}
