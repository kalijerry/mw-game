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

pub(crate) fn extract_steps(
    bom: &BomSummary,
    recipes: &RecipeRegistry,
    tier: WorkstationTier,
) -> Result<(Vec<CraftStep>, Vec<BlockedMachineStep>), PreflightError> {
    let (mut steps, mut blocked, mut blocked_out, mut total_runs) =
        (Vec::new(), Vec::new(), BTreeSet::new(), 0u64);
    for node in &bom.nodes {
        let Some(rid) = node.recipe_id.as_deref().filter(|_| node.runs > 0) else {
            continue;
        };
        let runs = u32::try_from(node.runs).unwrap_or(u32::MAX);
        let recipe = recipes.get(rid);
        if let Some(r) = recipe.filter(|r| r.is_grid() && !tier.allows_station(&r.station)) {
            return Err(PreflightError::NeedsWorkbench {
                recipe_id: r.id.clone(),
            });
        }
        let blocked_dep = recipe.is_some_and(|r| {
            !blocked_out.is_empty()
                && r.ingredients().iter().any(|ing| {
                    bom.nodes
                        .iter()
                        .filter(|n| blocked_out.contains(&n.item_key))
                        .any(|n| {
                            n.recipe_id
                                .as_deref()
                                .and_then(|id| recipes.get(id))
                                .is_some_and(|sub| sub.output.item == ing.item)
                        })
                })
        });
        let Some(recipe) = recipe.filter(|r| r.is_grid() && !blocked_dep) else {
            blocked_out.insert(node.item_key.clone());
            blocked.push(BlockedMachineStep {
                item_key: node.item_key.clone(),
                recipe_id: Some(rid.to_owned()),
                station: recipe
                    .map(|r| r.station.clone())
                    .or_else(|| node.station.clone())
                    .unwrap_or_default(),
                process_kind: node.process_kind,
                runs,
            });
            continue;
        };
        total_runs = total_runs.saturating_add(u64::from(runs));
        steps.push(CraftStep {
            recipe_id: recipe.id.clone(),
            runs,
        });
    }
    if steps.len() > MAX_CHAIN_STEPS {
        return Err(PreflightError::TooManySteps {
            steps: steps.len(),
            max: MAX_CHAIN_STEPS,
        });
    }
    if total_runs > u64::from(MAX_TOTAL_RUNS) {
        return Err(PreflightError::TooManyRuns {
            runs: total_runs,
            max: MAX_TOTAL_RUNS,
        });
    }
    Ok((steps, blocked))
}

fn missing_targets(targets: &[BomTarget], pool: &IngredientPool) -> Vec<BomTarget> {
    targets
        .iter()
        .filter_map(|t| {
            let need = t.count.saturating_sub(pool.total(&t.item_key));
            (need > 0).then(|| BomTarget {
                item_key: t.item_key.clone(),
                count: need,
                recipe_id: t.recipe_id.clone(),
            })
        })
        .collect()
}

fn factor_uniform_batch(targets: &[BomTarget]) -> Option<(Vec<BomTarget>, u32)> {
    if targets.len() == 1 && targets[0].count > 1 {
        let n = u32::try_from(targets[0].count).ok()?;
        let mut unit = targets[0].clone();
        unit.count = 1;
        return Some((vec![unit], n));
    }
    None
}

pub(crate) fn scale_targets(targets: &[BomTarget], factor: u64) -> Vec<BomTarget> {
    targets
        .iter()
        .map(|t| BomTarget {
            item_key: t.item_key.clone(),
            count: t.count.saturating_mul(factor.max(1)),
            recipe_id: t.recipe_id.clone(),
        })
        .collect()
}

pub(crate) fn pool_from_snapshot(reg: &ItemRegistry, snap: &FillSnapshot<'_>) -> IngredientPool {
    let mut pool = IngredientPool::from_inventory(reg, snap.inv);
    pool.add_inventory(StockSource::PlayerPack, reg, snap.pack);
    pool.add_inventory(StockSource::PlayerOffhand, reg, snap.off);
    pool.add_inventory(StockSource::PlayerMain, reg, snap.grid);
    for c in snap.containers {
        for s in c.slots.iter().flatten().copied() {
            pool.record_stack(StockSource::NearbyContainer, reg, s);
        }
    }
    pool
}

pub(crate) fn pool_from_sim(reg: &ItemRegistry, sim: &SimState) -> IngredientPool {
    let mut pool = IngredientPool::new();
    let mut push = |src, slots: &[Option<crate::item::ItemStack>]| {
        for s in slots.iter().flatten().copied() {
            pool.record_stack(src, reg, s);
        }
    };
    push(StockSource::PlayerMain, &sim.inv);
    push(StockSource::PlayerPack, &sim.pack);
    push(StockSource::PlayerOffhand, &sim.off);
    push(StockSource::PlayerMain, &sim.grid);
    for c in &sim.containers {
        push(StockSource::NearbyContainer, &c.slots);
    }
    pool
}
