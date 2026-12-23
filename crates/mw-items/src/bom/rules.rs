//! BOM 辅助数据结构与规则匹配辅助：原料行、余料、催化剂、容器返还与耐久消耗。

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

use super::rollup::CycleGuard;
use super::{BomOptions, BomTarget};
use crate::bookmark::{
    BookmarkEntry, PreferredRecipe, RecipeGroup, MAX_BATCH_MULTIPLIER, MIN_BATCH_MULTIPLIER,
};
use crate::flow::FlowBook;
use crate::ItemRegistry;

pub(crate) enum Choice {
    Raw,
    Use(usize),
    CycleBroken(Vec<String>),
    Unresolved { depth_limited: bool },
}

pub(crate) fn choose_way(
    book: &FlowBook,
    preferred: &PreferredRecipe,
    guard: &CycleGuard,
    options: BomOptions,
    res_id: usize,
    key: &str,
    target_rid: Option<&str>,
) -> Choice {
    let ways = book.ways(res_id);
    if ways.is_empty() {
        return Choice::Raw;
    }
    if guard.depth() as u16 > options.max_depth {
        return Choice::Unresolved {
            depth_limited: true,
        };
    }
    let hit = |idx: usize| -> Option<Vec<String>> {
        ways[idx].inputs.iter().find_map(|&(r, _)| {
            let k = book.res_key(r);
            guard.contains(k).then(|| guard.cycle_keys(k))
        })
    };
    let pref = preferred.get(key).map(String::as_str).or(target_rid);
    if let Some(rid) = pref {
        if let Some(i) = ways
            .iter()
            .position(|w| w.recipe_id.as_deref() == Some(rid))
        {
            return hit(i).map_or(Choice::Use(i), Choice::CycleBroken);
        }
    }
    if ways.len() == 1 {
        return hit(0).map_or(Choice::Use(0), Choice::CycleBroken);
    }
    if let Some(def) = book.default_way(res_id) {
        if hit(def).is_none() {
            return Choice::Use(def);
        }
    }
    let mut first_cycle = None;
    for i in (0..ways.len()).filter(|&i| !book.is_unpack(res_id, i)) {
        match hit(i) {
            None => return Choice::Use(i),
            Some(c) if first_cycle.is_none() => first_cycle = Some(c),
            Some(_) => {}
        }
    }
    first_cycle.map_or(
        Choice::Unresolved {
            depth_limited: false,
        },
        Choice::CycleBroken,
    )
}

/// 配方附加语义规则：非消耗催化剂、容器返还物、工具耐久损耗与额外副产物。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BomRules {
    /// 按配方标识登记的非消耗催化剂物品键。
    pub recipe_catalysts: BTreeMap<String, BTreeSet<String>>,
    /// 全局非消耗催化剂物品键（出现在任意配方投入中均不按批次倍增）。
    pub global_catalysts: BTreeSet<String>,
    /// 按配方标识登记的容器返还物：（返还物品键，每次返还数量）。
    pub recipe_remainders: BTreeMap<String, Vec<(String, u64)>>,
    /// 按投入物品键映射的容器返还物（例如装液容器返还空容器）。
    pub container_remainders: BTreeMap<String, String>,
    /// 按配方标识登记的耐久工具损耗：（工具物品键，每次消耗耐久）。
    pub tool_wear: BTreeMap<String, Vec<(String, u64)>>,
    /// 按配方标识登记的额外副产物：（副产物键，每次产出数量）。
    pub byproducts: BTreeMap<String, Vec<(String, u64)>>,
}

impl BomRules {
    pub(crate) fn is_catalyst(&self, rid: Option<&str>, key: &str) -> bool {
        self.global_catalysts.contains(key)
            || rid.is_some_and(|r| {
                self.recipe_catalysts
                    .get(r)
                    .is_some_and(|s| s.contains(key))
            })
    }

    pub(crate) fn input_tool_wear(
        &self,
        items: &ItemRegistry,
        rid: Option<&str>,
        key: &str,
        per_run: u64,
    ) -> Option<u64> {
        if rid
            .and_then(|r| self.tool_wear.get(r))
            .is_some_and(|list| list.iter().any(|(k, _)| k == key))
        {
            return Some(0);
        }
        let def = items.get(items.id(key)?);
        (def.tool.is_some() || def.durability.is_some()).then_some(per_run.max(1))
    }

    pub(crate) fn apply_recipe(
        &self,
        rid: &str,
        runs: u64,
        catalysts: &mut BTreeSet<String>,
        remainders: &mut BTreeMap<String, u64>,
        durability: &mut BTreeMap<String, u64>,
        leftover_pool: &mut BTreeMap<String, u64>,
    ) {
        if let Some(c) = self.recipe_catalysts.get(rid) {
            catalysts.extend(c.iter().cloned());
        }
        for (k, n) in self.recipe_remainders.get(rid).into_iter().flatten() {
            add_count(remainders, k, runs.saturating_mul(*n));
        }
        for (k, w) in self.tool_wear.get(rid).into_iter().flatten() {
            add_count(durability, k, runs.saturating_mul(*w));
        }
        for (k, n) in self.byproducts.get(rid).into_iter().flatten() {
            add_count(leftover_pool, k, runs.saturating_mul(*n));
        }
    }
}

pub(crate) fn group_targets(group: &RecipeGroup) -> Vec<BomTarget> {
    let mult = u64::from(
        group
            .batch_multiplier
            .clamp(MIN_BATCH_MULTIPLIER, MAX_BATCH_MULTIPLIER),
    );
    group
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
        .collect()
}

pub(crate) fn add_count(map: &mut BTreeMap<String, u64>, key: &str, delta: u64) {
    if delta > 0 {
        let e = map.entry(key.to_owned()).or_insert(0);
        *e = e.saturating_add(delta);
    }
}

/// 扁平化原始材料汇总行。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawMaterial {
    /// 原料稳定键。
    pub item_key: String,
    /// 总需求量。
    pub need: u64,
    /// 库存池可用数量。
    pub have: u64,
    /// 尚缺数量（`need.saturating_sub(have)`）。
    pub deficit: u64,
}

/// 净剩余余料与副产物条目。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Leftover {
    /// 资源稳定键。
    pub item_key: String,
    /// 最终净剩余数量。
    pub count: u64,
}

/// 非消耗催化剂条目（全链去重恒需 1 份，不随批量倍增）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalyst {
    /// 催化剂稳定键。
    pub item_key: String,
    /// 所需份数（恒为 1）。
    pub required: u64,
    /// 库存池持有数量。
    pub have: u64,
    /// 是否缺失。
    pub missing: bool,
}

/// 容器返还物条目。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContainerRemainder {
    /// 返还容器稳定键。
    pub item_key: String,
    /// 净返还数量。
    pub count: u64,
}

/// 耐久工具消耗汇总条目。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolDurability {
    /// 工具稳定键。
    pub tool_key: String,
    /// 全链预计消耗的总耐久点数。
    pub wear_needed: u64,
    /// 库存池持有同类工具的剩余耐久总和。
    pub remaining_have: u64,
    /// 耐久缺口。
    pub shortage: u64,
    /// 剩余耐久是否不足。
    pub insufficient: bool,
}
