//! 左侧收藏栏三态现料可做徽章计算与名称显示辅助（含 BOM 连锁可做 `⛓` 状态）。

use mw_items::bom::{
    solve_group, solve_targets, BomOptions, BomTarget, Craftability, IngredientPool,
};
use mw_items::bookmark::DEFAULT_GROUP_ID;
use mw_items::flow::FlowBook;
use mw_items::{
    BookmarkEntry, GroupMode, Inventory, PreferredRecipe, RecipeGroup, MIN_BATCH_MULTIPLIER,
};

use super::CraftabilityBadge;
use crate::draw::Color;
use crate::theme::{CYAN, ENERGY, GOOD, WARN};
use crate::ui::Data;

/// 计算单条收藏记录的三态现料可做徽章（直出 `✓` / 连锁可做 `⛓` / 缺料 `N/M`）。
pub fn entry_badge(
    entry: &BookmarkEntry,
    data: &Data,
    inv: &Inventory,
    batch_multiplier: u32,
) -> Option<CraftabilityBadge> {
    let mult = batch_multiplier.max(MIN_BATCH_MULTIPLIER);
    match entry {
        BookmarkEntry::PinnedItem {
            item_key,
            target_count,
        } => {
            let id = data.items.id(item_key)?;
            let need = target_count.saturating_mul(mult).max(1);
            let have = inv.count(id);
            if have >= need {
                return Some(CraftabilityBadge::Craftable);
            }
            let book = FlowBook::new(data.items, data.recipes, &[]);
            let pool = IngredientPool::from_inventory(data.items, inv);
            let targets = [BomTarget::new(item_key.clone(), u64::from(need))];
            let bom = solve_targets(
                &book,
                data.items,
                &targets,
                &PreferredRecipe::new(),
                &pool,
                BomOptions::default(),
            );
            Some(if bom.craftability == Craftability::ReadyChain {
                CraftabilityBadge::ChainCraftable
            } else {
                CraftabilityBadge::Missing { have, need }
            })
        }
        BookmarkEntry::SavedRecipe {
            recipe_id,
            output_key,
            target_count,
            ..
        } => {
            let recipe = data.recipes.get(recipe_id)?;
            let scale = target_count.saturating_mul(mult).max(1);
            let (mut have_sum, mut need_sum) = (0u32, 0u32);
            for ing in recipe.ingredients() {
                let req = ing.count.saturating_mul(scale);
                need_sum = need_sum.saturating_add(req);
                have_sum = have_sum.saturating_add(inv.count(ing.item).min(req));
            }
            if need_sum == 0 || have_sum >= need_sum {
                return Some(CraftabilityBadge::Craftable);
            }
            let book = FlowBook::new(data.items, data.recipes, &[]);
            let pool = IngredientPool::from_inventory(data.items, inv);
            let need_out = u64::from(recipe.output.count.max(1)).saturating_mul(u64::from(scale));
            let targets = [BomTarget::with_recipe(
                output_key.clone(),
                need_out,
                recipe_id.clone(),
            )];
            let bom = solve_targets(
                &book,
                data.items,
                &targets,
                &PreferredRecipe::new(),
                &pool,
                BomOptions::default(),
            );
            Some(match bom.craftability {
                Craftability::ReadyDirect => CraftabilityBadge::Craftable,
                Craftability::ReadyChain => CraftabilityBadge::ChainCraftable,
                Craftability::Missing => CraftabilityBadge::Missing {
                    have: have_sum,
                    need: need_sum,
                },
            })
        }
    }
}

/// 汇总整个配方组的三态现料可做徽章（`ChainMode` 组直接联动多目标 BOM 求解器点亮 `⛓`）。
pub fn group_badge(group: &RecipeGroup, data: &Data, inv: &Inventory) -> Option<CraftabilityBadge> {
    if group.entries.is_empty() {
        return None;
    }
    if group.mode == GroupMode::ChainMode {
        let book = FlowBook::new(data.items, data.recipes, &[]);
        let pool = IngredientPool::from_inventory(data.items, inv);
        let bom = solve_group(
            &book,
            data.items,
            group,
            &PreferredRecipe::new(),
            &pool,
            BomOptions::default(),
        );
        return Some(match bom.craftability {
            Craftability::ReadyDirect | Craftability::ReadyChain => {
                let all_direct = group
                    .entries
                    .iter()
                    .all(|e| direct_ready(e, data, inv, group.batch_multiplier));
                if all_direct && bom.craftability == Craftability::ReadyDirect {
                    CraftabilityBadge::Craftable
                } else {
                    CraftabilityBadge::ChainCraftable
                }
            }
            Craftability::Missing => {
                let ok = bom.raw_materials.iter().filter(|r| r.deficit == 0).count() as u32;
                let total = bom.raw_materials.len().max(1) as u32;
                CraftabilityBadge::Missing {
                    have: ok,
                    need: total,
                }
            }
        });
    }
    let (mut ready, mut chain_ready) = (0u32, 0u32);
    let total = group.entries.len() as u32;
    for entry in &group.entries {
        match entry_badge(entry, data, inv, group.batch_multiplier) {
            Some(CraftabilityBadge::Craftable) => ready += 1,
            Some(CraftabilityBadge::ChainCraftable) => chain_ready += 1,
            _ => {}
        }
    }
    Some(if ready == total {
        CraftabilityBadge::Craftable
    } else if ready + chain_ready == total {
        CraftabilityBadge::ChainCraftable
    } else {
        CraftabilityBadge::Missing {
            have: ready,
            need: total,
        }
    })
}

fn direct_ready(
    entry: &BookmarkEntry,
    data: &Data,
    inv: &Inventory,
    batch_multiplier: u32,
) -> bool {
    let mult = batch_multiplier.max(MIN_BATCH_MULTIPLIER);
    match entry {
        BookmarkEntry::PinnedItem {
            item_key,
            target_count,
        } => data
            .items
            .id(item_key)
            .is_some_and(|id| inv.count(id) >= target_count.saturating_mul(mult).max(1)),
        BookmarkEntry::SavedRecipe {
            recipe_id,
            target_count,
            ..
        } => data.recipes.get(recipe_id).is_some_and(|r| {
            let scale = target_count.saturating_mul(mult).max(1);
            r.ingredients()
                .iter()
                .all(|ing| inv.count(ing.item) >= ing.count.saturating_mul(scale))
        }),
    }
}

pub(crate) fn badge_style(badge: CraftabilityBadge) -> (String, Color) {
    match badge {
        CraftabilityBadge::Craftable => ("✓".to_owned(), GOOD),
        CraftabilityBadge::ChainCraftable => ("⛓".to_owned(), CYAN),
        CraftabilityBadge::Missing { have, need } => (
            format!("{have}/{need}"),
            if have > 0 { ENERGY } else { WARN },
        ),
    }
}

pub(crate) fn group_display_name(group: &RecipeGroup) -> String {
    if group.id == DEFAULT_GROUP_ID && group.name == DEFAULT_GROUP_ID {
        crate::i18n::tr("ui.bookmark.default_group")
    } else {
        group.name.clone()
    }
}
