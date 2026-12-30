//! 地表与海洋探索结构校验器（#6259 切片 3）：
//! 静态规格不变量、slug/salt 唯一性、3D 包围盒重叠与 64 位间距计算、
//! 群系/海拔/露营地主题准入核验及区域确定性审计测试。

use mw_ruins::surface_sites_validate::{
    audit_surface_region, bboxes_overlap, check_anchor_spacing, horizontal_bbox_gap,
    validate_all_surface_site_specs, validate_surface_site_spec, verify_anchor_admission,
    AdmissionRejection, SpecIssue,
};
use mw_ruins::{
    surface_site_bbox, surface_site_spec, CampTheme, SurfaceSiteAnchor, SurfaceStructureKind,
};
use mw_world::Coord;
use mw_worldgen::climate::{Biome, ClimateSource};
use mw_worldgen::terrain::{HeightSource, SEA_LEVEL};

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

fn make_anchor(
    kind: SurfaceStructureKind,
    x: Coord,
    y: Coord,
    z: Coord,
    rotation: u8,
    camp_theme: Option<CampTheme>,
) -> SurfaceSiteAnchor {
    let spec = surface_site_spec(kind);
    SurfaceSiteAnchor {
        kind,
        x,
        y,
        z,
        size: spec.size,
        depth_below_ground: spec.depth_below_ground,
        rotation,
        site_key: 0x55AA_1122_3344_5566,
        camp_theme,
        loot_tables: spec.loot_tables,
    }
}

#[test]
fn all_twelve_specs_pass_static_invariants() {
    assert!(validate_all_surface_site_specs().is_empty());
}

#[test]
fn invalid_spec_reports_expected_issues() {
    let mut bad = surface_site_spec(SurfaceStructureKind::DesertWell);
    bad.cell = 10;
    bad.margin = 1;
    bad.present_permille = 10_001;
    bad.size = [0, 6, 5];
    bad.depth_below_ground = -1;
    bad.max_slope = -2;
    bad.loot_tables = &["wrong:id", "wrong:id"];
    let issues = validate_surface_site_spec(&bad);
    assert!(issues.contains(&SpecIssue::MarginSmallerThanReach(bad.kind)));
    assert!(issues.contains(&SpecIssue::PermilleOutOfRange(bad.kind)));
    assert!(issues.contains(&SpecIssue::NonPositiveSize(bad.kind)));
    assert!(issues.contains(&SpecIssue::NegativeDepth(bad.kind)));
    assert!(issues.contains(&SpecIssue::NegativeMaxSlope(bad.kind)));
    assert!(issues.contains(&SpecIssue::InvalidLootTablePrefix(bad.kind)));
    assert!(issues.contains(&SpecIssue::DuplicateLootTable(bad.kind)));
}

#[test]
fn bbox_overlap_and_large_coord_horizontal_gap() {
    let a = make_anchor(
        SurfaceStructureKind::DesertWell,
        0,
        SEA_LEVEL + 4,
        0,
        0,
        None,
    );
    let b = make_anchor(
        SurfaceStructureKind::DesertWell,
        2,
        SEA_LEVEL + 4,
        0,
        0,
        None,
    );
    assert!(bboxes_overlap(surface_site_bbox(&a), surface_site_bbox(&b)));
    assert_eq!(horizontal_bbox_gap(&a, &b), 0);

    let overlap_violations = check_anchor_spacing(&[a, b], 0);
    assert_eq!(overlap_violations.len(), 1);
    assert!(overlap_violations[0].bbox_overlaps);

    let far_x: Coord = 1_i64 << 40;
    let c = make_anchor(
        SurfaceStructureKind::AbandonedCamp,
        far_x,
        SEA_LEVEL + 4,
        0,
        0,
        Some(CampTheme::Steppe),
    );
    let d = make_anchor(
        SurfaceStructureKind::AbandonedCamp,
        far_x + 20,
        SEA_LEVEL + 4,
        0,
        0,
        Some(CampTheme::Steppe),
    );
    // Camp size is 9x5x9 (half = 4): [far_x - 4, far_x + 4] vs [far_x + 16, far_x + 24] -> gap = 11.
    assert_eq!(horizontal_bbox_gap(&c, &d), 11);
    assert!(check_anchor_spacing(&[c, d], 11).is_empty());
    let too_close = check_anchor_spacing(&[c, d], 12);
    assert_eq!(too_close.len(), 1);
    assert!(!too_close[0].bbox_overlaps);
    assert_eq!(too_close[0].xz_gap, 11);
}

#[test]
fn verify_anchor_admission_checks_biome_elevation_and_theme() {
    let land = ConstTerrain(SEA_LEVEL + 5);
    let red_sand = ConstClimate(Biome::RedSand);
    let taiga = ConstClimate(Biome::Taiga);
    let seed = 42_i64;

    let ok_pyramid = make_anchor(
        SurfaceStructureKind::DesertPyramid,
        10,
        SEA_LEVEL + 5,
        10,
        1,
        None,
    );
    assert_eq!(
        verify_anchor_admission(&ok_pyramid, &land, &red_sand, seed),
        Ok(())
    );
    assert_eq!(
        verify_anchor_admission(&ok_pyramid, &land, &taiga, seed),
        Err(AdmissionRejection::BiomeDisallowed(Biome::Taiga))
    );

    let bad_camp = make_anchor(
        SurfaceStructureKind::AbandonedCamp,
        10,
        SEA_LEVEL + 5,
        10,
        0,
        Some(CampTheme::Steppe),
    );
    assert_eq!(
        verify_anchor_admission(&bad_camp, &land, &taiga, seed),
        Err(AdmissionRejection::CampThemeMismatch {
            expected: Some(CampTheme::Boreal),
            actual: Some(CampTheme::Steppe),
        })
    );

    let ocean = ConstTerrain(SEA_LEVEL - 12);
    let ok_monument = make_anchor(
        SurfaceStructureKind::OceanMonument,
        0,
        SEA_LEVEL - 12,
        0,
        0,
        None,
    );
    assert_eq!(
        verify_anchor_admission(&ok_monument, &ocean, &taiga, seed),
        Ok(())
    );
    assert_eq!(
        verify_anchor_admission(&ok_monument, &land, &taiga, seed),
        Err(AdmissionRejection::TerrainHeightMismatch {
            anchor_y: SEA_LEVEL - 12,
            sampled_y: SEA_LEVEL + 5,
        })
    );
    let dry_monument = make_anchor(
        SurfaceStructureKind::OceanMonument,
        0,
        SEA_LEVEL + 5,
        0,
        0,
        None,
    );
    assert_eq!(
        verify_anchor_admission(&dry_monument, &land, &taiga, seed),
        Err(AdmissionRejection::ElevationDisallowed {
            ground: SEA_LEVEL + 5,
            sea_level: SEA_LEVEL,
        })
    );

    let mut bad_rot = ok_pyramid;
    bad_rot.rotation = 4;
    assert_eq!(
        verify_anchor_admission(&bad_rot, &land, &red_sand, seed),
        Err(AdmissionRejection::InvalidRotation(4))
    );
}

#[test]
fn audit_region_is_deterministic_and_clean_for_desert_land() {
    let land = ConstTerrain(SEA_LEVEL + 6);
    let desert = ConstClimate(Biome::RedSand);
    let report = audit_surface_region(77, &land, &desert, [-1024, -1024], [1024, 1024], 0);
    assert!(report.total_anchors > 0);
    assert!(report.rejected_anchors.is_empty());
    assert_eq!(report.counts_by_kind.len(), SurfaceStructureKind::ALL.len());
    let repeat = audit_surface_region(77, &land, &desert, [-1024, -1024], [1024, 1024], 0);
    assert_eq!(report, repeat);
}
