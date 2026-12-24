//! 从 `plan` 拆出：`extract_steps`、`missing_targets`、`factor_uniform_batch` 等。

use super::*;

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

pub(super) fn missing_targets(targets: &[BomTarget], pool: &IngredientPool) -> Vec<BomTarget> {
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

pub(super) fn factor_uniform_batch(targets: &[BomTarget]) -> Option<(Vec<BomTarget>, u32)> {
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
