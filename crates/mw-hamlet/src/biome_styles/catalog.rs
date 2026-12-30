//! 群系到村庄风格的映射表与 6 套建筑材质表。

use super::{BiomeStyle, Coord, MaterialTable};
use mw_worldgen::biome::Biome;
use mw_worldgen::climate::ClimateSource;

macro_rules! mat {
    (
        $wall:literal, $roof:literal, $floor:literal, $path:literal, $fence:literal,
        $pillar:literal, $light:literal, $crop:literal, $bell:literal, $well_rim:literal
    ) => {
        MaterialTable {
            wall: $wall,
            roof: $roof,
            floor: $floor,
            path: $path,
            fence: $fence,
            pillar: $pillar,
            light: $light,
            crop: $crop,
            bell: $bell,
            well_rim: $well_rim,
        }
    };
}

impl BiomeStyle {
    /// 全部六套风格，顺序固定。
    pub const ALL: [Self; 6] = [
        Self::Grassland,
        Self::Desert,
        Self::Savanna,
        Self::Taiga,
        Self::Snowfield,
        Self::AutumnGrove,
    ];

    /// 稳定的英文短名。
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Grassland => "grassland",
            Self::Desert => "desert",
            Self::Savanna => "savanna",
            Self::Taiga => "taiga",
            Self::Snowfield => "snowfield",
            Self::AutumnGrove => "autumn_grove",
        }
    }

    /// 中文显示名。
    pub const fn name_zh(self) -> &'static str {
        match self {
            Self::Grassland => "草原",
            Self::Desert => "沙漠",
            Self::Savanna => "稀树草原",
            Self::Taiga => "针叶林",
            Self::Snowfield => "雪原",
            Self::AutumnGrove => "斑叶秋林",
        }
    }

    /// 将 `mw-worldgen` 的生态带确定性映射到六套村庄风格之一。
    pub const fn from_biome(biome: Biome) -> Self {
        match biome {
            Biome::RedSand => Self::Desert,
            Biome::Scrub | Biome::GravelFlat => Self::Savanna,
            Biome::Taiga | Biome::Redwood => Self::Taiga,
            Biome::Tundra | Biome::SnowRidge => Self::Snowfield,
            Biome::GoldenWood | Biome::BirchForest | Biome::Highland | Biome::LavenderHills => {
                Self::AutumnGrove
            }
            Biome::Meadow
            | Biome::Riverbank
            | Biome::Wetland
            | Biome::SteamForest
            | Biome::FlowerPlain
            | Biome::Rainforest
            | Biome::Grove => Self::Grassland,
        }
    }

    /// 从气候来源在指定坐标处查询生态并映射为村庄风格。
    pub fn from_climate(climate: &dyn ClimateSource, seed: i64, x: Coord, z: Coord) -> Self {
        Self::from_biome(climate.biome(seed, x, z))
    }

    /// 返回该风格对应的建筑材质表。
    pub const fn materials(self) -> MaterialTable {
        match self {
            Self::Grassland => mat!(
                "base:planks",
                "base:cobble",
                "base:planks",
                "base:dirt",
                "base:oak_fence",
                "base:log",
                "base:lantern",
                "base:wheat",
                "base:bronze_bell",
                "base:cobble"
            ),
            Self::Desert => mat!(
                "base:sandstone",
                "base:smooth_sandstone",
                "base:cut_sandstone",
                "base:sand",
                "base:sandstone_wall",
                "base:cut_sandstone",
                "base:torch",
                "base:melon",
                "base:bronze_bell",
                "base:sandstone"
            ),
            Self::Savanna => mat!(
                "base:acacia_planks",
                "base:terracotta",
                "base:acacia_planks",
                "base:coarse_dirt",
                "base:acacia_fence",
                "base:acacia_log",
                "base:lantern",
                "base:grain",
                "base:bronze_bell",
                "base:terracotta"
            ),
            Self::Taiga => mat!(
                "base:spruce_planks",
                "base:spruce_log",
                "base:cobble",
                "base:podzol",
                "base:spruce_fence",
                "base:spruce_log",
                "base:campfire_lantern",
                "base:tuber",
                "base:bronze_bell",
                "base:cobble"
            ),
            Self::Snowfield => mat!(
                "base:spruce_planks",
                "base:snow_brick",
                "base:stone_brick",
                "base:packed_snow",
                "base:spruce_fence",
                "base:stripped_spruce_log",
                "base:frost_lantern",
                "base:beet",
                "base:bronze_bell",
                "base:stone_brick"
            ),
            Self::AutumnGrove => mat!(
                "base:maple_planks",
                "base:slate_shingle",
                "base:birch_planks",
                "base:leaf_litter",
                "base:maple_fence",
                "base:birch_log",
                "base:amber_lantern",
                "base:gourd",
                "base:bronze_bell",
                "base:slate_shingle"
            ),
        }
    }
}
