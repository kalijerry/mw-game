//! 多群系村庄建筑风格目录与 13 种工位方块枚举。
//! 本模块只定义纯数据与确定性映射，不依赖区块、方块注册表或渲染后端。

use crate::resident::Profession;
use serde::{Deserialize, Serialize};

/// 六套群系特色村庄建筑风格。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VillageStyle {
    /// 草原风格。
    Meadow,
    /// 沙漠风格。
    Desert,
    /// 稀树草原风格。
    Savanna,
    /// 针叶林风格。
    Taiga,
    /// 雪原风格。
    Snowfield,
    /// 斑叶秋林风格。
    AutumnGrove,
}

/// 村庄功能建筑类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildingKind {
    /// 民居（放置床铺）。
    Dwelling,
    /// 农田（作物与堆肥桶）。
    Farmland,
    /// 铁匠铺（炼矿炉/锻造台/砂轮）。
    Smithy,
    /// 图书馆（书架与讲台）。
    Library,
    /// 牲畜栏（围栏与草料槽）。
    LivestockPen,
    /// 中心铜钟广场（聚会点）。
    BellPlaza,
}

impl BuildingKind {
    /// 全部六类村庄功能建筑。
    pub const ALL: [Self; 6] = [
        Self::Dwelling,
        Self::Farmland,
        Self::Smithy,
        Self::Library,
        Self::LivestockPen,
        Self::BellPlaza,
    ];
}

/// 一套村庄风格使用的建材键名集合。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StylePalette {
    /// 墙体方块键。
    pub wall: &'static str,
    /// 屋顶方块键。
    pub roof: &'static str,
    /// 地板方块键。
    pub floor: &'static str,
    /// 道路方块键。
    pub path: &'static str,
    /// 围栏方块键。
    pub fence: &'static str,
    /// 立柱方块键。
    pub pillar: &'static str,
    /// 照明方块键。
    pub light: &'static str,
    /// 特色农作物键。
    pub crop: &'static str,
}

macro_rules! pal {
    ($w:literal, $r:literal, $f:literal, $p:literal, $fn:literal, $pi:literal, $l:literal, $c:literal) => {
        StylePalette {
            wall: $w,
            roof: $r,
            floor: $f,
            path: $p,
            fence: $fn,
            pillar: $pi,
            light: $l,
            crop: $c,
        }
    };
}

impl VillageStyle {
    /// 全部六套群系村庄风格，顺序固定。
    pub const ALL: [Self; 6] = [
        Self::Meadow,
        Self::Desert,
        Self::Savanna,
        Self::Taiga,
        Self::Snowfield,
        Self::AutumnGrove,
    ];

    /// 稳定标识符。
    pub const fn id(self) -> &'static str {
        match self {
            Self::Meadow => "meadow",
            Self::Desert => "desert",
            Self::Savanna => "savanna",
            Self::Taiga => "taiga",
            Self::Snowfield => "snowfield",
            Self::AutumnGrove => "autumn_grove",
        }
    }

    /// 本地化键名。
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Meadow => "village.style.meadow",
            Self::Desert => "village.style.desert",
            Self::Savanna => "village.style.savanna",
            Self::Taiga => "village.style.taiga",
            Self::Snowfield => "village.style.snowfield",
            Self::AutumnGrove => "village.style.autumn_grove",
        }
    }

    /// 根据群系标识映射到对应村庄风格；未匹配时回退到草原风格。
    pub fn from_biome(biome: &str) -> Self {
        match biome {
            "desert" | "badlands" | "arid_steppe" => Self::Desert,
            "savanna" | "dry_grassland" => Self::Savanna,
            "taiga" | "pine_forest" | "boreal" => Self::Taiga,
            "snowfield" | "tundra" | "frozen_plains" | "glacier" => Self::Snowfield,
            "autumn_grove" | "mottled_autumn" | "birch_autumn" => Self::AutumnGrove,
            _ => Self::Meadow,
        }
    }

    /// 返回该风格的建材配色板。
    pub const fn palette(self) -> StylePalette {
        match self {
            Self::Meadow => pal!(
                "oak_planks",
                "cobblestone",
                "oak_planks",
                "packed_dirt_path",
                "oak_fence",
                "oak_log",
                "lantern",
                "wheat"
            ),
            Self::Desert => pal!(
                "sandstone",
                "smooth_sandstone",
                "cut_sandstone",
                "sand_path",
                "sandstone_wall",
                "cut_sandstone",
                "torch",
                "melon"
            ),
            Self::Savanna => pal!(
                "acacia_planks",
                "terracotta",
                "acacia_planks",
                "coarse_dirt_path",
                "acacia_fence",
                "acacia_log",
                "lantern",
                "grain"
            ),
            Self::Taiga => pal!(
                "spruce_planks",
                "spruce_log",
                "cobblestone",
                "podzol_path",
                "spruce_fence",
                "spruce_log",
                "campfire_lantern",
                "tuber"
            ),
            Self::Snowfield => pal!(
                "spruce_planks",
                "snow_brick",
                "stone_brick",
                "packed_snow_path",
                "spruce_fence",
                "stripped_spruce_log",
                "frost_lantern",
                "beet"
            ),
            Self::AutumnGrove => pal!(
                "maple_planks",
                "slate_shingle",
                "birch_planks",
                "leaf_litter_path",
                "maple_fence",
                "birch_log",
                "amber_lantern",
                "gourd"
            ),
        }
    }

    /// 返回该风格标配的功能建筑清单。
    pub const fn buildings(self) -> &'static [BuildingKind] {
        &BuildingKind::ALL
    }
}

/// 与 13 种村民行当一一对应的工位方块枚举。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkstationKind {
    /// 堆肥桶 -> 农夫。
    Composter,
    /// 切石机 -> 石匠。
    Stonecutter,
    /// 锻造台 -> 工具匠。
    SmithingTable,
    /// 木桶 -> 渔夫。
    Barrel,
    /// 织布机 -> 牧羊人。
    Loom,
    /// 制箭台 -> 制箭师。
    FletchingTable,
    /// 讲台 -> 图书管理员。
    Lectern,
    /// 制图台 -> 制图师。
    CartographyTable,
    /// 酿造台 -> 牧师。
    BrewingStand,
    /// 炼矿炉 -> 护甲匠。
    BlastFurnace,
    /// 砂轮（解刻台） -> 武器匠。
    Grindstone,
    /// 烤食炉 -> 屠夫。
    Smoker,
    /// 炼药锅 -> 皮匠。
    Cauldron,
}

const WS_IDS: [&str; 13] = [
    "composter",
    "stonecutter",
    "smithing_table",
    "barrel",
    "loom",
    "fletching_table",
    "lectern",
    "cartography_table",
    "brewing_stand",
    "blast_furnace",
    "grindstone",
    "smoker",
    "cauldron",
];

impl WorkstationKind {
    /// 全部 13 种工位方块，与 [`Profession::ALL`] 顺序一致。
    pub const ALL: [Self; 13] = [
        Self::Composter,
        Self::Stonecutter,
        Self::SmithingTable,
        Self::Barrel,
        Self::Loom,
        Self::FletchingTable,
        Self::Lectern,
        Self::CartographyTable,
        Self::BrewingStand,
        Self::BlastFurnace,
        Self::Grindstone,
        Self::Smoker,
        Self::Cauldron,
    ];

    /// 返回该工位对应的村民行当。
    pub const fn profession(self) -> Profession {
        Profession::ALL[self as usize]
    }

    /// 返回工位方块稳定键名。
    pub const fn block_id(self) -> &'static str {
        WS_IDS[self as usize]
    }

    /// 返回某个行当对应的工位方块。
    pub fn for_profession(profession: Profession) -> Self {
        let idx = Profession::ALL
            .iter()
            .position(|&p| p == profession)
            .unwrap_or(0);
        Self::ALL[idx]
    }

    /// 根据方块键名解析工位类型。
    pub fn from_block_id(id: &str) -> Option<Self> {
        let key = if id == "decarver" { "grindstone" } else { id };
        WS_IDS.iter().position(|&k| k == key).map(|i| Self::ALL[i])
    }
}
