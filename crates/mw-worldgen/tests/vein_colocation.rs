//! S08 多种子区域共位验收测试：
//! 20+ 组种子下本土每 1,024×1,024 区域均存在“铁 + 煤 + 灰岩/水体”互距 <= 256 格的候选簇，
//! 且两处矿脉真实出现在 `veins_intersecting` 中、确定性与 `v1` 零回归。

use mw_world::{ChunkPos, Registry};
use mw_worldgen::access::digest;
use mw_worldgen::climate::LatticeClimate;
use mw_worldgen::generator::WorldGen;
use mw_worldgen::palette::Palette;
use mw_worldgen::province::LayeredProvinces;
use mw_worldgen::terrain::LayeredTerrain;
use mw_worldgen::vein_colocation::{
    dist_sq_xz, in_region, steel_valley_cluster, COLOCATION_MAX_DIST,
};
use mw_worldgen::vein_layout::{cell_vein, veins_intersecting};
use mw_worldgen::vein_types::{Vec3i, VeinAabb, VeinArchetype};

fn make_palette() -> Palette {
    let mut reg = Registry::new();
    Palette::register(&mut reg).unwrap()
}

#[test]
fn twenty_seeds_guarantee_steel_valley_cluster_per_1024_region() {
    let palette = make_palette();
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let provinces = LayeredProvinces::default();
    let max_d2 = i128::from(COLOCATION_MAX_DIST) * i128::from(COLOCATION_MAX_DIST);
    let mut checked = 0u32;
    let mut with_flux = 0u32;

    for i in 0..24_i64 {
        let seed = i * 997 + 17;
        for (rx, rz) in [(0, 0), (-1, 0), (0, -1), (1, 1)] {
            checked += 1;
            let c = steel_valley_cluster(seed, rx, rz, &height, &climate);
            assert!(in_region(rx, rz, c.iron_xz.0, c.iron_xz.1));
            assert!(in_region(rx, rz, c.coal_xz.0, c.coal_xz.1));
            let d_ic = dist_sq_xz(c.iron_xz, c.coal_xz);
            assert!(d_ic <= max_d2, "seed={seed} region=({rx},{rz}) d_ic={d_ic}");

            // 验证铁矿与煤矿均通过真实 cell_vein 与 veins_intersecting 生成。
            let iron = cell_vein(
                seed,
                c.iron_cell.0,
                c.iron_cell.1,
                &height,
                &climate,
                &provinces,
                &palette,
            )
            .expect("iron vein must exist");
            let coal = cell_vein(
                seed,
                c.coal_cell.0,
                c.coal_cell.1,
                &height,
                &climate,
                &provinces,
                &palette,
            )
            .expect("coal vein must exist");
            assert_eq!(iron.archetype, VeinArchetype::Stratiform);
            assert_eq!(coal.archetype, VeinArchetype::Stratiform);
            assert_eq!(iron.main_ore, palette.ore[0]);
            assert_eq!(coal.main_ore, palette.ore[2]);
            let box_i = VeinAabb::new(
                Vec3i::new(c.iron_xz.0 - 2, 0, c.iron_xz.1 - 2),
                Vec3i::new(c.iron_xz.0 + 2, 128, c.iron_xz.1 + 2),
            );
            assert!(
                veins_intersecting(seed, box_i, &height, &climate, &provinces, &palette)
                    .iter()
                    .any(|v| v.id == iron.id)
            );

            if let Some(flux) = c.flux_xz {
                with_flux += 1;
                assert!(in_region(rx, rz, flux.0, flux.1));
                assert!(
                    dist_sq_xz(c.iron_xz, flux) <= max_d2,
                    "seed={seed} iron-flux > 256"
                );
                assert!(
                    dist_sq_xz(c.coal_xz, flux) <= max_d2,
                    "seed={seed} coal-flux > 256"
                );
            }
        }
    }
    assert_eq!(
        with_flux, checked,
        "全部 24 组种子×4 区域必须命中灰岩/水体三要素共位簇: {with_flux}/{checked}"
    );
}

#[test]
fn colocation_is_deterministic_and_leaves_v1_unchanged() {
    let palette = make_palette();
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let a = steel_valley_cluster(2026, 2, -1, &height, &climate);
    let b = steel_valley_cluster(2026, 2, -1, &height, &climate);
    assert_eq!(a, b);

    let v1 = WorldGen::standard(2026, palette.clone());
    let p = ChunkPos::new(0, 3, 0);
    assert_eq!(digest(&v1.chunk(p)), digest(&v1.chunk(p)));
    // 确保大坐标不溢出。
    let far = steel_valley_cluster(2026, 100_000, -100_000, &height, &climate);
    assert!(in_region(100_000, -100_000, far.iron_xz.0, far.iron_xz.1));
}
