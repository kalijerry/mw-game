//! 物种表：从 `data/*.json` 读出，一种动物一条记录。造型脚本读的是同一批文件。

use mw_worldgen::biome::Biome;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

/// 按类分的数据文件。同类的新动物只改对应文件。
const FILES: [(&str, &str); 5] = [
    ("hoofed", include_str!("../data/hoofed.json")),
    ("predators", include_str!("../data/predators.json")),
    ("small_beasts", include_str!("../data/small_beasts.json")),
    ("ground_birds", include_str!("../data/ground_birds.json")),
    ("shore_small", include_str!("../data/shore_small.json")),
];

/// 一种野生动物。长度单位毫米。
#[derive(Debug)]
pub struct Animal {
    /// 生物种类名称，`base:fauna_` 加记录里的 `key`。
    pub kind: String,
    /// 显示名的语言键。
    pub label_key: String,
    /// 半身宽。
    pub half_width_mm: i32,
    /// 身高。
    pub height_mm: i32,
    /// 平时步速，毫米每秒。
    pub speed_mm_s: i32,
    /// 打倒掉的生肉数。
    pub meat: u32,
    /// 生肉之外的掉落：物品键和数量。
    pub extras: Vec<(String, u32)>,
    /// 人走到这么近就跑开；`None` 是不怕人。
    pub shy_mm: Option<i64>,
    /// 一群几只。
    pub herd: usize,
    /// 出没的生态。
    pub habitats: Vec<Biome>,
    /// 出现权重：同一生态里按它的比例挑种类。
    pub weight: u32,
    /// 类群：记录所在数据文件的名字（`hoofed`、`ground_birds` 等）。
    pub group: &'static str,
    /// 中文显示名（取自数据记录，只读）。
    pub zh: String,
    /// 英文显示名（取自数据记录，只读）。
    pub en: String,
    /// 六个配色槽位名（对应资源包动物色板，只读）。
    pub colors: Vec<String>,
}

/// 文件里的一条记录；造型细节由生成脚本读，这里只保留规则与召唤卵需要的字段。
#[derive(Deserialize)]
struct Record {
    key: String,
    #[serde(default)]
    zh: String,
    #[serde(default)]
    en: String,
    #[serde(default)]
    colors: Vec<String>,
    half_width_mm: i32,
    height_mm: i32,
    speed_mm_s: i32,
    meat: u32,
    drops: BTreeMap<String, u32>,
    shy_mm: Option<i64>,
    herd: usize,
    biomes: Vec<String>,
    #[serde(default = "common")]
    weight: u32,
}

/// 不写 `weight` 的记录按常见动物算；猛兽写 1，约为四分之一。
fn common() -> u32 {
    4
}

impl Animal {
    fn from_record(r: Record, group: &'static str) -> Result<Self, String> {
        let habitats = r
            .biomes
            .iter()
            .map(|name| {
                Biome::ALL
                    .into_iter()
                    .find(|b| format!("{b:?}") == *name)
                    .ok_or_else(|| format!("{}：没有生态 {name}", r.key))
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            kind: format!("base:fauna_{}", r.key),
            label_key: format!("play.fauna.{}", r.key),
            half_width_mm: r.half_width_mm,
            height_mm: r.height_mm,
            speed_mm_s: r.speed_mm_s,
            meat: r.meat,
            extras: r.drops.into_iter().collect(),
            shy_mm: r.shy_mm,
            herd: r.herd,
            habitats,
            weight: r.weight,
            group,
            zh: r.zh,
            en: r.en,
            colors: r.colors,
        })
    }
}

fn parse(name: &'static str, json: &str) -> Result<Vec<Animal>, String> {
    let records: Vec<Record> =
        serde_json::from_str(json).map_err(|e| format!("data/{name}.json：{e}"))?;
    records
        .into_iter()
        .map(|r| Animal::from_record(r, name))
        .collect()
}

/// 随程序编进来的数据，读不出来是打包错误；`data_files_parse` 测试先拦住。
static TABLE: LazyLock<Vec<Animal>> = LazyLock::new(|| {
    FILES
        .iter()
        .flat_map(|(name, json)| parse(name, json).unwrap_or_else(|e| panic!("{e}")))
        .collect()
});

/// 全部野生动物，顺序就是文件顺序。
pub fn animals() -> &'static [Animal] {
    &TABLE
}

/// 按生物种类名称查；不是野生动物返回 `None`。
pub fn animal(kind: &str) -> Option<&'static Animal> {
    static BY_KIND: LazyLock<HashMap<&'static str, &'static Animal>> = LazyLock::new(|| {
        // 倒着收，同名时留下先登记的。
        let all = animals().iter().rev();
        all.map(|a| (a.kind.as_str(), a)).collect()
    });
    BY_KIND.get(kind).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_files_parse() {
        for (name, json) in FILES {
            parse(name, json).unwrap();
        }
        let mut kinds: Vec<&str> = animals().iter().map(|a| a.kind.as_str()).collect();
        kinds.sort_unstable();
        kinds.dedup();
        assert_eq!(kinds.len(), animals().len(), "种类重名");
        for a in animals() {
            assert!(a.half_width_mm > 0 && a.height_mm > 0 && a.speed_mm_s > 0);
            assert!(
                a.herd > 0 && a.weight > 0 && !a.habitats.is_empty(),
                "{}",
                a.kind
            );
        }
    }
}
