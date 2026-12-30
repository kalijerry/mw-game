//! 17 个新增地表生物群系目录与静态属性表。
//!
//! 确定性气候分类与远景/水色采样见 [`crate::surface_v2::catalog_sample`]。

use crate::biome::Biome;
use crate::surface_v2::rules::PetalKind;
use mw_world::Precipitation;

pub use crate::surface_v2::catalog_sample::{
    chunk_surface_biomes_v2, chunk_water_tones_v2, sample_surface_biome, surface_vista_sample,
};

/// 新增地表生物群系（与 `v1` 的 18 个 [`Biome`] 并存，不修改旧版枚举与表）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SurfaceBiome {
    /// 浅海。
    ShallowOcean,
    /// 深海。
    DeepOcean,
    /// 暖海珊瑚礁（活/死珊瑚块、珊瑚扇与发光海泡芽）。
    WarmCoralSea,
    /// 冰海与冰山。
    FrozenOcean,
    /// 沙滩。
    Beach,
    /// 石岸。
    StoneShore,
    /// 热带沙漠（沙丘与仙人掌花）。
    Desert,
    /// 稀树草原。
    Savanna,
    /// 热带丛林。
    Jungle,
    /// 竹林。
    BambooJungle,
    /// 沼泽。
    Swamp,
    /// 红树林沼泽（泥泞气根、睡莲与萤火灌木）。
    MangroveSwamp,
    /// 恶地陶瓦台地。
    Badlands,
    /// 樱紫花林（飘瓣粒子）。
    BlossomGrove,
    /// 蘑菇菌岛（天然禁刷敌怪、巨菇）。
    MushroomIsland,
    /// 苍白林地（苍白橡树、垂苔、昼夜眼花、苍林树心）。
    PaleWoodland,
    /// 斑叶秋林（红/橙/黄三色落叶杨树、弹跳木耳、红灌木）。
    AutumnWoodland,
}

impl SurfaceBiome {
    /// 全部 17 个新增地表群系。
    pub const ALL: [SurfaceBiome; 17] = {
        use SurfaceBiome::*;
        [
            ShallowOcean,
            DeepOcean,
            WarmCoralSea,
            FrozenOcean,
            Beach,
            StoneShore,
            Desert,
            Savanna,
            Jungle,
            BambooJungle,
            Swamp,
            MangroveSwamp,
            Badlands,
            BlossomGrove,
            MushroomIsland,
            PaleWoodland,
            AutumnWoodland,
        ]
    };

    /// 稳定的蛇形英文标识符（可用于调试探针、语言键与远景索引）。
    pub const fn id(self) -> &'static str {
        use SurfaceBiome::*;
        match self {
            ShallowOcean => "shallow_ocean",
            DeepOcean => "deep_ocean",
            WarmCoralSea => "warm_coral_sea",
            FrozenOcean => "frozen_ocean",
            Beach => "beach",
            StoneShore => "stone_shore",
            Desert => "desert",
            Savanna => "savanna",
            Jungle => "jungle",
            BambooJungle => "bamboo_jungle",
            Swamp => "swamp",
            MangroveSwamp => "mangrove_swamp",
            Badlands => "badlands",
            BlossomGrove => "blossom_grove",
            MushroomIsland => "mushroom_island",
            PaleWoodland => "pale_woodland",
            AutumnWoodland => "autumn_woodland",
        }
    }

    /// 游戏内中文显示名。
    pub const fn name_zh(self) -> &'static str {
        use SurfaceBiome::*;
        match self {
            ShallowOcean => "浅海",
            DeepOcean => "深海",
            WarmCoralSea => "暖海珊瑚礁",
            FrozenOcean => "冰海",
            Beach => "沙滩",
            StoneShore => "石岸",
            Desert => "热带沙漠",
            Savanna => "稀树草原",
            Jungle => "热带丛林",
            BambooJungle => "竹林",
            Swamp => "沼泽",
            MangroveSwamp => "红树林沼泽",
            Badlands => "恶地陶瓦台地",
            BlossomGrove => "樱紫花林",
            MushroomIsland => "蘑菇菌岛",
            PaleWoodland => "苍白林地",
            AutumnWoodland => "斑叶秋林",
        }
    }

    /// 对应回旧版 [`Biome`]，供兼容性查询复用。
    pub const fn fallback_v1(self) -> Biome {
        use SurfaceBiome::*;
        match self {
            ShallowOcean | DeepOcean | Beach => Biome::Riverbank,
            WarmCoralSea => Biome::FlowerPlain,
            FrozenOcean => Biome::Tundra,
            StoneShore => Biome::GravelFlat,
            Desert | Badlands => Biome::RedSand,
            Savanna => Biome::Scrub,
            Jungle | BambooJungle => Biome::Rainforest,
            Swamp | MangroveSwamp => Biome::Wetland,
            BlossomGrove | MushroomIsland => Biome::LavenderHills,
            PaleWoodland => Biome::SnowRidge,
            AutumnWoodland => Biome::GoldenWood,
        }
    }

    /// 水色下标：0 原色，1 热带青绿，2 沼泽浑绿，3 寒带深蓝。
    pub const fn water_tone(self) -> u8 {
        use SurfaceBiome::*;
        match self {
            WarmCoralSea | Jungle | BambooJungle | BlossomGrove => 1,
            Swamp | MangroveSwamp => 2,
            FrozenOcean | DeepOcean | PaleWoodland => 3,
            _ => 0,
        }
    }

    /// 该群系的基础降水类型（不含高海拔降雪）。
    pub const fn precipitation(self) -> Precipitation {
        match self {
            SurfaceBiome::FrozenOcean => Precipitation::Snow,
            SurfaceBiome::Desert | SurfaceBiome::Badlands => Precipitation::None,
            _ => Precipitation::Rain,
        }
    }

    /// 是否允许自然刷出敌怪（蘑菇菌岛天然禁刷）。
    pub const fn allows_hostile_spawn(self) -> bool {
        !matches!(self, SurfaceBiome::MushroomIsland)
    }

    /// 远景与植被色相基准 RGB，供客户端流式渲染与远景对齐使用。
    pub const fn canopy_tint(self) -> [u8; 3] {
        use SurfaceBiome::*;
        match self {
            ShallowOcean => [72, 134, 168],
            DeepOcean => [38, 76, 128],
            WarmCoralSea => [54, 178, 172],
            FrozenOcean => [174, 212, 232],
            Beach => [222, 206, 152],
            StoneShore => [138, 142, 146],
            Desert => [216, 192, 126],
            Savanna => [164, 168, 86],
            Jungle => [58, 142, 54],
            BambooJungle => [98, 162, 68],
            Swamp => [82, 108, 72],
            MangroveSwamp => [74, 114, 78],
            Badlands => [186, 104, 68],
            BlossomGrove => [232, 164, 198],
            MushroomIsland => [146, 118, 154],
            PaleWoodland => [178, 182, 176],
            AutumnWoodland => [206, 118, 52],
        }
    }

    /// 飘落花瓣或树叶/萤火粒子种类。
    pub const fn petal_particle(self) -> Option<PetalKind> {
        match self {
            SurfaceBiome::BlossomGrove => Some(PetalKind::BlossomPetal),
            SurfaceBiome::AutumnWoodland => Some(PetalKind::AutumnLeaf),
            SurfaceBiome::PaleWoodland => Some(PetalKind::PaleLeaf),
            SurfaceBiome::MangroveSwamp | SurfaceBiome::Swamp => Some(PetalKind::FireflyMote),
            _ => None,
        }
    }

    /// 是否属于海洋群系。
    pub const fn is_ocean(self) -> bool {
        use SurfaceBiome::*;
        matches!(self, ShallowOcean | DeepOcean | WarmCoralSea | FrozenOcean)
    }

    /// 是否属于岸线群系。
    pub const fn is_shore(self) -> bool {
        matches!(self, SurfaceBiome::Beach | SurfaceBiome::StoneShore)
    }

    /// 是否属于湿地/沼泽群系。
    pub const fn is_wetland(self) -> bool {
        matches!(self, SurfaceBiome::Swamp | SurfaceBiome::MangroveSwamp)
    }
}
