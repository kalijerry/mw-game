//! 权威逐步骤仿真与 `SpacePreflight` 结算。

use std::collections::BTreeMap;

use super::slots::{coalesce_pulls, SimState};
use super::{
    ChainCraftSpec, CraftStep, PreflightError, SpacePreflight, WorkstationTier, MAX_TOTAL_RUNS,
};
use crate::bom::BomRules;
use crate::fill_plan::{FillPull, FillSnapshot};
use crate::item::{ItemId, ItemRegistry, ItemStack};
use crate::recipe::RecipeRegistry;

/// 权威仿真产出：执行后完整槽位快照、容器取料清单与空间预检统计。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SimulatedChain {
    /// 执行后的主背包槽位（含快捷栏）。
    pub inv: Vec<Option<ItemStack>>,
    /// 执行后的行囊槽位。
    pub pack: Vec<Option<ItemStack>>,
    /// 执行后的副手槽位。
    pub off: Vec<Option<ItemStack>>,
    /// 执行后的合成格槽位。
    pub grid: Vec<Option<ItemStack>>,
    /// 从外部容器抽取的明细，供容器域生成转移计划与守恒账。
    pub container_pulls: Vec<FillPull>,
    /// 精确空间预检、净产出、返还物与工具损耗统计。
    pub preflight: SpacePreflight,
}

impl SimState {
    pub(crate) fn run_step(
        &mut self,
        reg: &ItemRegistry,
        recipes: &RecipeRegistry,
        tier: WorkstationTier,
        step: &CraftStep,
        rules: &BomRules,
        step_outputs: &mut BTreeMap<ItemId, u32>,
    ) -> Result<(), PreflightError> {
        let recipe = recipes
            .get(&step.recipe_id)
            .ok_or_else(|| PreflightError::UnknownRecipe {
                recipe_id: step.recipe_id.clone(),
            })?;
        if !recipe.is_grid() {
            return Err(PreflightError::UnsupportedStation {
                recipe_id: recipe.id.clone(),
                station: recipe.station.clone(),
            });
        }
        if !tier.allows_station(&recipe.station) {
            return Err(if recipe.station == "workbench" {
                PreflightError::NeedsWorkbench {
                    recipe_id: recipe.id.clone(),
                }
            } else {
                PreflightError::UnsupportedStation {
                    recipe_id: recipe.id.clone(),
                    station: recipe.station.clone(),
                }
            });
        }
        let runs = step.runs;
        for key in rules.recipe_catalysts.get(&recipe.id).into_iter().flatten() {
            let id = reg.id(key).ok_or_else(|| PreflightError::MissingCatalyst {
                item_key: key.clone(),
            })?;
            if !self.has_item(id) {
                return Err(PreflightError::MissingCatalyst {
                    item_key: key.clone(),
                });
            }
        }
        let mut wear_reqs: BTreeMap<ItemId, u32> = BTreeMap::new();
        for (tool_key, per) in rules.tool_wear.get(&recipe.id).into_iter().flatten() {
            let need = u32::try_from(u64::from(runs).saturating_mul(*per)).unwrap_or(u32::MAX);
            let id = reg
                .id(tool_key)
                .ok_or_else(|| PreflightError::InsufficientDurability {
                    tool_key: tool_key.clone(),
                    need,
                    have: 0,
                })?;
            *wear_reqs.entry(id).or_insert(0) += need;
        }
        let mut consume_reqs: Vec<(ItemId, u32)> = Vec::new();
        let mut step_remainders: Vec<(ItemId, u32)> = Vec::new();
        for ing in recipe.ingredients() {
            let key = &reg.get(ing.item).key;
            if rules.is_catalyst(Some(&recipe.id), key) {
                if !self.has_item(ing.item) {
                    return Err(PreflightError::MissingCatalyst {
                        item_key: key.clone(),
                    });
                }
                continue;
            }
            if let Some(per) =
                rules.input_tool_wear(reg, Some(&recipe.id), key, u64::from(ing.count))
            {
                if per > 0 {
                    let w = u32::try_from(u64::from(runs).saturating_mul(per)).unwrap_or(u32::MAX);
                    *wear_reqs.entry(ing.item).or_insert(0) += w;
                }
                continue;
            }
            let need = ing
                .count
                .checked_mul(runs)
                .ok_or(PreflightError::TooManyRuns {
                    runs: u64::from(ing.count) * u64::from(runs),
                    max: MAX_TOTAL_RUNS,
                })?;
            consume_reqs.push((ing.item, need));
            if let Some(ret) = rules.container_remainders.get(key).and_then(|k| reg.id(k)) {
                step_remainders.push((ret, need));
            }
        }
        for (k, per) in rules
            .recipe_remainders
            .get(&recipe.id)
            .into_iter()
            .flatten()
        {
            if let Some(ret) = reg.id(k) {
                let n = u32::try_from(u64::from(runs).saturating_mul(*per)).unwrap_or(u32::MAX);
                step_remainders.push((ret, n));
            }
        }
        for (&tool_id, &need) in &wear_reqs {
            let have = self.tool_durability_have(reg, tool_id);
            if have < need {
                return Err(PreflightError::InsufficientDurability {
                    tool_key: reg.get(tool_id).key.clone(),
                    need,
                    have,
                });
            }
        }
        for &(item_id, need) in &consume_reqs {
            let have = self.count_plain(item_id);
            if have < need {
                return Err(PreflightError::MissingMaterial {
                    item_key: reg.get(item_id).key.clone(),
                    need,
                    have,
                });
            }
        }
        for (tool_id, need) in wear_reqs {
            self.apply_tool_wear(reg, tool_id, need);
            *self
                .tool_wear
                .entry(reg.get(tool_id).key.clone())
                .or_insert(0) += need;
        }
        for (item_id, need) in consume_reqs {
            self.take_plain(item_id, need);
            let from_chain = step_outputs.get_mut(&item_id).map_or(0, |avail| {
                let t = (*avail).min(need);
                *avail -= t;
                t
            });
            let ext = need - from_chain;
            if ext > 0 {
                *self
                    .raw_consumed
                    .entry(reg.get(item_id).key.clone())
                    .or_insert(0) += ext;
            }
        }
        let out_n = recipe
            .output
            .count
            .checked_mul(runs)
            .ok_or(PreflightError::TooManyRuns {
                runs: u64::from(recipe.output.count) * u64::from(runs),
                max: MAX_TOTAL_RUNS,
            })?;
        self.deposit_plain(reg, recipe.output.item, out_n);
        *step_outputs.entry(recipe.output.item).or_insert(0) += out_n;
        for (bp_k, per) in rules.byproducts.get(&recipe.id).into_iter().flatten() {
            if let Some(bp_id) = reg.id(bp_k) {
                let n = u32::try_from(u64::from(runs).saturating_mul(*per)).unwrap_or(u32::MAX);
                self.deposit_plain(reg, bp_id, n);
                *step_outputs.entry(bp_id).or_insert(0) += n;
            }
        }
        for (ret_id, n) in step_remainders {
            self.deposit_plain(reg, ret_id, n);
            *step_outputs.entry(ret_id).or_insert(0) += n;
            *self
                .remainders
                .entry(reg.get(ret_id).key.clone())
                .or_insert(0) += n;
        }
        self.update_peak();
        Ok(())
    }

    pub(crate) fn finalize(
        self,
        reg: &ItemRegistry,
        steps: Vec<CraftStep>,
        outputs: BTreeMap<ItemId, u32>,
    ) -> Result<SimulatedChain, PreflightError> {
        if self.peak_slots_needed > self.initial_free || !self.overflow.is_empty() {
            return Err(PreflightError::InsufficientSpace {
                need_slots: self.peak_slots_needed.max(self.initial_free + 1),
                have_slots: self.initial_free,
            });
        }
        let net_outputs = outputs
            .into_iter()
            .filter(|&(_, c)| c > 0)
            .map(|(id, c)| (reg.get(id).key.clone(), c))
            .collect();
        let preflight = SpacePreflight {
            peak_slots_needed: self.peak_slots_needed,
            free_slots: self.initial_free,
            chunks: vec![steps],
            executed_batches: 1,
            remaining_batches: 0,
            raw_consumed: self.raw_consumed,
            net_outputs,
            remainders: self.remainders,
            tool_wear: self.tool_wear,
        };
        Ok(SimulatedChain {
            inv: self.inv,
            pack: self.pack,
            off: self.off,
            grid: self.grid,
            container_pulls: coalesce_pulls(self.container_pulls),
            preflight,
        })
    }
}

/// 在给定权威只读快照上逐步骤校验并仿真 [`ChainCraftSpec`]，任何错误不改变原快照。
pub fn simulate_chain_spec(
    reg: &ItemRegistry,
    recipes: &RecipeRegistry,
    snap: &FillSnapshot<'_>,
    spec: &ChainCraftSpec,
    rules: &BomRules,
) -> Result<SimulatedChain, PreflightError> {
    let tier = spec.validate_bounds()?;
    let mut sim = SimState::from_snapshot(snap);
    let mut step_outputs = BTreeMap::new();
    for step in &spec.steps {
        sim.run_step(reg, recipes, tier, step, rules, &mut step_outputs)?;
    }
    sim.finalize(reg, spec.steps.clone(), step_outputs)
}
