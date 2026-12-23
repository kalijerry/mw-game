//! 空间紧张时的二分/贪心自动分批（Auto-Chunking）与最大可执行批数求解。

use std::collections::BTreeMap;

use super::plan::{extract_steps, pool_from_sim, pool_from_snapshot, scale_targets};
use super::slots::SimState;
use super::{
    BlockedMachineStep, ChainModeKind, CraftPlan, CraftStep, PreflightError, SimulatedChain,
    WorkstationTier, MAX_CHAIN_STEPS, MAX_TOTAL_RUNS,
};
use crate::bom::{solve_targets_with_rules, BomOptions, BomRules, BomTarget, DEFAULT_MAX_DEPTH};
use crate::bookmark::PreferredRecipe;
use crate::fill_plan::FillSnapshot;
use crate::flow::FlowBook;
use crate::item::{ItemId, ItemRegistry};
use crate::recipe::RecipeRegistry;

pub(crate) struct SolveCtx<'a> {
    pub book: &'a FlowBook,
    pub reg: &'a ItemRegistry,
    pub recipes: &'a RecipeRegistry,
    pub snap: &'a FillSnapshot<'a>,
    pub preferred: &'a PreferredRecipe,
    pub tier: WorkstationTier,
    pub reuse_held: bool,
    pub rules: &'a BomRules,
}

struct ChunkPick {
    count: u32,
    steps: Vec<CraftStep>,
    state: SimState,
    out: BTreeMap<ItemId, u32>,
}

impl SolveCtx<'_> {
    fn bom_opts(&self) -> BomOptions {
        BomOptions {
            reuse_held_intermediates: self.reuse_held,
            max_depth: DEFAULT_MAX_DEPTH,
        }
    }

    pub(crate) fn solve_batches(
        &self,
        unit_targets: &[BomTarget],
        mode: ChainModeKind,
        requested: u32,
    ) -> Result<CraftPlan, PreflightError> {
        let scaled = scale_targets(unit_targets, u64::from(requested));
        let pool = pool_from_snapshot(self.reg, self.snap);
        let bom = solve_targets_with_rules(
            self.book,
            self.reg,
            &scaled,
            self.preferred,
            &pool,
            self.bom_opts(),
            self.rules,
        );
        let (steps, blocked) = extract_steps(&bom, self.recipes, self.tier)?;
        match self.try_sim(&steps) {
            Ok(sim) => {
                let mut preflight = sim.preflight;
                preflight.executed_batches = requested;
                preflight.remaining_batches = 0;
                Ok(CraftPlan {
                    tier: self.tier,
                    mode,
                    steps,
                    blocked_machine_steps: blocked,
                    preflight,
                    reuse_held: self.reuse_held,
                })
            }
            Err(PreflightError::InsufficientSpace { .. }) if requested > 1 => {
                self.auto_chunk(unit_targets, mode, requested, blocked)
            }
            Err(e) => Err(e),
        }
    }

    fn auto_chunk(
        &self,
        unit_targets: &[BomTarget],
        mode: ChainModeKind,
        requested: u32,
        blocked: Vec<BlockedMachineStep>,
    ) -> Result<CraftPlan, PreflightError> {
        let mut state = SimState::from_snapshot(self.snap);
        let mut chunks: Vec<Vec<CraftStep>> = Vec::new();
        let mut merged_steps: Vec<CraftStep> = Vec::new();
        let mut outputs_acc: BTreeMap<ItemId, u32> = BTreeMap::new();
        let (mut done, mut remaining, mut total_runs) = (0u32, requested, 0u32);
        while remaining > 0 {
            let (mut lo, mut hi) = (1u32, remaining);
            let mut best: Option<ChunkPick> = None;
            while lo <= hi {
                let mid = lo + (hi - lo) / 2;
                let cur_pool = pool_from_sim(self.reg, &state);
                let scaled = scale_targets(unit_targets, u64::from(mid));
                let bom = solve_targets_with_rules(
                    self.book,
                    self.reg,
                    &scaled,
                    self.preferred,
                    &cur_pool,
                    self.bom_opts(),
                    self.rules,
                );
                let Ok((steps, _)) = extract_steps(&bom, self.recipes, self.tier) else {
                    hi = mid.saturating_sub(1);
                    continue;
                };
                let step_runs: u64 = steps.iter().map(|s| u64::from(s.runs)).sum();
                if merged_steps.len() + steps.len() > MAX_CHAIN_STEPS
                    || u64::from(total_runs) + step_runs > u64::from(MAX_TOTAL_RUNS)
                {
                    hi = mid.saturating_sub(1);
                    continue;
                }
                let mut trial = state.clone();
                let mut out_trial = outputs_acc.clone();
                let ok = steps.iter().all(|s| {
                    trial
                        .run_step(
                            self.reg,
                            self.recipes,
                            self.tier,
                            s,
                            self.rules,
                            &mut out_trial,
                        )
                        .is_ok()
                        && trial.overflow.is_empty()
                });
                if ok && trial.peak_slots_needed <= trial.initial_free {
                    best = Some(ChunkPick {
                        count: mid,
                        steps,
                        state: trial,
                        out: out_trial,
                    });
                    lo = mid.saturating_add(1);
                } else {
                    hi = mid.saturating_sub(1);
                }
            }
            let Some(pick) = best else {
                break;
            };
            total_runs = total_runs.saturating_add(pick.steps.iter().map(|s| s.runs).sum::<u32>());
            merged_steps.extend(pick.steps.iter().cloned());
            chunks.push(pick.steps);
            state = pick.state;
            outputs_acc = pick.out;
            done += pick.count;
            remaining -= pick.count;
        }
        if done == 0 {
            let single = scale_targets(unit_targets, 1);
            let pool = pool_from_snapshot(self.reg, self.snap);
            let bom = solve_targets_with_rules(
                self.book,
                self.reg,
                &single,
                self.preferred,
                &pool,
                self.bom_opts(),
                self.rules,
            );
            let (steps, _) = extract_steps(&bom, self.recipes, self.tier)?;
            return self.try_sim(&steps).and(Err(PreflightError::EmptyPlan));
        }
        let sim = state.finalize(self.reg, merged_steps.clone(), outputs_acc)?;
        let mut preflight = sim.preflight;
        preflight.chunks = chunks;
        preflight.executed_batches = done;
        preflight.remaining_batches = requested - done;
        Ok(CraftPlan {
            tier: self.tier,
            mode,
            steps: merged_steps,
            blocked_machine_steps: blocked,
            preflight,
            reuse_held: self.reuse_held,
        })
    }

    pub(crate) fn find_max_batches(
        &self,
        base_targets: &[BomTarget],
    ) -> Result<u32, PreflightError> {
        let (mut lo, mut hi, mut best, mut first_err) = (1u32, MAX_TOTAL_RUNS, 0u32, None);
        while lo <= hi {
            let mid = lo + (hi - lo) / 2;
            match self.solve_batches(base_targets, ChainModeKind::Once, mid) {
                Ok(plan) if plan.preflight.remaining_batches == 0 => {
                    best = mid;
                    lo = mid.saturating_add(1);
                }
                Ok(plan) if plan.preflight.executed_batches > best => {
                    best = plan.preflight.executed_batches;
                    hi = mid.saturating_sub(1);
                }
                Ok(_) => hi = mid.saturating_sub(1),
                Err(e) => {
                    if mid == 1 {
                        first_err = Some(e);
                    }
                    hi = mid.saturating_sub(1);
                }
            }
        }
        if best == 0 {
            return Err(first_err.unwrap_or(PreflightError::EmptyPlan));
        }
        Ok(best)
    }

    fn try_sim(&self, steps: &[CraftStep]) -> Result<SimulatedChain, PreflightError> {
        let mut sim = SimState::from_snapshot(self.snap);
        let mut out = BTreeMap::new();
        for s in steps {
            sim.run_step(self.reg, self.recipes, self.tier, s, self.rules, &mut out)?;
        }
        sim.finalize(self.reg, steps.to_vec(), out)
    }
}
