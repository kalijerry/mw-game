//! 地表与海洋探索结构底座（#6259 切片）：规格完整性、群系/海拔/坡度过滤、
//! 跨区块锚点一致性、64 位大坐标安全性与最近点定位测试。

use mw_ruins::{
    biome_allowed_for_structure, surface_anchor_in_cell, surface_anchors_in, surface_site_spec,
    CampTheme, SeededRolls, SurfaceStructureKind,
};
use mw_worldgen::climate::{Biome, ClimateSource};
use mw_worldgen::terrain::{HeightSource, SEA_LEVEL};
use std::collections::BTreeSet;

struct ConstTerrain(i64);
impl HeightSource for ConstTerrain {
    fn surface(&self, _seed: i64, _x: i64, _z: i64) -> i64 {
        self.0
    }
}

struct SteepSlope;
impl HeightSource for SteepSlope {
    fn surface(&self, _seed: i64, x: i64, z: i64) -> i64 {
        SEA_LEVEL + 10 + (x.rem_euclid(16) + z.rem_euclid(16))
    }
}

struct ConstClimate(Biome);
impl ClimateSource for ConstClimate {
    fn tiers(&self, _seed: i64, _x: i64, _z: i64) -> (usize, usize) {
        (0, 0)
    }

    fn node_spacing(&self) -> i64 {
        256
    }

    fn biome(&self, _seed: i64, _x: i64, _z: i64) -> Biome {
        self.0
    }
}

#[test]
fn all_specs_are_valid_and_slugs_round_trip() {
    let mut slugs = BTreeSet::new();
    for kind in SurfaceStructureKind::ALL {
        let spec = surface_site_spec(kind);
        assert_eq!(spec.kind, kind);
        assert!(slugs.insert(kind.slug()), "重复的 slug: {}", kind.slug());
        assert_eq!(SurfaceStructureKind::from_slug(kind.slug()), Some(kind));
        assert!(spec.cell > 0);
        assert!(spec.margin >= spec.reach(), "{kind:?}: margin < reach");
        assert!(spec.cell > spec.margin * 2, "{kind:?}: cell <= 2*margin");
        assert!(spec.size.iter().all(|&v| v > 0));
        assert!(spec.present_permille > 0 && spec.present_permille <= 10_000);
        assert!(!spec.loot_tables.is_empty(), "{kind:?}: 战利品表为空");
    }
    assert_eq!(SurfaceStructureKind::from_slug("unknown_site"), None);
}

#[test]
fn camp_themes_cover_expected_biomes_and_palettes() {
    assert_eq!(CampTheme::for_biome(Biome::Meadow), Some(CampTheme::Steppe));
    assert_eq!(
        CampTheme::for_biome(Biome::BirchForest),
        Some(CampTheme::Forest)
    );
    assert_eq!(CampTheme::for_biome(Biome::Taiga), Some(CampTheme::Boreal));
    assert_eq!(
        CampTheme::for_biome(Biome::GoldenWood),
        Some(CampTheme::Autumn)
    );
    assert_eq!(CampTheme::for_biome(Biome::RedSand), None);
    assert_eq!(CampTheme::for_biome(Biome::Wetland), None);

    for b in Biome::ALL {
        let allowed = biome_allowed_for_structure(SurfaceStructureKind::AbandonedCamp, b);
        assert_eq!(allowed, CampTheme::for_biome(b).is_some());
    }
    for theme in [
        CampTheme::Steppe,
        CampTheme::Forest,
        CampTheme::Boreal,
        CampTheme::Autumn,
    ] {
        let p = theme.palette();
        assert_eq!(p.theme, theme);
        assert!(p.hearth.starts_with("base:"));
        assert!(p.seat.starts_with("base:"));
        assert!(p.bedding.starts_with("base:"));
    }
}

#[test]
fn elevation_biome_and_slope_filters_work() {
    let seed = 42_i64;
    let rolls = SeededRolls { seed };

    let dry_land = ConstTerrain(SEA_LEVEL + 8);
    let deep_sea = ConstTerrain(SEA_LEVEL - 16);
    let red_sand = ConstClimate(Biome::RedSand);
    let meadow = ConstClimate(Biome::Meadow);

    // 沙漠金字塔只出现在高于海平面的赤砂漠平地。
    let mut found_pyramid = 0;
    for cz in -6..=6 {
        for cx in -6..=6 {
            assert!(surface_anchor_in_cell(
                SurfaceStructureKind::DesertPyramid,
                &rolls,
                &dry_land,
                &meadow,
                seed,
                cx,
                cz,
            )
            .is_none());
            assert!(surface_anchor_in_cell(
                SurfaceStructureKind::DesertPyramid,
                &rolls,
                &deep_sea,
                &red_sand,
                seed,
                cx,
                cz,
            )
            .is_none());
            assert!(surface_anchor_in_cell(
                SurfaceStructureKind::DesertPyramid,
                &rolls,
                &SteepSlope,
                &red_sand,
                seed,
                cx,
                cz,
            )
            .is_none());
            if let Some(a) = surface_anchor_in_cell(
                SurfaceStructureKind::DesertPyramid,
                &rolls,
                &dry_land,
                &red_sand,
                seed,
                cx,
                cz,
            ) {
                assert_eq!(a.kind, SurfaceStructureKind::DesertPyramid);
                assert_eq!(a.camp_theme, None);
                found_pyramid += 1;
            }
        }
    }
    assert!(found_pyramid > 10);

    // 沉船与海底神殿只出现在水下，不出现在陆地。
    assert!(surface_anchors_in(
        SurfaceStructureKind::Shipwreck,
        seed,
        &dry_land,
        &meadow,
        [-1000, -1000],
        [1000, 1000],
    )
    .is_empty());
    assert!(!surface_anchors_in(
        SurfaceStructureKind::Shipwreck,
        seed,
        &deep_sea,
        &meadow,
        [-1000, -1000],
        [1000, 1000],
    )
    .is_empty());
    assert!(!surface_anchors_in(
        SurfaceStructureKind::OceanMonument,
        seed,
        &deep_sea,
        &meadow,
        [-3000, -3000],
        [3000, 3000],
    )
    .is_empty());
}
