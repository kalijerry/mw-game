//! 算料规划只读配方目录：统一索引常规物品配方、流体配方与配方站等级。

use std::collections::{BTreeMap, BTreeSet};

use mw_items::stations::{FluidRecipe, StationBook};
use mw_items::{ItemRegistry, Kind, RecipeRegistry};
use serde::{Deserialize, Serialize};

/// 规划器中的资源条目（物品按件计，流体按毫升计）。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PlannerRes {
    /// 物品稳定键。
    Item(String),
    /// 流体稳定键（不含 `fluid:` 前缀）。
    Fluid(String),
}

impl PlannerRes {
    /// 转为统一的库存池查询键（流体带 `fluid:` 前缀）。
    pub fn pool_key(&self) -> String {
        match self {
            Self::Item(k) => k.clone(),
            Self::Fluid(k) => format!("fluid:{k}"),
        }
    }

    /// 是否为流体资源。
    pub fn is_fluid(&self) -> bool {
        matches!(self, Self::Fluid(_))
    }
}

/// 规划器内部统一索引的单条配方元数据（涵盖常规物品配方与流体配方）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannerRecipe {
    /// 配方唯一标识。
    pub id: String,
    /// 配方站标识。
    pub station: String,
    /// 最低设备等级（0 表示基础/手持/无等级限制）。
    pub min_tier: u8,
    /// 每执行一次消耗的输入列表。
    pub inputs: Vec<(PlannerRes, u64)>,
    /// 主产物及每次产出量。
    pub output: (PlannerRes, u64),
    /// 伴随产出的固定副产物列表。
    pub byproducts: Vec<(PlannerRes, u64)>,
    /// 单次加工耗时（游戏毫秒）。
    pub time_ms: u32,
    /// 单次加工能量消耗。
    pub energy: u32,
}

impl PlannerRecipe {
    /// 该配方是否包含流体输入、输出或副产物。
    pub fn has_fluid(&self) -> bool {
        self.output.0.is_fluid()
            || self.inputs.iter().any(|(r, _)| r.is_fluid())
            || self.byproducts.iter().any(|(r, _)| r.is_fluid())
    }

    /// 该配方是否产生副产物。
    pub fn has_byproduct(&self) -> bool {
        !self.byproducts.is_empty()
    }
}

/// 算料规划只读配方目录：按输出键确定性索引全部常规与流体配方。
#[derive(Clone, Debug, Default)]
pub struct PlannerCatalog {
    recipes: Vec<PlannerRecipe>,
    by_id: BTreeMap<String, usize>,
    by_output: BTreeMap<String, Vec<usize>>,
    by_input: BTreeMap<String, Vec<usize>>,
    station_tiers: BTreeMap<String, u8>,
}

impl PlannerCatalog {
    /// 从物品表、配方表与配方站资料构建规划目录。
    pub fn from_registries(
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
        stations: &StationBook,
    ) -> Self {
        let mut cat = Self::default();
        for r in recipes.all() {
            let inputs = r
                .ingredients()
                .into_iter()
                .map(|s| {
                    (
                        PlannerRes::Item(items.get(s.item).key.clone()),
                        u64::from(s.count),
                    )
                })
                .collect();
            let output = (
                PlannerRes::Item(items.get(r.output.item).key.clone()),
                u64::from(r.output.count.max(1)),
            );
            let byproducts = recipes
                .extras(&r.id)
                .iter()
                .map(|s| {
                    (
                        PlannerRes::Item(items.get(s.item).key.clone()),
                        u64::from(s.count),
                    )
                })
                .collect();
            let (time_ms, energy) = match &r.kind {
                Kind::Process {
                    time_ms, energy, ..
                } => (*time_ms, *energy),
                _ => (0, 0),
            };
            let min_tier = stations.tier(&r.station).unwrap_or(0);
            cat.station_tiers
                .entry(r.station.clone())
                .and_modify(|t| *t = (*t).min(min_tier))
                .or_insert(min_tier);
            cat.push_recipe(PlannerRecipe {
                id: r.id.clone(),
                station: r.station.clone(),
                min_tier,
                inputs,
                output,
                byproducts,
                time_ms,
                energy,
            });
        }
        for (idx, f) in stations.fluids().iter().enumerate() {
            cat.add_fluid_recipe(idx, f, stations);
        }
        cat
    }

    /// 直接注册一条规划配方（供测试或自定义目录构造使用）。
    pub fn push_recipe(&mut self, recipe: PlannerRecipe) {
        if self.by_id.contains_key(&recipe.id) {
            return;
        }
        let idx = self.recipes.len();
        self.by_id.insert(recipe.id.clone(), idx);
        let out_key = recipe.output.0.pool_key();
        self.by_output.entry(out_key).or_default().push(idx);
        let mut seen_inputs = BTreeSet::new();
        for (res, _) in &recipe.inputs {
            let key = res.pool_key();
            if seen_inputs.insert(key.clone()) {
                self.by_input.entry(key).or_default().push(idx);
            }
        }
        self.station_tiers
            .entry(recipe.station.clone())
            .and_modify(|t| *t = (*t).min(recipe.min_tier))
            .or_insert(recipe.min_tier);
        self.recipes.push(recipe);
    }

    fn add_fluid_recipe(&mut self, seq: usize, f: &FluidRecipe, stations: &StationBook) {
        let mut inputs = Vec::new();
        for (k, n) in &f.items_in {
            inputs.push((PlannerRes::Item(k.clone()), u64::from(*n)));
        }
        for (k, ml) in &f.fluids_in {
            inputs.push((PlannerRes::Fluid(k.clone()), u64::from(*ml)));
        }
        let mut outs = Vec::new();
        for (k, n) in &f.items_out {
            outs.push((PlannerRes::Item(k.clone()), u64::from((*n).max(1))));
        }
        for (k, ml) in &f.fluids_out {
            outs.push((PlannerRes::Fluid(k.clone()), u64::from((*ml).max(1))));
        }
        let min_tier = f.min_tier.max(stations.tier(&f.station).unwrap_or(0));
        for (sub, (out_res, out_amt)) in outs.iter().enumerate() {
            let byproducts = outs
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != sub)
                .map(|(_, pair)| pair.clone())
                .collect();
            self.push_recipe(PlannerRecipe {
                id: format!("fluid:{}:{seq}:{sub}", f.station),
                station: f.station.clone(),
                min_tier,
                inputs: inputs.clone(),
                output: (out_res.clone(), *out_amt),
                byproducts,
                time_ms: f.time_ms,
                energy: f.energy,
            });
        }
    }

    /// 全部规划配方，按登记顺序。
    pub fn all(&self) -> &[PlannerRecipe] {
        &self.recipes
    }

    /// 按配方标识查找。
    pub fn get(&self, id: &str) -> Option<&PlannerRecipe> {
        self.by_id.get(id).map(|&i| &self.recipes[i])
    }

    /// 查询能产出某资源键的全部替代配方。
    pub fn makers_for(&self, pool_key: &str) -> Vec<&PlannerRecipe> {
        self.by_output
            .get(pool_key)
            .into_iter()
            .flatten()
            .map(|&i| &self.recipes[i])
            .collect()
    }

    /// 查询以某资源键作为输入的全部配方。
    pub fn uses_of(&self, pool_key: &str) -> Vec<&PlannerRecipe> {
        self.by_input
            .get(pool_key)
            .into_iter()
            .flatten()
            .map(|&i| &self.recipes[i])
            .collect()
    }

    /// 查询某配方站的最低设备等级。
    pub fn station_tier(&self, station: &str) -> u8 {
        self.station_tiers.get(station).copied().unwrap_or(0)
    }
}
