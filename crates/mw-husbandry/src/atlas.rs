//! 蜂种图鉴查询。
//!
//! 直接读取 [`BeeRules`] 与其中的突变规则，确保图鉴展示的亲本路径、
//! 开花方块与温湿度条件与实际杂交/产材判定完全同源。

use crate::{BeeRules, Product};
use mw_genome::{Cond, Missing, SiteView, Window};

/// 图鉴中展示的蜂种杂交路径，与 [`BeeRules::mutations`] 同源。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BeeCrossPath {
    /// 对应 `rules.mutations.rules` 的下标。
    pub rule_index: usize,
    /// 亲本蜂种下标。
    pub parents: (u16, u16),
    /// 亲本蜂种 ID。
    pub parent_ids: (String, String),
    /// 目标子代蜂种下标。
    pub result: u16,
    /// 目标子代蜂种 ID。
    pub result_id: String,
    /// 基础突变概率（万分比）。
    pub chance: u16,
    /// 全部杂交附加条件。
    pub conds: Vec<Cond>,
    /// 从 `conds` 中提取的开花/伴生方块要求 `(方块 ID, 半径)`。
    pub bloom_blocks: Vec<(String, u8)>,
}

/// 图鉴中展示的单个蜂种完整条目。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BeeAtlasEntry {
    /// 蜂种在 `rules.species` 中的下标。
    pub species_index: usize,
    /// 蜂种等位基因 ID。
    pub allele: String,
    /// 适宜温湿度中心窗口（未叠加耐受基因）。
    pub center: Window,
    /// 产物列表。
    pub products: Vec<Product>,
    /// 回退基础蜂种（若有）。
    pub fallback: Option<String>,
    /// 可得到该蜂种的全部杂交路径。
    pub cross_paths: Vec<BeeCrossPath>,
}

fn build_cross_path(rules: &BeeRules, rule_index: usize) -> Option<BeeCrossPath> {
    let rule = rules.mutations.rules.get(rule_index)?;
    let alleles = &rules.schema.loci[rules.mutations.locus].alleles;
    let p0 = alleles.get(rule.parents.0 as usize)?;
    let p1 = alleles.get(rule.parents.1 as usize)?;
    let res = alleles.get(rule.result as usize)?;
    let bloom_blocks = rule
        .conds
        .iter()
        .filter_map(|c| match c {
            Cond::NearBlock { block, radius } => Some((block.clone(), *radius)),
            _ => None,
        })
        .collect();
    Some(BeeCrossPath {
        rule_index,
        parents: rule.parents,
        parent_ids: (p0.id.clone(), p1.id.clone()),
        result: rule.result,
        result_id: res.id.clone(),
        chance: rule.chance,
        conds: rule.conds.clone(),
        bloom_blocks,
    })
}

/// 按目标蜂种 ID 查询可杂交出它的全部亲本路径。
pub fn bee_cross_paths_for(rules: &BeeRules, allele: &str) -> Vec<BeeCrossPath> {
    let Some(target) = rules.schema.allele(rules.mutations.locus, allele) else {
        return Vec::new();
    };
    rules
        .mutations
        .rules
        .iter()
        .enumerate()
        .filter(|(_, rule)| rule.result == target)
        .filter_map(|(i, _)| build_cross_path(rules, i))
        .collect()
}

/// 使用实际 [`MutationRule::missing`](mw_genome::MutationRule::missing) 判定
/// 某条杂交路径在当前场地尚缺哪些条件。
pub fn check_bee_cross_site(
    rules: &BeeRules,
    path: &BeeCrossPath,
    site: &dyn SiteView,
) -> Vec<Missing> {
    rules
        .mutations
        .rules
        .get(path.rule_index)
        .map(|rule| rule.missing(site))
        .unwrap_or_default()
}

/// 按蜂种 ID 查询图鉴条目。
pub fn bee_atlas_entry(rules: &BeeRules, allele: &str) -> Option<BeeAtlasEntry> {
    let (species_index, species) = rules
        .species
        .iter()
        .enumerate()
        .find(|(_, s)| s.allele == allele)?;
    Some(BeeAtlasEntry {
        species_index,
        allele: species.allele.clone(),
        center: species.center,
        products: species.products.clone(),
        fallback: species.fallback.clone(),
        cross_paths: bee_cross_paths_for(rules, &species.allele),
    })
}

/// 按产出物 ID 反查所有可产出该物品的蜂种图鉴条目。
pub fn bee_atlas_by_product(rules: &BeeRules, item: &str) -> Vec<BeeAtlasEntry> {
    rules
        .species
        .iter()
        .filter(|s| s.products.iter().any(|p| p.item == item))
        .filter_map(|s| bee_atlas_entry(rules, &s.allele))
        .collect()
}

/// 列出蜂种规则中的全部图鉴条目。
pub fn bee_atlas_all(rules: &BeeRules) -> Vec<BeeAtlasEntry> {
    rules
        .species
        .iter()
        .filter_map(|s| bee_atlas_entry(rules, &s.allele))
        .collect()
}
