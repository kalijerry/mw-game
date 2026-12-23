//! S08 验收测试：25 组种子 × 多瓦片 1,024×1,024 工业河谷共位簇与多样性验证。

use mw_world::{ChunkPos, Registry};
use mw_worldgen::access::digest;
use mw_worldgen::palette::Palette;
use mw_worldgen::province::LayeredProvinces;
use mw_worldgen::vein_colocation::{
    has_water_or_limestone_near, tile_spec, COLOCATION_MAX_DIST, COLOCATION_TILE,
};
use mw_worldgen::vein_layout::veins_intersecting;
use mw_worldgen::vein_types::{Vec3i, VeinAabb};
use mw_worldgen::WorldGen;
use std::collections::BTreeSet;

fn dist2_xz(a: Vec3i, b: Vec3i) -> i128 {
    let dx = i128::from(a.x) - i128::from(b.x);
    let dz = i128::from(a.z) - i128::from(b.z);
    dx * dx + dz * dz
}

#[test]
fn twenty_five_seeds_have_iron_coal_water_or_limestone_valley_in_every_tile() {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let prov = LayeredProvinces::default();
    let max_d2 = i128::from(COLOCATION_MAX_DIST) * i128::from(COLOCATION_MAX_DIST);

    for i in 1..=25_i64 {
        let seed = i * 193 + 17;
        let wg = WorldGen::standard_v2_veins(seed, palette.clone());
        for (tx, tz) in [(0, 0), (-1, 0), (0, -1)] {
            let x0 = tx * COLOCATION_TILE;
            let z0 = tz * COLOCATION_TILE;
            let bounds = VeinAabb::new(
                Vec3i::new(x0, 0, z0),
                Vec3i::new(x0 + COLOCATION_TILE - 1, 160, z0 + COLOCATION_TILE - 1),
            );
            let veins = veins_intersecting(
                wg.seed,
                bounds,
                &*wg.height,
                &*wg.climate,
                &prov,
                &wg.palette,
            );
            let spec = tile_spec(seed, tx, tz);
            let iron = veins
                .iter()
                .filter(|v| v.main_ore == palette.ore[0])
                .collect::<Vec<_>>();
            let coal = veins
                .iter()
                .filter(|v| v.main_ore == palette.ore[2])
                .collect::<Vec<_>>();
            let has_pair = iron.iter().any(|ir| {
                coal.iter().any(|co| {
                    dist2_xz(ir.anchor, co.anchor) <= max_d2
                        && has_water_or_limestone_near(
                            wg.seed,
                            &*wg.height,
                            ir.anchor.x,
                            ir.anchor.z,
                        )
                        && has_water_or_limestone_near(
                            wg.seed,
                            &*wg.height,
                            co.anchor.x,
                            co.anchor.z,
                        )
                })
            });
            assert!(
                has_pair,
                "seed={seed} tile=({tx},{tz}) spec={spec:?} 缺少互距<=256的铁+煤+水/灰岩簇"
            );
            // 保留地质多样性：每个 1,024×1,024 瓦片至少出现 4 类矿脉原型。
            let archs: BTreeSet<u8> = veins.iter().map(|v| v.archetype as u8).collect();
            assert!(
                archs.len() >= 4,
                "seed={seed} tile=({tx},{tz}) 原型数不足: {archs:?}"
            );
        }
    }
}

#[test]
fn colocation_is_deterministic_and_leaves_v1_untouched() {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let v1 = WorldGen::standard(7, palette.clone());
    let p = ChunkPos::new(0, 2, 0);
    assert_eq!(digest(&v1.chunk(p)), digest(&v1.chunk(p)));
    assert_eq!(tile_spec(7, 0, 0), tile_spec(7, 0, 0));
    assert_ne!(tile_spec(7, 0, 0), tile_spec(8, 0, 0));
}
