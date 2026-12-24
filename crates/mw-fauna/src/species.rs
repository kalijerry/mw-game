//! 各种野生动物的固定数据。编号沿用内容表里的 `base:fauna_*`。

use mw_worldgen::biome::Biome;

/// 一种野生动物。长度单位毫米。
#[derive(Debug)]
pub struct Animal {
    /// 生物种类名称。
    pub kind: &'static str,
    /// 显示名的语言键。
    pub label_key: &'static str,
    /// 半身宽。
    pub half_width_mm: i32,
    /// 身高。
    pub height_mm: i32,
    /// 平时步速，毫米每秒。
    pub speed_mm_s: i32,
    /// 打倒掉的生肉数。
    pub meat: u32,
    /// 生肉之外的掉落：物品键和数量。
    pub extras: &'static [(&'static str, u32)],
    /// 人走到这么近就跑开；`None` 是不怕人。
    pub shy_mm: Option<i64>,
    /// 一群几只。
    pub herd: usize,
    /// 出没的生态。
    pub habitats: &'static [Biome],
}

/// 雪原驼鹿：寒带成群，见人靠近就走开。
pub const ELK: Animal = Animal {
    kind: "base:fauna_snow_elk",
    label_key: "play.fauna.snow_elk",
    half_width_mm: 450,
    height_mm: 1_650,
    speed_mm_s: 1_000,
    meat: 3,
    extras: &[("antler", 1), ("hide", 1)],
    shy_mm: Some(5_000),
    herd: 3,
    habitats: &[Biome::Tundra, Biome::Taiga, Biome::SnowRidge],
};

/// 野兔：开阔地上又小又快，很怕人。
pub const HARE: Animal = Animal {
    kind: "base:fauna_hare",
    label_key: "play.fauna.hare",
    half_width_mm: 220,
    height_mm: 850,
    speed_mm_s: 1_400,
    meat: 1,
    extras: &[("hide", 1), ("bone", 1)],
    shy_mm: Some(7_000),
    herd: 2,
    habitats: &[
        Biome::RedSand,
        Biome::Scrub,
        Biome::GravelFlat,
        Biome::Meadow,
        Biome::FlowerPlain,
        Biome::LavenderHills,
    ],
};

/// 野猪：林子里的敦实货，不怕人，肉多。
pub const BOAR: Animal = Animal {
    kind: "base:fauna_boar",
    label_key: "play.fauna.boar",
    half_width_mm: 400,
    height_mm: 900,
    speed_mm_s: 850,
    meat: 3,
    extras: &[("hide", 1), ("fat", 1)],
    shy_mm: None,
    herd: 2,
    habitats: &[
        Biome::Highland,
        Biome::Redwood,
        Biome::Grove,
        Biome::BirchForest,
        Biome::GoldenWood,
    ],
};

/// 泽鼠：水边和湿热地方的圆胖动物，慢吞吞的。
pub const CAVY: Animal = Animal {
    kind: "base:fauna_marsh_cavy",
    label_key: "play.fauna.marsh_cavy",
    half_width_mm: 300,
    height_mm: 800,
    speed_mm_s: 700,
    meat: 2,
    extras: &[("hide", 1)],
    shy_mm: None,
    herd: 3,
    habitats: &[
        Biome::Riverbank,
        Biome::Wetland,
        Biome::Rainforest,
        Biome::SteamForest,
    ],
};

/// 全部野生动物。
pub const ANIMALS: [&Animal; 4] = [&ELK, &HARE, &BOAR, &CAVY];

/// 按生物种类名称查；不是野生动物返回 `None`。
pub fn animal(kind: &str) -> Option<&'static Animal> {
    ANIMALS.into_iter().find(|a| a.kind == kind)
}
