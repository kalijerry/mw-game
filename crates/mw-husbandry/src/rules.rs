//! 蜂种规则、产物定义与蜂个体基因属性求值。

use mw_genome::{Fallbacks, Genome, MutationTable, Schema, Window};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

/// 单个蜂种产物的配置。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Product {
    /// 产物物品 ID。
    pub item: String,
    /// 每周期千分件基础速率。
    pub rate_milli: u32,
    /// 单周期产出数量上限；`None` 表示不限上限。
    pub cap_items: Option<u32>,
    /// 若属于金属产物，记录用于能耗预算校验的金属标识。
    pub metal: Option<String>,
}

/// 单个蜂种的基础定义。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BeeSpecies {
    /// 蜂种等位基因 ID。
    pub allele: String,
    /// 适宜温湿度中心窗口（未叠加耐受基因）。
    pub center: Window,
    /// 产物列表。
    pub products: Vec<Product>,
    /// 缺失时回退到的基础蜂种等位基因 ID（若有）。
    pub fallback: Option<String>,
}

/// 完整蜂种规则集合（基因表、突变表、物种列表与周期时长）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BeeRules {
    /// 蜂的基因表。
    pub schema: Schema,
    /// 蜂种突变表。
    pub mutations: MutationTable,
    /// 按基因表 `species` 位点等位基因顺序排列的蜂种列表。
    pub species: Vec<BeeSpecies>,
    /// 单个工作周期时长（毫秒）。
    pub cycle_ms: u32,
    pub(crate) values: BTreeMap<String, Vec<u32>>,
}

/// 蜂个体基因组表达出的运行属性快照。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeeStats {
    /// 表达出的蜂种在 [`BeeRules::species`] 中的下标。
    pub species: usize,
    /// 表达出的工效百分比。
    pub work_percent: u32,
    /// 基础寿命周期数（未计入寿命模块）。
    pub life_cycles: u32,
    /// 换代时产出的雄蜂数量。
    pub drones: u32,
    /// 叠加耐受基因后的适宜温湿度窗口。
    pub window: Window,
}

#[derive(Deserialize)]
struct Input {
    schema: serde_json::Value,
    mutations: serde_json::Value,
    values: BTreeMap<String, Vec<u32>>,
    species: Vec<InputSpecies>,
    cycle_ms: Option<u32>,
}

#[derive(Deserialize)]
struct InputSpecies {
    allele: String,
    temp: u8,
    humid: u8,
    products: Vec<Product>,
    fallback: Option<String>,
}

impl BeeRules {
    /// 从 JSON 字符串解析并校验蜂种规则。
    pub fn from_json(s: &str) -> Result<Self, String> {
        let data: Input = serde_json::from_str(s).map_err(|e| e.to_string())?;
        let schema = Schema::from_json(&data.schema.to_string())?;
        let mutations = MutationTable::from_json(&schema, &data.mutations.to_string())?;
        let locus = schema.locus("species").ok_or("missing species")?;
        let cycle_ms = data.cycle_ms.unwrap_or(20_000);
        if schema.kind != "bee" || mutations.locus != locus || cycle_ms == 0 {
            return Err("invalid bee schema, mutation locus or cycle".into());
        }
        for (id, min, max) in [
            ("work", 1, u32::MAX - 120),
            ("life", 1, u32::MAX / 2),
            ("fecundity", 1, 3),
            ("temp_tol", 0, 2),
            ("humid_tol", 0, 2),
        ] {
            let i = schema
                .locus(id)
                .ok_or_else(|| format!("missing locus {id}"))?;
            if !data.values.get(id).is_some_and(|v| {
                v.len() == schema.loci[i].alleles.len() && v.iter().all(|n| (min..=max).contains(n))
            }) {
                return Err(format!("invalid values for {id}"));
            }
        }
        let mut by_id = BTreeMap::new();
        for row in data.species {
            let id = row.allele;
            if by_id.contains_key(&id)
                || schema.allele(locus, &id).is_none()
                || row.temp > 4
                || row.humid > 2
            {
                return Err(format!("invalid species {id}"));
            }
            let mut items = BTreeSet::new();
            let mut metals = 0;
            for p in &row.products {
                if p.item.is_empty()
                    || !items.insert(&p.item)
                    || p.rate_milli == 0
                    || p.cap_items == Some(0)
                {
                    return Err(format!("invalid product {id}/{}", p.item));
                }
                if p.metal.is_some() {
                    metals += 1;
                    if p.cap_items != Some(1) || metals > 1 {
                        return Err(format!("invalid metal cap for {id}"));
                    }
                }
            }
            let center = Window {
                temp: row.temp,
                humid: row.humid,
                temp_tol: 0,
                humid_tol: 0,
            };
            by_id.insert(
                id.clone(),
                BeeSpecies {
                    allele: id,
                    center,
                    products: row.products,
                    fallback: row.fallback,
                },
            );
        }
        for row in by_id.values() {
            if let Some(id) = &row.fallback {
                if by_id.get(id).is_none_or(|base| base.fallback.is_some()) {
                    return Err(format!("{} needs a base fallback, got {id}", row.allele));
                }
            }
        }
        let species = schema.loci[locus]
            .alleles
            .iter()
            .map(|a| {
                by_id
                    .remove(&a.id)
                    .ok_or_else(|| format!("missing species {}", a.id))
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            schema,
            mutations,
            species,
            cycle_ms,
            values: data.values,
        })
    }

    /// 根据蜂个体基因组计算表达出的蜂种与运行属性。
    pub fn stats(&self, g: &Genome) -> BeeStats {
        let expressed = |id| g.expressed(&self.schema, self.schema.locus(id).unwrap()) as usize;
        let value = |id| self.values[id][expressed(id)];
        let species = expressed("species");
        let window = Window {
            temp_tol: value("temp_tol") as u8,
            humid_tol: value("humid_tol") as u8,
            ..self.species[species].center
        };
        BeeStats {
            species,
            window,
            work_percent: value("work"),
            life_cycles: value("life"),
            drones: value("fecundity"),
        }
    }

    /// 构造全部带 `fallback` 蜂种组成的等位基因回退映射。
    pub fn fallbacks(&self) -> Fallbacks {
        Fallbacks(
            self.species
                .iter()
                .filter_map(|s| Some((s.allele.clone(), s.fallback.clone()?)))
                .collect(),
        )
    }
}
