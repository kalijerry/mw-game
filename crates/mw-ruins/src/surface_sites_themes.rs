//! 地表与海洋探索结构的群系过滤与废弃露营地材质主题。

use crate::surface_sites::SurfaceStructureKind;
use mw_worldgen::climate::Biome;

/// 废弃露营地随群系匹配的材质主题。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CampTheme {
    /// 草原、花原、灌丛、林地与砾滩主题。
    Steppe,
    /// 高地、白桦林、熏衣草丘陵与河岸主题。
    Forest,
    /// 针叶林、红杉与冻原主题。
    Boreal,
    /// 金黄林主题。
    Autumn,
}

/// 露营地核心构件的基础材质标识（均为纯底座通用 ID）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CampPalette {
    /// 所属露营地主题。
    pub theme: CampTheme,
    /// 营火方块 ID。
    pub hearth: &'static str,
    /// 座椅原木方块 ID。
    pub seat: &'static str,
    /// 铺席方块 ID。
    pub bedding: &'static str,
    /// 地表铺垫方块 ID。
    pub ground_patch: &'static str,
}

impl CampTheme {
    /// 根据群系返回匹配的露营地主题；不适宜生成营地的群系返回 `None`。
    pub const fn for_biome(biome: Biome) -> Option<Self> {
        use Biome::*;
        match biome {
            Meadow | FlowerPlain | Scrub | Grove | GravelFlat => Some(Self::Steppe),
            Highland | BirchForest | LavenderHills | Riverbank => Some(Self::Forest),
            Taiga | Redwood | Tundra => Some(Self::Boreal),
            GoldenWood => Some(Self::Autumn),
            RedSand | Wetland | SteamForest | SnowRidge | Rainforest => None,
        }
    }

    /// 返回本主题对应的核心构件基础材质组合。
    pub const fn palette(self) -> CampPalette {
        match self {
            Self::Steppe => CampPalette {
                theme: self,
                hearth: "base:campfire_extinguished",
                seat: "base:oak_log",
                bedding: "base:woven_mat_straw",
                ground_patch: "base:coarse_dirt",
            },
            Self::Forest => CampPalette {
                theme: self,
                hearth: "base:campfire",
                seat: "base:birch_log",
                bedding: "base:woven_mat_moss",
                ground_patch: "base:loam",
            },
            Self::Boreal => CampPalette {
                theme: self,
                hearth: "base:campfire",
                seat: "base:spruce_log",
                bedding: "base:woven_mat_wool",
                ground_patch: "base:gravel",
            },
            Self::Autumn => CampPalette {
                theme: self,
                hearth: "base:campfire_extinguished",
                seat: "base:golden_log",
                bedding: "base:woven_mat_amber",
                ground_patch: "base:leaf_litter",
            },
        }
    }
}

/// 某类结构是否允许在指定生态中生成。
pub const fn biome_allowed_for_structure(kind: SurfaceStructureKind, biome: Biome) -> bool {
    use Biome::*;
    use SurfaceStructureKind::*;
    match kind {
        DesertPyramid | DesertWell => matches!(biome, RedSand),
        JungleTemple => matches!(biome, Rainforest | SteamForest),
        SwampHut => matches!(biome, Wetland),
        Igloo => matches!(biome, Tundra | SnowRidge | Taiga),
        Shipwreck | OceanRuins | OceanMonument => true, // 海洋结构由水位深度规则判定
        WoodlandMansion => matches!(biome, Redwood | Highland | Taiga | GoldenWood),
        RaiderOutpost => matches!(
            biome,
            Meadow | Scrub | Grove | Highland | Taiga | GravelFlat | RedSand
        ),
        RuinedPortal => true,
        AbandonedCamp => CampTheme::for_biome(biome).is_some(),
    }
}
