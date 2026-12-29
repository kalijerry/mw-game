//! 同样的料能做出几种东西时先选配方：找出“同料不同产物”的配方，它们不按料自动做。
use super::{Choices, Recipe, Station};
use mw_machine::{Machine, MachineView};
use std::collections::{BTreeMap, BTreeSet};

/// 配方吃哪几种物品和流体，不计用量。
fn taken(r: &Recipe) -> (BTreeSet<u32>, BTreeSet<u32>) {
    let items = r.inputs.iter().map(|&(id, _)| id).collect();
    let fluids = r.fluids.inputs.iter().map(|&(id, _)| id).collect();
    (items, fluids)
}

/// 主产物：第一样物品，没有物品产出时取第一样流体。
fn made(r: &Recipe) -> (Option<u32>, Option<u32>) {
    match r.outputs.first() {
        Some(&(id, _)) => (Some(id), None),
        None => (None, r.fluids.outputs.first().map(|&(id, _)| id)),
    }
}

/// 机器里每样投料都有一点了，不管够不够一批。
fn loaded(m: &Machine, r: &Recipe) -> bool {
    let fluid = |(i, &(id, _)): (usize, &(u32, u32))| {
        m.tanks_in
            .get(i)
            .and_then(|t| t.read().unwrap_or_else(|e| e.into_inner()).contents())
            .is_some_and(|(held, _)| held == id)
    };
    r.inputs.iter().all(|&(id, _)| m.input.count(id) > 0)
        && r.fluids.inputs.iter().enumerate().all(fluid)
}

impl Station {
    /// 记下每条配方的同料对手。`manual` 里的配方本来就不自动做，不算对手。
    pub(super) fn link_rivals(&mut self, manual: &BTreeSet<u32>) {
        let mut groups = BTreeMap::<_, Vec<usize>>::new();
        for (rank, r) in self.recipes.iter().enumerate() {
            let key = taken(r);
            let empty = key.0.is_empty() && key.1.is_empty();
            if !empty && !manual.contains(&r.id) {
                groups.entry(key).or_default().push(rank);
            }
        }
        for group in groups.values() {
            for &rank in group {
                let own = made(&self.recipes[rank]);
                let others: Vec<usize> = group
                    .iter()
                    .copied()
                    .filter(|&r| made(&self.recipes[r]) != own)
                    .collect();
                if !others.is_empty() {
                    self.rivals.insert(rank, others);
                }
            }
        }
    }

    /// 这台机器现在有没有别的东西能用同样的料做出来。没研究完、等级不够、冷热不合的不算。
    pub(super) fn ambiguous(&self, m: &Machine, rank: usize, open: &BTreeSet<u32>) -> bool {
        let able = |&r: &usize| {
            let recipe = &self.recipes[r];
            !self.locked(r, open) && recipe.min_tier <= m.tier() && m.suits_climate(recipe.id)
        };
        self.rivals.get(&rank).is_some_and(|v| v.iter().any(able))
    }
}

impl Choices {
    /// 要不要提示玩家先选配方：整台都要选的工位，或没指定配方、投的料又能做出几种东西。
    pub(crate) fn must_pick(&self, m: &Machine, open: &BTreeSet<u32>) -> bool {
        let Some(s) = m.recipe_block().and_then(|b| self.0.get(&b)) else {
            return false;
        };
        let waits = |(rank, r): (usize, &Recipe)| {
            !s.locked(rank, open) && loaded(m, r) && s.ambiguous(m, rank, open)
        };
        s.pick_first || m.recipe_choice().is_none() && s.recipes.iter().enumerate().any(waits)
    }

    /// 自动化照订单做 `id` 这条配方前，要不要先指定它：按料自动做不出它，或机器已指定了别的。
    pub(crate) fn needs_choice(&self, m: &Machine, id: u32, open: &BTreeSet<u32>) -> bool {
        let Some(s) = m.recipe_block().and_then(|b| self.0.get(&b)) else {
            return false;
        };
        let rank = s.by_id.get(&id);
        s.pick_first
            || m.recipe_choice().is_some()
            || rank.is_some_and(|&r| s.ambiguous(m, r, open))
    }

    /// 把各机器方块的配方原料清单装进 `factory.machines`，供进料口按选定配方过滤。
    pub(crate) fn install_recipe_inputs(&self, factory: &mut mw_machine::Factory) {
        for (&block, station) in &self.0 {
            let mut map = mw_machine::RecipeInputs::new();
            for recipe in &station.recipes {
                let mut items: Vec<u32> = recipe.inputs.iter().map(|&(id, _)| id).collect();
                items.sort_unstable();
                items.dedup();
                map.insert(recipe.id, items.into());
            }
            factory.machines.set_recipe_inputs(block, map);
        }
    }
}
