//! 地表与海洋探索结构的群系过滤与废弃露营地材质主题。

use crate::surface_sites::SurfaceStructureKind;
use mw_worldgen::climate::Biome;

/// 废弃露营地随群系匹配的材质主题。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CampTheme {
    Steppe,
    Forest,
    Boreal,
    Autumn,
}

/// 露营地核心构件的基础材质标识（均为纯底座通用 ID）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CampPalette {
    pub theme: CampTheme,
    pub hearth: &'static str,
    pub seat: &'static str,
    pub bedding: &'static str,
    pub ground_patch: &'static str,
}

impl CampTheme {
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
