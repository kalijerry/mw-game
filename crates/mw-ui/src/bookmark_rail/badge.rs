//! 左侧收藏栏三态现料可做徽章计算与名称显示辅助。

use mw_items::bookmark::DEFAULT_GROUP_ID;
use mw_items::{BookmarkEntry, Inventory, RecipeGroup, MIN_BATCH_MULTIPLIER};

use super::CraftabilityBadge;
use crate::draw::Color;
use crate::theme::{CYAN, ENERGY, GOOD, WARN};
use crate::ui::Data;

/// 计算单条收藏记录的三态现料可做徽章。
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
            Some(if have >= need {
                CraftabilityBadge::Craftable
            } else {
                CraftabilityBadge::Missing { have, need }
            })
        }
        BookmarkEntry::SavedRecipe {
            recipe_id,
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
            Some(if need_sum == 0 || have_sum >= need_sum {
                CraftabilityBadge::Craftable
            } else {
                CraftabilityBadge::Missing {
                    have: have_sum,
                    need: need_sum,
                }
            })
        }
    }
}

/// 汇总整个配方组的三态现料可做徽章。
pub fn group_badge(group: &RecipeGroup, data: &Data, inv: &Inventory) -> Option<CraftabilityBadge> {
    if group.entries.is_empty() {
        return None;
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
