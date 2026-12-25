//! 畜牧产出规则、后期功能蜂种与含矿蜂巢预算接线层。
//!
//! 全部复用 `mw_husbandry::bio_creature_yield`、`mw_husbandry::budget` 与
//! `mw_crops::bio_cls_comb_later` 的整数周期规则，与更新频率无关。

use crate::{HusbandrySnapshot, HusbandrySystem};
pub use mw_crops::bio_cls_comb_later::{
    candidates as comb_candidates, settle_mutation as settle_comb_mutation,
    species as comb_species, CombSpecies, Cond as CombCond, Dominance, Origin as CombOrigin,
    Site as CombSite, COMB_TABLE, NEARBY_RADIUS,
};
pub use mw_crops::bio_themed_species::{comb_cycle as ore_comb_cycle_capped, FINES_CAP_ITEMS};
pub use mw_husbandry::bio_creature_yield::{
    fence_capacity, pen_wild_herd, sampled_archive, sim_pod_def, Livestock as LivestockKind,
    CELLS_PER_ADULT, DAIRY_CYCLE_MS, FLEECE_CYCLE_MS, FOWL_CYCLE_MS, POD_CYCLE_MS,
    POD_MEDIUM_MICRO, POD_POWER_PER_S, PORTION_MICRO,
};
use mw_husbandry::BeeRules;
pub use mw_husbandry::{min_energy_per_share, Mods};
use std::collections::{BTreeMap, BTreeSet};

/// 1 份流体（等于 4 个 1/4 份）对应的微份数，与 `bees.json` 中乙醇条件一致。
pub const ETHANOL_MICRO_PER_SHARE: u32 = 1_000_000;
/// 1/4 份流体对应的微份数。
pub const ETHANOL_MICRO_PER_QUARTER: u32 = ETHANOL_MICRO_PER_SHARE / 4;
/// 功能蜂种育种达标所需的最少非野生蜂种数量。
pub const MIN_FUNCTIONAL_BEES: usize = 1;

/// 将储罐中的微份乙醇按后期蜂巢规则结算一次突变消耗，返回剩余微份。
/// 非酒蜂等无储罐条件的蜂种原样返回。
pub fn settle_ethanol_micro(spec: &CombSpecies, ethanol_micro: u32) -> u32 {
    let quarters = ethanol_micro / ETHANOL_MICRO_PER_QUARTER;
    let rem = ethanol_micro % ETHANOL_MICRO_PER_QUARTER;
    let left_quarters = settle_comb_mutation(spec, quarters);
    left_quarters
        .saturating_mul(ETHANOL_MICRO_PER_QUARTER)
        .saturating_add(rem)
}

/// 核对全部含矿蜂巢相对于挖矿/冶炼基准能耗的预算约束。
pub fn check_ore_comb_budget(
    rules: &BeeRules,
    ore_energy_per_share: &BTreeMap<String, u64>,
) -> Result<(), Vec<String>> {
    rules.check_budget(ore_energy_per_share)
}

/// 畜牧与蜂场侧对农牧生态通关里程碑的只读贡献。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HusbandryMilestone {
    /// 已观测到的非野生功能蜂种蜂巢标识列表。
    pub functional_bees: Vec<String>,
    /// 已观测到的非野生功能蜂种数量。
    pub functional_bee_count: usize,
    /// 已观测到的含矿蜂巢产出标识列表。
    pub ore_combs_produced: Vec<String>,
    /// 蜂箱当前是否存在活跃蜂王（木蜂箱或工业蜂场任一）。
    pub hive_life_active: bool,
    /// 是否达到功能蜂种育种目标（至少 [`MIN_FUNCTIONAL_BEES`] 种非野生蜂种）。
    pub target_met: bool,
}

impl HusbandrySnapshot {
    /// 导出畜牧与蜂场侧的只读里程碑状态。
    pub fn milestone(&self) -> HusbandryMilestone {
        let mut functional = BTreeSet::new();
        let mut ore_combs = BTreeSet::new();
        for (item, &n) in &self.outputs {
            if n == 0 {
                continue;
            }
            if let Some(sp) = comb_species(item) {
                if !sp.is_wild() {
                    functional.insert(item.clone());
                }
            }
            if item.starts_with("base:comb_ore_") {
                ore_combs.insert(item.clone());
            }
        }
        let functional_bees: Vec<String> = functional.into_iter().collect();
        let ore_combs_produced: Vec<String> = ore_combs.into_iter().collect();
        let functional_bee_count = functional_bees.len();
        HusbandryMilestone {
            functional_bees,
            functional_bee_count,
            ore_combs_produced,
            hive_life_active: self.life_any(),
            target_met: functional_bee_count >= MIN_FUNCTIONAL_BEES,
        }
    }
}

impl HusbandrySystem {
    /// 只读访问本系统的蜂种与突变规则表。
    pub fn bee_rules(&self) -> &BeeRules {
        &self.rules.bees
    }

    /// 核对本系统含矿蜂巢相对于指定基准能耗的预算守恒。
    pub fn check_ore_comb_budget(
        &self,
        ore_energy_per_share: &BTreeMap<String, u64>,
    ) -> Result<(), Vec<String>> {
        check_ore_comb_budget(&self.rules.bees, ore_energy_per_share)
    }

    /// 返回按 `mw_husbandry::bio_creature_yield` 构造的模拟舱默认参数（与宿主规则一致）。
    pub fn creature_pod_spec() -> mw_husbandry::PodDef {
        sim_pod_def()
    }
}
