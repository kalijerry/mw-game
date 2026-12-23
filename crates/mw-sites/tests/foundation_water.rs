//! S2 真实地形四档地基、跨河桥墩、冻原积雪/火源禁雪与岩拱喉道测试。

use mw_sites::{
    bridge_piers, build_dock, build_foundation, carve_entrance_throat, select_foundation_policy,
    within_heat_radius_2, BlockPalette, CarveVolume, Dir4, FoundationPolicy, Pass,
};
use mw_world::{BlockRegistry, Registry};
use mw_worldgen::biome::Biome;
use mw_worldgen::terrain::{HeightSource, LayeredTerrain, SEA_LEVEL};
use mw_worldgen::Palette;
use std::collections::BTreeSet;

fn make_palette() -> BlockPalette {
    let mut reg = Registry::new();
    let base = Palette::register(&mut reg).unwrap();
    BlockPalette::from_lookup(&base, |n| reg.lookup(n))
}

#[test]
fn real_terrain_foundations_bridges_tundra_snow_and_carve() {
    let bp = make_palette();
    let terrain = LayeredTerrain::default();
    for seed in [0i64, -17, 2026] {
        let (mut found_slope, mut found_water) = (false, false);
        for z in (-256..=256).step_by(32) {
            for x in (-256..=256).step_by(32) {
                let (mut lo, mut hi, mut water_xz) = (i64::MAX, i64::MIN, None);
                for dz in 0..=8 {
                    for dx in 0..=8 {
                        let h = terrain.surface(seed, x + dx, z + dz);
                        lo = lo.min(h);
                        hi = hi.max(h);
                        if h < SEA_LEVEL && water_xz.is_none() {
                            water_xz = Some([x + dx, z + dz]);
                        }
                    }
                }
                let relief = hi - lo;
                if !found_slope && (2..=4).contains(&relief) {
                    let pol = select_foundation_policy(relief, 0, Biome::Meadow, false);
                    assert_eq!(pol, FoundationPolicy::RetainingTerrace);
                    let ops = build_foundation(
                        pol,
                        [x, z],
                        [x + 8, z + 8],
                        hi,
                        Biome::Meadow,
                        seed,
                        &terrain,
                        &bp,
                        &[],
                    );
                    let map: BTreeSet<[i64; 3]> = ops.into_iter().map(|o| o.world).collect();
                    for dx in 0..=8 {
                        for dz in 0..=8 {
                            if terrain.surface(seed, x + dx, z + dz) < hi {
                                assert!(map.contains(&[x + dx, hi - 1, z + dz]));
                            }
                        }
                    }
                    found_slope = true;
                }
                if !found_water {
                    if let Some([wx, wz]) = water_xz {
                        let plan = bridge_piers(
                            [wx - 6, wz],
                            [wx + 6, wz],
                            SEA_LEVEL,
                            5,
                            true,
                            &terrain,
                            seed,
                        );
                        assert_eq!(plan.clearance_y, Some(SEA_LEVEL + 2));
                        assert!(plan.deck_y >= SEA_LEVEL + 3);
                        for pier in &plan.piers {
                            let surf = terrain.surface(seed, pier.xz[0], pier.xz[1]);
                            assert_eq!(pier.bottom_y, (surf - 1).max(1));
                        }
                        let ops = build_foundation(
                            FoundationPolicy::StiltsAndPiers,
                            [wx - 4, wz - 4],
                            [wx + 4, wz + 4],
                            SEA_LEVEL + 2,
                            Biome::Tundra,
                            seed,
                            &terrain,
                            &bp,
                            &[],
                        );
                        assert!(ops.iter().any(|o| o.block == bp.snow_layer));
                        found_water = true;
                    }
                }
                if found_slope && found_water {
                    break;
                }
            }
            if found_slope && found_water {
                break;
            }
        }
        assert!(found_slope || found_water);
    }

    let heat = [[0, SEA_LEVEL + 2, 0], [4, SEA_LEVEL + 2, 0]];
    let dock_no_snow = build_dock(
        [0, 0],
        Dir4::East,
        8,
        false,
        Biome::Tundra,
        0,
        &terrain,
        &bp,
        &heat,
    );
    for op in &dock_no_snow {
        if op.block == bp.snow_layer {
            assert!(!within_heat_radius_2(op.world, &heat));
        }
    }
    let dock_snow = build_dock(
        [0, 0],
        Dir4::East,
        8,
        false,
        Biome::Tundra,
        0,
        &terrain,
        &bp,
        &[],
    );
    assert!(dock_snow.iter().any(|o| o.block == bp.snow_layer));

    let cv = CarveVolume {
        min: [0, 40, 0],
        max: [4, 44, 4],
        blend_shell: 2,
        arch_chamfer: true,
    };
    let cops = cv.emit(7, Biome::Meadow, &bp);
    assert!(cops.iter().any(|o| o.block == bp.air));
    assert!(cops
        .iter()
        .any(|o| o.block == bp.weather.limestone || o.block == bp.weather.deep_stone));
    let throat = carve_entrance_throat(
        [0, terrain.surface(0, 4, 0) - 4, 0],
        Dir4::East,
        0,
        &terrain,
        &bp,
        Biome::Meadow,
    );
    let last = throat
        .iter()
        .rev()
        .find(|o| o.pass == Pass::Foundation)
        .unwrap();
    assert_eq!(
        last.world[1],
        terrain.surface(0, last.world[0], last.world[2])
    );
}
