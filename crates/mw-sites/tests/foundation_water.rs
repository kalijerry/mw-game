//! 四档坡度地基、桥墩触底、冻原覆雪、入口喉道与岩拱开挖测试。

use mw_sites::{
    bridge_ops, build_dock_ops, build_entrance_throat, build_foundation_ops, footprint_relief,
    BlockPalette, BridgeSpec, CarveVolume, Dir4, FoundationPolicy, Pass, DOCK_DECK_Y,
    NAVIGABLE_SOFFIT_Y,
};
use mw_world::{BlockRegistry, Registry};
use mw_worldgen::biome::Biome;
use mw_worldgen::terrain::{HeightSource, LayeredTerrain, SEA_LEVEL};
use mw_worldgen::Palette;

fn make_palette() -> BlockPalette {
    let mut reg = Registry::new();
    let base = Palette::register(&mut reg).unwrap();
    BlockPalette::from_lookup(&base, |n| reg.lookup(n))
}

#[test]
fn foundations_water_piers_tundra_snow_and_carve_on_layered_terrain() {
    let bp = make_palette();
    let terrain = LayeredTerrain::default();
    assert_eq!(
        FoundationPolicy::select(1, 0, Biome::Meadow, false),
        FoundationPolicy::SlabOnGrade
    );
    assert_eq!(
        FoundationPolicy::select(3, 0, Biome::Meadow, false),
        FoundationPolicy::RetainingTerrace
    );
    assert_eq!(
        FoundationPolicy::select(6, 0, Biome::Meadow, false),
        FoundationPolicy::StiltsAndPiers
    );
    assert_eq!(
        FoundationPolicy::select(6, 0, Biome::Tundra, false),
        FoundationPolicy::HillsideDugout
    );
    assert_eq!(
        FoundationPolicy::select(0, 200, Biome::Riverbank, false),
        FoundationPolicy::StiltsAndPiers
    );

    for seed in [0i64, -17, 2026] {
        let mut water_xz = None;
        for z in (-256..=256).step_by(8) {
            for x in (-256..=256).step_by(8) {
                if terrain.surface(seed, x, z) < SEA_LEVEL - 1 {
                    water_xz = Some([x, z]);
                    break;
                }
            }
            if water_xz.is_some() {
                break;
            }
        }
        let [wx, wz] = water_xz.expect("应能在 LayeredTerrain 中找到水域");
        let spec = BridgeSpec {
            start_xz: [wx - 8, wz],
            end_xz: [wx + 8, wz],
            deck_y: SEA_LEVEL,
            width: 3,
            pier_spacing: 9,
            navigable: true,
        };
        let (layout, ops) = bridge_ops(&spec, seed, &terrain, bp.planks, bp.stone);
        assert!(layout.soffit_y >= NAVIGABLE_SOFFIT_Y);
        assert!(layout.deck_y > layout.soffit_y);
        for ([px, pz], base_y) in &layout.pier_columns {
            let surf = terrain.surface(seed, *px, *pz);
            let want = if surf < SEA_LEVEL { surf - 1 } else { surf }.max(1);
            assert_eq!(*base_y, want, "seed {seed} 桥墩 ({px},{pz}) 未触底");
        }
        assert!(ops.iter().any(|o| o.pass == Pass::Foundation));

        let fp = [wx - 2, wz - 2, wx + 2, wz + 2];
        let (_, max_h, dh, wp) = footprint_relief(seed, &terrain, fp[0], fp[1], fp[2], fp[3]);
        let floor_y = (max_h + 1).max(SEA_LEVEL + 1);
        let pol = FoundationPolicy::select(dh.max(3), wp, Biome::Meadow, false);
        let fops = build_foundation_ops(seed, pol, Biome::Meadow, fp, floor_y, &terrain, &bp, &[]);
        assert!(!fops.is_empty());

        let fire = [[wx, floor_y, wz]];
        let tops = build_foundation_ops(
            seed,
            FoundationPolicy::StiltsAndPiers,
            Biome::Tundra,
            fp,
            floor_y,
            &terrain,
            &bp,
            &fire,
        );
        let has_snow_far = tops
            .iter()
            .any(|o| o.block == bp.snow_layer && o.world[0] != wx);
        let has_snow_near = tops.iter().any(|o| {
            if o.block != bp.snow_layer {
                return false;
            }
            let (dx, dy, dz) = (o.world[0] - wx, o.world[1] - floor_y, o.world[2] - wz);
            dx * dx + dy * dy + dz * dz <= 4
        });
        assert!(has_snow_far || wp == 0, "seed {seed} 冻原桥墩应覆雪");
        assert!(!has_snow_near, "seed {seed} 火源 2 格内不得积雪");

        let start = [0, terrain.surface(seed, 0, 0) - 5, 0];
        let (land, throat) =
            build_entrance_throat(seed, start, Dir4::East, &terrain, bp.cobble, bp.air, 40);
        let landing = land.expect("喉道应到达地表");
        assert_eq!(landing[1], terrain.surface(seed, landing[0], landing[2]));
        assert!(!throat.is_empty());

        let dock = build_dock_ops(seed, wx, wz, Dir4::South, 8, false, &terrain, &bp);
        assert!(dock
            .iter()
            .any(|o| o.world[1] == DOCK_DECK_Y && o.block == bp.planks));
    }

    let cv = CarveVolume {
        min: [0, 40, 0],
        max: [4, 44, 4],
        blend_shell: 5,
        arch_top: true,
    };
    let cops = cv.rasterize(2026, Biome::Meadow, &bp);
    assert!(cops.iter().any(|o| o.block == bp.air));
    assert!(cops.iter().any(|o| o.block != bp.air));
}
