//! 地表与海洋探索结构的纯底座蓝图规格、群系过滤与战利品表引用。
//!
//! 本模块仅定义确定性的结构元数据、尺寸、选址条件与多群系露营地材质主题；
//! 区块无关的锚点求值与检索见 [`crate::surface_sites_query`]。

mod types;
pub use types::*;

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
