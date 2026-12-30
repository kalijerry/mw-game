//! 作物定义表、JSON 装载、气候查询与温带覆盖校验。

use mw_genome::{AlleleDef, Climate, LocusDef, MutationTable, Schema, Window};
use serde::Deserialize;
use std::collections::BTreeSet;

/// 单个作物品种的静态规则定义。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct CropDef {
    /// 作物唯一标识。
    pub id: String,
    /// 作物适宜温湿度窗口（未叠加抗性基因）。
    #[serde(flatten)]
    pub window: Window,
    /// 从播种到成熟的总生长阶段数。
    pub stages: u8,
    /// 基础单阶段时长（毫秒）。
    pub stage_ms: u32,
    /// 每次收获的基础产出率（千分比）。
    pub rate_milli: u32,
    /// 收获产出的物品标识。
    pub produce: String,
    /// 必需的基质方块标识（若有）。
    pub substrate: Option<String>,
    /// 单次收获的件数上限（若有）。
    pub cap_items: Option<u32>,
}

/// 已校验的作物定义表及其物种基因模式与突变规则表。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CropTable {
    /// 按下标存放的全部作物定义（1–256 种）。
    pub defs: Vec<CropDef>,
    /// 单基因位（`species`）的作物基因模式。
    pub schema: Schema,
    /// 与 `schema` 绑定的作物杂交突变表。
    pub mutations: MutationTable,
}

#[derive(Deserialize)]
struct Input {
    crops: Vec<CropDef>,
    #[serde(default)]
    mutations: Vec<serde_json::Value>,
}

impl CropTable {
    /// 从 JSON 文本解析并校验作物定义与突变规则；品种数须在 1–256 之间且字段合法不重复。
    pub fn from_json(s: &str) -> Result<Self, String> {
        let data: Input = serde_json::from_str(s).map_err(|e| e.to_string())?;
        if !(1..=256).contains(&data.crops.len()) {
            return Err("a crop locus needs 1..=256 cultivars".into());
        }
        let mut ids = BTreeSet::new();
        let mut alleles = Vec::new();
        for crop in &data.crops {
            let w = crop.window;
            if !ids.insert(&crop.id)
                || crop.id.is_empty()
                || crop.produce.is_empty()
                || w.temp > 4
                || w.humid > 2
                || w.temp_tol > 4
                || w.humid_tol > 2
                || crop.stages == 0
                || crop.stage_ms == 0
                || crop.rate_milli > u32::MAX / 64
                || crop.substrate.as_deref() == Some("")
                || crop.cap_items.is_some_and(|v| v > u32::MAX / 64)
            {
                return Err(format!("invalid or duplicate crop '{}'", crop.id));
            }
            alleles.push(AlleleDef {
                id: crop.id.clone(),
                dominant: true,
            });
        }
        let schema = Schema {
            kind: "crop".into(),
            loci: vec![LocusDef {
                id: "species".into(),
                ordered: false,
                alleles,
            }],
        };
        let json = serde_json::json!({"locus":"species","rules":data.mutations});
        let mutations = MutationTable::from_json(&schema, &json.to_string())?;
        Ok(Self {
            defs: data.crops,
            schema,
            mutations,
        })
    }

    /// 按作物标识查找其在表中的下标。
    pub fn index(&self, id: &str) -> Option<u16> {
        self.schema.allele(0, id)
    }
    /// 返回所有基础气候窗口能容纳 `c` 的作物下标列表。
    pub fn for_climate(&self, c: Climate) -> Vec<u16> {
        self.defs
            .iter()
            .enumerate()
            .filter(|(_, d)| d.window.check(c).is_ok())
            .map(|(i, _)| i as u16)
            .collect()
    }
    /// 检查 0–4 五个温度带各自至少有 `min` 种作物可生长；不足时返回 `(温度带, 实际数量)` 列表。
    pub fn band_coverage(&self, min: u32) -> Result<(), Vec<(u8, u32)>> {
        let mut gaps = Vec::new();
        for temp in 0..=4 {
            let count = self
                .defs
                .iter()
                .filter(|d| d.window.temp.abs_diff(temp) <= d.window.temp_tol)
                .count() as u32;
            if count < min {
                gaps.push((temp, count));
            }
        }
        if gaps.is_empty() {
            Ok(())
        } else {
            Err(gaps)
        }
    }
}
