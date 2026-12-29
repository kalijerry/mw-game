//! 资源总账汇总：叶子原料、流体、理论机时、峰值功率与库存扣减净缺口。

use std::collections::BTreeMap;

use mw_items::bom::IngredientPool;
use serde::{Deserialize, Serialize};

use super::catalog::PlannerRes;
use super::tree::PlanTree;

/// 单种资源（物品或流体）的汇总行。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerLine {
    /// 资源标识。
    pub res: PlannerRes,
    /// 全部叶子需求累计总量。
    pub gross_need: u64,
    /// 背包与已连接库网现有库存总量。
    pub have: u64,
    /// 扣除现有库存后的净缺口（`gross_need.saturating_sub(have)`）。
    pub net_shortage: u64,
    /// 全部步骤副产出的累计总量。
    pub byproduct_produced: u64,
}

/// 单个配方站的工时与功率负载统计。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StationLoad {
    /// 累计执行批次。
    pub runs: u64,
    /// 累计理论机时（游戏毫秒）。
    pub total_time_ms: u64,
    /// 该工位涉及的最高设备等级。
    pub max_tier: u8,
    /// 该工位单批次最高瞬时功率（`energy * 1000 / time_ms`）。
    pub peak_power: u64,
}

/// 整棵配方树的资源与产能总账。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceLedger {
    /// 叶子原材料汇总（按键名排序，不含流体）。
    pub raw_items: Vec<LedgerLine>,
    /// 叶子流体汇总（按键名排序，单位 mL）。
    pub fluids: Vec<LedgerLine>,
    /// 全部步骤产生的副产物汇总（按键名排序）。
    pub byproducts: Vec<(PlannerRes, u64)>,
    /// 各配方站负载明细。
    pub stations: BTreeMap<String, StationLoad>,
    /// 理论总机时（游戏毫秒）。
    pub total_time_ms: u64,
    /// 全部步骤累计能耗。
    pub total_energy: u64,
    /// 全部活跃工位并联估算的峰值功率（各工位峰值功率之和）。
    pub peak_power: u64,
    /// 是否存在任一环状阻断节点。
    pub has_cycle: bool,
    /// 总账中存在净缺口的资源条数。
    pub shortage_count: usize,
}

fn step_power(energy: u32, time_ms: u32) -> u64 {
    if energy == 0 {
        return 0;
    }
    let e = u64::from(energy);
    if time_ms == 0 {
        e
    } else {
        e.saturating_mul(1000).div_ceil(u64::from(time_ms))
    }
}

/// 由展开后的 [`PlanTree`] 与只读 [`IngredientPool`] 汇总资源总账与净缺口。
pub fn summarize_ledger(tree: &PlanTree, pool: &IngredientPool) -> ResourceLedger {
    let mut item_totals: BTreeMap<String, (PlannerRes, u64)> = BTreeMap::new();
    let mut fluid_totals: BTreeMap<String, (PlannerRes, u64)> = BTreeMap::new();
    let mut byproduct_totals: BTreeMap<String, (PlannerRes, u64)> = BTreeMap::new();
    let mut stations: BTreeMap<String, StationLoad> = BTreeMap::new();
    let mut total_time_ms: u64 = 0;
    let mut total_energy: u64 = 0;

    for node in &tree.nodes {
        if node.is_leaf && node.net_need > 0 && !node.cycle_blocked {
            let key = node.res.pool_key();
            let target = if node.res.is_fluid() {
                &mut fluid_totals
            } else {
                &mut item_totals
            };
            target
                .entry(key)
                .and_modify(|(_, amt)| *amt = amt.saturating_add(node.net_need))
                .or_insert_with(|| (node.res.clone(), node.net_need));
        }

        if node.runs > 0 {
            let step_time = node.runs.saturating_mul(u64::from(node.time_ms));
            let step_energy = node.runs.saturating_mul(u64::from(node.energy));
            total_time_ms = total_time_ms.saturating_add(step_time);
            total_energy = total_energy.saturating_add(step_energy);

            if let Some(st) = &node.station {
                let load = stations.entry(st.clone()).or_default();
                load.runs = load.runs.saturating_add(node.runs);
                load.total_time_ms = load.total_time_ms.saturating_add(step_time);
                load.max_tier = load.max_tier.max(node.min_tier);
                load.peak_power = load.peak_power.max(step_power(node.energy, node.time_ms));
            }
        }

        for (bp_res, bp_amt) in &node.byproducts {
            if *bp_amt == 0 {
                continue;
            }
            let key = bp_res.pool_key();
            byproduct_totals
                .entry(key)
                .and_modify(|(_, amt)| *amt = amt.saturating_add(*bp_amt))
                .or_insert_with(|| (bp_res.clone(), *bp_amt));
        }
    }

    let build_lines = |map: BTreeMap<String, (PlannerRes, u64)>| -> Vec<LedgerLine> {
        map.into_iter()
            .map(|(key, (res, gross_need))| {
                let have = pool.total(&key);
                let net_shortage = gross_need.saturating_sub(have);
                let byproduct_produced = byproduct_totals.get(&key).map_or(0, |(_, v)| *v);
                LedgerLine {
                    res,
                    gross_need,
                    have,
                    net_shortage,
                    byproduct_produced,
                }
            })
            .collect()
    };

    let raw_items = build_lines(item_totals);
    let fluids = build_lines(fluid_totals);
    let shortage_count = raw_items
        .iter()
        .chain(fluids.iter())
        .filter(|l| l.net_shortage > 0)
        .count();
    let byproducts = byproduct_totals.into_values().collect();
    let peak_power = stations
        .values()
        .map(|s| s.peak_power)
        .fold(0u64, u64::saturating_add);

    ResourceLedger {
        raw_items,
        fluids,
        byproducts,
        stations,
        total_time_ms,
        total_energy,
        peak_power,
        has_cycle: tree.has_cycle,
        shortage_count,
    }
}
