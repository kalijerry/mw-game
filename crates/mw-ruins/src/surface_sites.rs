//! 地表与海洋探索结构的纯底座蓝图规格、群系过滤与战利品表引用。
//!
//! 本模块仅定义确定性的结构元数据、尺寸、选址条件与多群系露营地材质主题；
//! 区块无关的锚点求值与检索见 [`crate::surface_sites_query`]。

/// 探索结构谱系（共 12 类，覆盖地表遗迹、海洋遗迹与多群系营地）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SurfaceStructureKind {
    DesertPyramid,
    DesertWell,
    JungleTemple,
    SwampHut,
    Igloo,
    Shipwreck,
    OceanRuins,
    OceanMonument,
    WoodlandMansion,
    RaiderOutpost,
    RuinedPortal,
    AbandonedCamp,
}

impl SurfaceStructureKind {
    pub const ALL: [Self; 12] = [
        Self::DesertPyramid,
        Self::DesertWell,
        Self::JungleTemple,
        Self::SwampHut,
        Self::Igloo,
        Self::Shipwreck,
        Self::OceanRuins,
        Self::OceanMonument,
        Self::WoodlandMansion,
        Self::RaiderOutpost,
        Self::RuinedPortal,
        Self::AbandonedCamp,
    ];

    /// 供 `/locate`、存档索引与制图检索使用的稳定英文短名。
    pub const fn slug(self) -> &'static str {
        match self {
            Self::DesertPyramid => "desert_pyramid",
            Self::DesertWell => "desert_well",
            Self::JungleTemple => "jungle_temple",
            Self::SwampHut => "swamp_hut",
            Self::Igloo => "igloo",
            Self::Shipwreck => "shipwreck",
            Self::OceanRuins => "ocean_ruins",
            Self::OceanMonument => "ocean_monument",
            Self::WoodlandMansion => "woodland_mansion",
            Self::RaiderOutpost => "raider_outpost",
            Self::RuinedPortal => "ruined_portal",
            Self::AbandonedCamp => "abandoned_camp",
        }
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        let key = slug.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|k| k.slug() == key)
    }

    /// 每类结构在单元散列中使用的独立盐值基址。
    pub const fn salt(self) -> u32 {
        0x5354_0000 + ((self as u32) << 4)
    }
}

/// 相对于 [`mw_worldgen::terrain::SEA_LEVEL`] 的地表高度选址规则。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElevationRule {
    /// 严格高于海平面（陆地建筑）。
    AboveSea,
    /// 陆地或浅滩（允许贴近水线）。
    ShallowOrLand { max_depth: i64 },
    /// 浅海或深海海底。
    Submerged { min_depth: i64 },
    /// 深海海床。
    DeepOcean { min_depth: i64 },
}

impl ElevationRule {
    pub const fn allows(self, ground: i64, sea_level: i64) -> bool {
        match self {
            Self::AboveSea => ground > sea_level,
            Self::ShallowOrLand { max_depth } => ground >= sea_level.saturating_sub(max_depth),
            Self::Submerged { min_depth } => ground <= sea_level.saturating_sub(min_depth),
            Self::DeepOcean { min_depth } => ground <= sea_level.saturating_sub(min_depth),
        }
    }
}

/// 单类结构的确定性生成规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceSiteSpec {
    pub kind: SurfaceStructureKind,
    /// 网格单元边长（世界格，64 位）。
    pub cell: i64,
    /// 单元内边距，必须不小于足迹半径 [`Self::reach`]，以保证单单元内完整落盘。
    pub margin: i64,
    /// 出现万分比（与 [`crate::Rolls`] 的 `0..=9999` 判定范围一致）。
    pub present_permille: u16,
    /// 原始朝向尺寸 `[width_x, height_y, depth_z]`。
    pub size: [i64; 3],
    /// 地表基准面以下的地下室/地基深度。
    pub depth_below_ground: i64,
    /// 采样点允许的最大高差。
    pub max_slope: i64,
    pub elevation: ElevationRule,
    /// 该结构可能包含的战利品表引用 ID（不含玩法包依赖）。
    pub loot_tables: &'static [&'static str],
}

impl SurfaceSiteSpec {
    /// 旋转后水平方向上相对于锚点中心的最大延伸半径。
    pub const fn reach(self) -> i64 {
        let hx = self.size[0] / 2 + 1;
        let hz = self.size[2] / 2 + 1;
        if hx >= hz {
            hx
        } else {
            hz
        }
    }
}

/// 查询某类结构的标准底座规格。
pub const fn surface_site_spec(kind: SurfaceStructureKind) -> SurfaceSiteSpec {
    use ElevationRule::*;
    use SurfaceStructureKind::*;
    match kind {
        DesertPyramid => SurfaceSiteSpec {
            kind,
            cell: 256,
            margin: 16,
            present_permille: 2200,
            size: [21, 15, 21],
            depth_below_ground: 12,
            max_slope: 4,
            elevation: AboveSea,
            loot_tables: &[
                "surface:desert_pyramid_vault",
                "surface:desert_pyramid_sand_cache",
            ],
        },
        DesertWell => SurfaceSiteSpec {
            kind,
            cell: 160,
            margin: 8,
            present_permille: 2800,
            size: [5, 6, 5],
            depth_below_ground: 4,
            max_slope: 2,
            elevation: AboveSea,
            loot_tables: &["surface:desert_well_sand_cache"],
        },
        JungleTemple => SurfaceSiteSpec {
            kind,
            cell: 256,
            margin: 16,
            present_permille: 2000,
            size: [15, 13, 15],
            depth_below_ground: 4,
            max_slope: 5,
            elevation: AboveSea,
            loot_tables: &[
                "surface:jungle_temple_main",
                "surface:jungle_temple_dispenser",
            ],
        },
        SwampHut => SurfaceSiteSpec {
            kind,
            cell: 224,
            margin: 12,
            present_permille: 2400,
            size: [7, 8, 9],
            depth_below_ground: 3,
            max_slope: 4,
            elevation: ShallowOrLand { max_depth: 1 },
            loot_tables: &["surface:swamp_hut_shelf"],
        },
        Igloo => SurfaceSiteSpec {
            kind,
            cell: 224,
            margin: 12,
            present_permille: 2400,
            size: [9, 6, 9],
            depth_below_ground: 16,
            max_slope: 3,
            elevation: AboveSea,
            loot_tables: &["surface:igloo_basement", "surface:igloo_disc_cache"],
        },
        Shipwreck => SurfaceSiteSpec {
            kind,
            cell: 192,
            margin: 16,
            present_permille: 3000,
            size: [11, 12, 23],
            depth_below_ground: 2,
            max_slope: 6,
            elevation: Submerged { min_depth: 4 },
            loot_tables: &[
                "surface:shipwreck_supply",
                "surface:shipwreck_treasure",
                "surface:shipwreck_map",
            ],
        },
        OceanRuins => SurfaceSiteSpec {
            kind,
            cell: 192,
            margin: 14,
            present_permille: 3200,
            size: [13, 9, 13],
            depth_below_ground: 3,
            max_slope: 6,
            elevation: Submerged { min_depth: 3 },
            loot_tables: &["surface:ocean_ruins_chest", "surface:ocean_ruins_silt"],
        },
        OceanMonument => SurfaceSiteSpec {
            kind,
            cell: 512,
            margin: 36,
            present_permille: 1800,
            size: [57, 23, 57],
            depth_below_ground: 4,
            max_slope: 8,
            elevation: DeepOcean { min_depth: 10 },
            loot_tables: &[
                "surface:ocean_monument_core",
                "surface:ocean_monument_sponge",
            ],
        },
        WoodlandMansion => SurfaceSiteSpec {
            kind,
            cell: 640,
            margin: 40,
            present_permille: 1200,
            size: [49, 28, 65],
            depth_below_ground: 2,
            max_slope: 10,
            elevation: AboveSea,
            loot_tables: &[
                "surface:woodland_mansion_common",
                "surface:woodland_mansion_vault",
            ],
        },
        RaiderOutpost => SurfaceSiteSpec {
            kind,
            cell: 288,
            margin: 20,
            present_permille: 1800,
            size: [17, 21, 17],
            depth_below_ground: 2,
            max_slope: 6,
            elevation: AboveSea,
            loot_tables: &["surface:raider_outpost_top"],
        },
        RuinedPortal => SurfaceSiteSpec {
            kind,
            cell: 224,
            margin: 12,
            present_permille: 2600,
            size: [11, 13, 11],
            depth_below_ground: 3,
            max_slope: 8,
            elevation: ShallowOrLand { max_depth: 2 },
            loot_tables: &["surface:ruined_portal_chest"],
        },
        AbandonedCamp => SurfaceSiteSpec {
            kind,
            cell: 160,
            margin: 10,
            present_permille: 3200,
            size: [9, 5, 9],
            depth_below_ground: 1,
            max_slope: 3,
            elevation: AboveSea,
            loot_tables: &[
                "surface:abandoned_camp_pack",
                "surface:abandoned_camp_explorer_map",
            ],
        },
    }
}
