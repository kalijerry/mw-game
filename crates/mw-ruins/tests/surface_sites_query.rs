//! 地表与海洋探索结构底座（#6259 切片）：跨区块矩形切分一致性、64 位大坐标安全性、
//! 旋转包围盒与最近点定位测试。

use mw_ruins::{
    locate_nearest_surface_site, surface_anchors_in, surface_site_bbox, CampTheme,
    SurfaceSiteAnchor, SurfaceStructureKind,
};
use mw_worldgen::climate::{Biome, ClimateSource, LatticeClimate};
use mw_worldgen::terrain::{HeightSource, LayeredTerrain, SEA_LEVEL};

struct ConstTerrain(i64);
impl HeightSource for ConstTerrain {
    fn surface(&self, _seed: i64, _x: i64, _z: i64) -> i64 {
        self.0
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
fn rectangle_splitting_and_large_i64_coords_are_consistent() {
    let seed = 101_i64;
    let land = ConstTerrain(SEA_LEVEL + 6);
    let taiga = ConstClimate(Biome::Taiga);
    let base_x = 1_i64 << 36;
    let base_z = -(1_i64 << 35);

    let all = surface_anchors_in(
        SurfaceStructureKind::AbandonedCamp,
        seed,
        &land,
        &taiga,
        [base_x - 800, base_z - 800],
        [base_x + 800, base_z + 800],
    );
    assert!(all.len() > 10);
    assert!(all.iter().all(|a| a.camp_theme == Some(CampTheme::Boreal)));

    let mut split = surface_anchors_in(
        SurfaceStructureKind::AbandonedCamp,
        seed,
        &land,
        &taiga,
        [base_x - 800, base_z - 800],
        [base_x - 1, base_z + 800],
    );
    split.extend(surface_anchors_in(
        SurfaceStructureKind::AbandonedCamp,
        seed,
        &land,
        &taiga,
        [base_x, base_z - 800],
        [base_x + 800, base_z + 800],
    ));
    let key = |a: &SurfaceSiteAnchor| (a.z.div_euclid(160), a.x.div_euclid(160));
    split.sort_by_key(key);
    split.dedup();
    let mut expected = all;
    expected.sort_by_key(key);
    assert_eq!(split, expected);

    // 反向、负半径与极端溢出区间都应安全返回空。
    assert!(surface_anchors_in(
        SurfaceStructureKind::RuinedPortal,
        seed,
        &land,
        &taiga,
        [10, 0],
        [5, 0],
    )
    .is_empty());
    assert!(surface_anchors_in(
        SurfaceStructureKind::RuinedPortal,
        seed,
        &land,
        &taiga,
        [i64::MIN, 0],
        [i64::MAX, 0],
    )
    .is_empty());
    assert!(locate_nearest_surface_site(
        SurfaceStructureKind::RuinedPortal,
        seed,
        &land,
        &taiga,
        [0, 0],
        -1,
    )
    .is_none());
}

#[test]
fn bbox_respects_rotation_and_locate_finds_nearest() {
    let seed = 77_i64;
    let sea = ConstTerrain(SEA_LEVEL - 12);
    let meadow = ConstClimate(Biome::Meadow);
    let nearest = locate_nearest_surface_site(
        SurfaceStructureKind::Shipwreck,
        seed,
        &sea,
        &meadow,
        [0, 0],
        1024,
    )
    .expect("应能定位到沉船");
    let all = surface_anchors_in(
        SurfaceStructureKind::Shipwreck,
        seed,
        &sea,
        &meadow,
        [-1024, -1024],
        [1024, 1024],
    );
    let min_d = all
        .iter()
        .map(|a| i128::from(a.x) * i128::from(a.x) + i128::from(a.z) * i128::from(a.z))
        .min()
        .unwrap();
    let got_d = i128::from(nearest.x) * i128::from(nearest.x)
        + i128::from(nearest.z) * i128::from(nearest.z);
    assert_eq!(got_d, min_d);

    let (min_b, max_b) = surface_site_bbox(&nearest);
    assert!(min_b[0] <= max_b[0] && min_b[1] <= max_b[1] && min_b[2] <= max_b[2]);
    let w = max_b[0] - min_b[0] + 1;
    let d = max_b[2] - min_b[2] + 1;
    if nearest.rotation % 2 == 0 {
        assert_eq!((w, d), (nearest.size[0], nearest.size[2]));
    } else {
        assert_eq!((w, d), (nearest.size[2], nearest.size[0]));
    }
}

#[test]
fn locates_structures_on_layered_terrain() {
    let seed = 2026_i64;
    let terrain = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let portal = locate_nearest_surface_site(
        SurfaceStructureKind::RuinedPortal,
        seed,
        &terrain,
        &climate,
        [0, 0],
        2048,
    );
    let camp = locate_nearest_surface_site(
        SurfaceStructureKind::AbandonedCamp,
        seed,
        &terrain,
        &climate,
        [0, 0],
        2048,
    );
    assert!(portal.is_some());
    assert!(camp.is_some());
    let portal_again = locate_nearest_surface_site(
        SurfaceStructureKind::RuinedPortal,
        seed,
        &terrain,
        &climate,
        [0, 0],
        2048,
    );
    assert_eq!(portal, portal_again);
}
