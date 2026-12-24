//! 多层拓扑计划入口：从单配方、收藏配方组或任意目标表生成 [`CraftPlan`]。

use std::collections::BTreeSet;

use super::chunk::SolveCtx;
use super::slots::SimState;
use super::{
    BlockedMachineStep, ChainModeKind, CraftPlan, CraftStep, PreflightError, SpacePreflight,
    WorkstationTier, MAX_CHAIN_STEPS, MAX_TOTAL_RUNS,
};
use crate::bom::{
    solve_targets_with_rules, BomOptions, BomRules, BomSummary, BomTarget, IngredientPool,
    StockSource, DEFAULT_MAX_DEPTH,
};
use crate::bookmark::{BookmarkEntry, PreferredRecipe, RecipeGroup};
use crate::fill_plan::FillSnapshot;
use crate::flow::FlowBook;
use crate::item::ItemRegistry;
use crate::recipe::{Recipe, RecipeRegistry};
mod extract_steps_ops;
pub(crate) use extract_steps_ops::extract_steps;
use extract_steps_ops::factor_uniform_batch;
use extract_steps_ops::missing_targets;
pub(crate) use extract_steps_ops::pool_from_sim;
pub(crate) use extract_steps_ops::pool_from_snapshot;
pub(crate) use extract_steps_ops::scale_targets;

/// 从单个配方规划自底向上连锁合成计划。
#[allow(clippy::too_many_arguments)]
pub fn plan_chain_recipe(
    book: &FlowBook,
    reg: &ItemRegistry,
    recipes: &RecipeRegistry,
    snap: &FillSnapshot<'_>,
    recipe: &Recipe,
    preferred: &PreferredRecipe,
    tier: WorkstationTier,
    mode: ChainModeKind,
    reuse_held: bool,
    rules: &BomRules,
) -> Result<CraftPlan, PreflightError> {
    let key = reg.get(recipe.output.item).key.clone();
    let targets = [BomTarget::with_recipe(
        key,
        u64::from(recipe.output.count.max(1)),
        recipe.id.clone(),
    )];
    plan_chain_targets(
        book, reg, recipes, snap, &targets, preferred, tier, mode, reuse_held, rules,
    )
}

/// 从收藏配方组规划自底向上连锁合成计划。
#[allow(clippy::too_many_arguments)]
pub fn plan_chain_group(
    book: &FlowBook,
    reg: &ItemRegistry,
    recipes: &RecipeRegistry,
    snap: &FillSnapshot<'_>,
    group: &RecipeGroup,
    preferred: &PreferredRecipe,
    tier: WorkstationTier,
    mode: ChainModeKind,
    reuse_held: bool,
    rules: &BomRules,
) -> Result<CraftPlan, PreflightError> {
    let mult = u64::from(group.batch_multiplier.max(1));
    let targets: Vec<BomTarget> = group
        .entries
        .iter()
        .map(|entry| match entry {
            BookmarkEntry::PinnedItem {
                item_key,
                target_count,
            } => BomTarget {
                item_key: item_key.clone(),
                count: u64::from((*target_count).max(1)).saturating_mul(mult),
                recipe_id: None,
            },
            BookmarkEntry::SavedRecipe {
                recipe_id,
                output_key,
                target_count,
                ..
            } => BomTarget {
                item_key: output_key.clone(),
                count: u64::from((*target_count).max(1)).saturating_mul(mult),
                recipe_id: Some(recipe_id.clone()),
            },
        })
        .collect();
    plan_chain_targets(
        book, reg, recipes, snap, &targets, preferred, tier, mode, reuse_held, rules,
    )
}

/// 从任意多目标清单规划自底向上连锁合成计划（支持 1×、最大可做批与补齐缺口，自动分批）。
#[allow(clippy::too_many_arguments)]
pub fn plan_chain_targets(
    book: &FlowBook,
    reg: &ItemRegistry,
    recipes: &RecipeRegistry,
    snap: &FillSnapshot<'_>,
    targets: &[BomTarget],
    preferred: &PreferredRecipe,
    tier: WorkstationTier,
    mode: ChainModeKind,
    reuse_held: bool,
    rules: &BomRules,
) -> Result<CraftPlan, PreflightError> {
    let pool = pool_from_snapshot(reg, snap);
    let base_targets = match mode {
        ChainModeKind::CraftMissing => missing_targets(targets, &pool),
        ChainModeKind::Once | ChainModeKind::MaxExecutable => targets
            .iter()
            .filter(|t| t.count > 0 && !t.item_key.trim().is_empty())
            .cloned()
            .collect(),
    };
    if base_targets.is_empty() {
        return Err(PreflightError::EmptyPlan);
    }
    let opts = BomOptions {
        reuse_held_intermediates: reuse_held,
        max_depth: DEFAULT_MAX_DEPTH,
    };
    let one_bom = solve_targets_with_rules(book, reg, &base_targets, preferred, &pool, opts, rules);
    let (unit_steps, blocked) = extract_steps(&one_bom, recipes, tier)?;
    if unit_steps.is_empty() {
        if !blocked.is_empty() {
            return Ok(CraftPlan {
                tier,
                mode,
                steps: Vec::new(),
                blocked_machine_steps: blocked,
                preflight: SpacePreflight {
                    free_slots: SimState::from_snapshot(snap).initial_free,
                    ..SpacePreflight::default()
                },
                reuse_held,
            });
        }
        return Err(PreflightError::EmptyPlan);
    }
    let ctx = SolveCtx {
        book,
        reg,
        recipes,
        snap,
        preferred,
        tier,
        reuse_held,
        rules,
    };
    match mode {
        ChainModeKind::Once | ChainModeKind::CraftMissing => {
            if let Some((unit, mult)) = factor_uniform_batch(&base_targets) {
                ctx.solve_batches(&unit, mode, mult)
            } else {
                ctx.solve_batches(&base_targets, mode, 1)
            }
        }
        ChainModeKind::MaxExecutable => {
            let max_n = ctx.find_max_batches(&base_targets)?;
            ctx.solve_batches(&base_targets, mode, max_n)
        }
    }
}
