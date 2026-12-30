//! 地表与海洋探索结构跨模块串联集成测试（#6259）。
//!
//! 串联路径：锚点查询（`surface_sites_query`）→ 群系/主题配色映射（`surface_sites_themes`）
//! → 蓝图生成与 16×16 区块切分（`surface_blueprint`）→ 准入与间距校验（`surface_sites_validate`）。

use mw_ruins::surface_blueprint::{
    blocks_in_chunk_xz, build_surface_blueprint, BlueprintBlock, BlueprintRole,
    BLUEPRINT_CHUNK_SIZE,
};
use mw_ruins::surface_sites_validate::{
    audit_surface_region, check_anchor_spacing, horizontal_bbox_gap,
    validate_all_surface_site_specs, verify_anchor_admission, AdmissionRejection,
};
use mw_ruins::{
    biome_allowed_for_structure, locate_nearest_surface_site, surface_anchors_in,
    surface_site_bbox, surface_site_spec, CampTheme, SurfaceSiteAnchor, SurfaceStructureKind,
};
use mw_world::Coord;
use mw_worldgen::climate::{Biome, ClimateSource, LatticeClimate};
use mw_worldgen::terrain::{HeightSource, LayeredTerrain, SEA_LEVEL};
use std::collections::BTreeSet;

struct ConstTerrain(Coord);
impl HeightSource for ConstTerrain {
    fn surface(&self, _seed: i64, _x: Coord, _z: Coord) -> Coord {
        self.0
    }
}

struct ConstClimate(Biome);
impl ClimateSource for ConstClimate {
    fn tiers(&self, _seed: i64, _x: Coord, _z: Coord) -> (usize, usize) {
        (0, 0)
    }
    fn node_spacing(&self) -> Coord {
        256
    }
    fn biome(&self, _seed: i64, _x: Coord, _z: Coord) -> Biome {
        self.0
    }
}

fn collect_via_chunks(anchor: &SurfaceSiteAnchor) -> Vec<BlueprintBlock> {
    let (bmin, bmax) = surface_site_bbox(anchor);
    let (cx0, cx1) = (
        bmin[0].div_euclid(BLUEPRINT_CHUNK_SIZE),
        bmax[0].div_euclid(BLUEPRINT_CHUNK_SIZE),
    );
    let (cz0, cz1) = (
        bmin[2].div_euclid(BLUEPRINT_CHUNK_SIZE),
        bmax[2].div_euclid(BLUEPRINT_CHUNK_SIZE),
    );
    let mut blocks = Vec::new();
    for cz in cz0..=cz1 {
        for cx in cx0..=cx1 {
            blocks.extend(blocks_in_chunk_xz(anchor, cx, cz));
        }
    }
    blocks.sort_by_key(|b| (b.y, b.z, b.x));
    blocks
}

fn assert_pipeline(
    anchor: &SurfaceSiteAnchor,
    h: &dyn HeightSource,
    c: &dyn ClimateSource,
    seed: i64,
) {
    assert_eq!(verify_anchor_admission(anchor, h, c, seed), Ok(()));
    let (bmin, bmax) = surface_site_bbox(anchor);
    let full = build_surface_blueprint(anchor);
    assert!(!full.is_empty(), "{:?}: 蓝图不应为空", anchor.kind);
    let chunked = collect_via_chunks(anchor);
    assert_eq!(full, chunked, "{:?}: 区块切分不一致", anchor.kind);

    let mut coords = BTreeSet::new();
    let mut tables = BTreeSet::new();
    for blk in &full {
        assert!((bmin[0]..=bmax[0]).contains(&blk.x));
        assert!((bmin[1]..=bmax[1]).contains(&blk.y));
        assert!((bmin[2]..=bmax[2]).contains(&blk.z));
        assert!(blk.block_id.starts_with("base:"));
        assert!(coords.insert((blk.x, blk.y, blk.z)));
        if blk.role == BlueprintRole::LootChest {
            if let Some(t) = blk.loot_table {
                tables.insert(t);
            }
        }
    }
    for &expected in anchor.loot_tables {
        assert!(
            tables.contains(expected),
            "{:?}: 缺 {expected}",
            anchor.kind
        );
    }
}

#[test]
fn query_theme_blueprint_chunks_and_validate_all_camp_themes() {
    assert!(validate_all_surface_site_specs().is_empty());
    let seed = 2026_i64;
    let land = ConstTerrain(SEA_LEVEL + 6);
    let cases = [
        (Biome::Meadow, CampTheme::Steppe),
        (Biome::BirchForest, CampTheme::Forest),
        (Biome::Taiga, CampTheme::Boreal),
        (Biome::GoldenWood, CampTheme::Autumn),
    ];
    let (ox, oz): (Coord, Coord) = (-(1_i64 << 34), 1_i64 << 35);
    let (min, max) = ([ox - 640, oz - 640], [ox + 640, oz + 640]);

    for (biome, theme) in cases {
        let climate = ConstClimate(biome);
        let palette = theme.palette();
        let report = audit_surface_region(seed, &land, &climate, min, max, 0);
        assert!(report.rejected_anchors.is_empty());

        let camps = surface_anchors_in(
            SurfaceStructureKind::AbandonedCamp,
            seed,
            &land,
            &climate,
            min,
            max,
        );
        assert!(!camps.is_empty(), "{biome:?}: 应至少命中一个露营地");
        for camp in &camps {
            assert_eq!(CampTheme::for_biome(biome), Some(theme));
            assert_eq!(camp.camp_theme, Some(theme));
            assert_pipeline(camp, &land, &climate, seed);
            let ids: BTreeSet<&str> = build_surface_blueprint(camp)
                .into_iter()
                .map(|b| b.block_id)
                .collect();
            for req in [
                palette.hearth,
                palette.seat,
                palette.bedding,
                palette.ground_patch,
            ] {
                assert!(ids.contains(req));
            }
        }
    }
}

#[test]
fn layered_terrain_large_and_negative_coords_are_deterministic() {
    let seed = 8848_i64;
    let terrain = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let origins: [[Coord; 2]; 2] = [[1_i64 << 36, -(1_i64 << 35)], [-(1_i64 << 36), 1_i64 << 35]];

    for [ox, oz] in origins {
        let (min, max) = ([ox - 1024, oz - 1024], [ox + 1024, oz + 1024]);
        let report = audit_surface_region(seed, &terrain, &climate, min, max, 0);
        assert!(report.is_clean());
        assert_eq!(
            report,
            audit_surface_region(seed, &terrain, &climate, min, max, 0)
        );

        let mut verified = 0usize;
        for kind in SurfaceStructureKind::ALL {
            let anchors = surface_anchors_in(kind, seed, &terrain, &climate, min, max);
            assert_eq!(
                anchors,
                surface_anchors_in(kind, seed, &terrain, &climate, min, max)
            );
            for anchor in &anchors {
                assert_pipeline(anchor, &terrain, &climate, seed);
                verified += 1;
            }
        }
        assert_eq!(verified, report.total_anchors);
    }

    let located = locate_nearest_surface_site(
        SurfaceStructureKind::RuinedPortal,
        seed,
        &terrain,
        &climate,
        [-(1_i64 << 30), -(1_i64 << 30)],
        2048,
    )
    .expect("应在大负坐标附近定位到残破传送门");
    assert_pipeline(&located, &terrain, &climate, seed);
}

#[test]
fn multi_biome_and_ocean_elevation_matrix_wires_query_to_blueprint() {
    let seed = 42_i64;
    let scenarios = [
        (ConstTerrain(SEA_LEVEL + 8), Biome::RedSand),
        (ConstTerrain(SEA_LEVEL + 8), Biome::Rainforest),
        (ConstTerrain(SEA_LEVEL), Biome::Wetland),
        (ConstTerrain(SEA_LEVEL + 8), Biome::Tundra),
        (ConstTerrain(SEA_LEVEL - 14), Biome::Meadow),
    ];

    for (terrain, biome) in scenarios {
        let climate = ConstClimate(biome);
        for kind in SurfaceStructureKind::ALL {
            let anchors =
                surface_anchors_in(kind, seed, &terrain, &climate, [-768, -768], [768, 768]);
            let allowed = biome_allowed_for_structure(kind, biome)
                && surface_site_spec(kind)
                    .elevation
                    .allows(terrain.0, SEA_LEVEL);
            if !allowed {
                assert!(
                    anchors.is_empty(),
                    "{kind:?} 不应在 {biome:?}/y={} 生成",
                    terrain.0
                );
            } else {
                for anchor in &anchors {
                    assert_pipeline(anchor, &terrain, &climate, seed);
                }
            }
        }
    }
}

#[test]
fn validation_rejects_tampered_anchors_and_extreme_coord_boundaries() {
    let seed = 101_i64;
    let land = ConstTerrain(SEA_LEVEL + 6);
    let desert = ConstClimate(Biome::RedSand);
    let pyramid = locate_nearest_surface_site(
        SurfaceStructureKind::DesertPyramid,
        seed,
        &land,
        &desert,
        [0, 0],
        1024,
    )
    .expect("应定位到沙丘金字塔");
    assert_eq!(
        verify_anchor_admission(&pyramid, &land, &desert, seed),
        Ok(())
    );

    let mut bad_size = pyramid;
    bad_size.size[0] += 2;
    let mut bad_depth = pyramid;
    bad_depth.depth_below_ground += 1;
    let mut bad_loot = pyramid;
    bad_loot.loot_tables = &["surface:other"];
    let mut bad_theme = pyramid;
    bad_theme.camp_theme = Some(CampTheme::Steppe);
    for (bad, err) in [
        (bad_size, AdmissionRejection::SizeMismatch),
        (bad_depth, AdmissionRejection::DepthMismatch),
        (bad_loot, AdmissionRejection::LootTablesMismatch),
        (
            bad_theme,
            AdmissionRejection::CampThemeMismatch {
                expected: None,
                actual: Some(CampTheme::Steppe),
            },
        ),
    ] {
        assert_eq!(
            verify_anchor_admission(&bad, &land, &desert, seed),
            Err(err)
        );
    }

    let portal = SurfaceStructureKind::RuinedPortal;
    assert!(surface_anchors_in(
        portal,
        seed,
        &land,
        &desert,
        [Coord::MIN, 0],
        [Coord::MAX, 0]
    )
    .is_empty());
    for origin in [[Coord::MAX, 0], [Coord::MIN, 0]] {
        assert!(locate_nearest_surface_site(portal, seed, &land, &desert, origin, 1).is_none());
    }
    assert!(blocks_in_chunk_xz(&pyramid, Coord::MIN, Coord::MAX).is_empty());

    let (mut far_west, mut far_east) = (pyramid, pyramid);
    far_west.x = -(1_i64 << 50);
    far_east.x = 1_i64 << 50;
    assert!(horizontal_bbox_gap(&far_west, &far_east) > 1_i64 << 50);
    assert!(check_anchor_spacing(&[far_west, far_east], 1024).is_empty());
}
