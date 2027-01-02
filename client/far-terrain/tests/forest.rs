//! 对照生成器的树根和各层冠幅，覆盖大坐标、负坐标、不同切片顺序。
use mw_far_terrain::{FarTerrain, HamletClearings};
use mw_world::{Coord, Registry};
use mw_worldgen::{trees, Palette, WorldGen};
use std::collections::BTreeSet;

type Span = ([Coord; 2], Coord, Coord, bool);

fn collect(far: &FarTerrain, min: [Coord; 2], size: Coord) -> BTreeSet<Span> {
    let mut all = BTreeSet::new();
    far.forest(
        min,
        min.map(|v| v + size),
        &HamletClearings::empty(),
        |at, bottom, top, leaves| {
            assert!((0..2).all(|i| (min[i]..min[i] + size).contains(&at[i])));
            all.insert((at, bottom, top, leaves.is_some()));
        },
    );
    all
}

#[test]
fn shifted_subwindows_and_root_queries_match_the_generator() {
    const SIDE: Coord = 64;
    let mut trunks = 0;
    let mut offsets = BTreeSet::new();
    for (seed, version) in [(42, 1), (-137, 2), (2048, 1)] {
        let far = FarTerrain::new(seed, false, version).unwrap();
        let p = Palette::register(&mut Registry::new()).unwrap();
        let world = if version == 1 {
            WorldGen::standard(seed, p)
        } else {
            WorldGen::standard_v2(seed, p)
        };
        for min in [[-33, -31], [412, -641], [-4_294_967_317, 4_294_967_321]] {
            let all = collect(&far, min, SIDE);
            let mut split = BTreeSet::new();
            for [dx, dz] in [[1, 1], [0, 1], [0, 0], [1, 0]] {
                split.extend(collect(&far, [min[0] + 32 * dx, min[1] + 32 * dz], 32));
            }
            assert_eq!(all, split);
            let ctx = world.ctx();
            // 一格步长直接核对有树和无树两种情形，再核四格的实际偏移。
            for n in 0..SIDE * SIDE {
                let i = (n * 1439) % (SIDE * SIDE);
                let x = min[0] + i % SIDE;
                let z = min[1] + i / SIDE;
                let root = trees::tree_at(&ctx, x, z);
                let found = far.rooted_tree(x, z, 1);
                assert_eq!(root.is_some(), found.is_some(), "{seed} {x},{z}");
                if let Some(t) = root {
                    let Some(([0, 0], crown, _)) = found else {
                        panic!("根列错误")
                    };
                    let top = t.base_y + t.trunk + 1;
                    let from = t.base_y + if t.shape.width() == 2 { -1 } else { 1 };
                    assert!(all.contains(&([x, z], from, top, false)));
                    let leaf = t.base_y + crown.rise;
                    assert!(all.contains(&([x, z], leaf, leaf + 1, true)));
                    trunks += 1;
                }
                if i % 4 == 0 && i / SIDE % 4 == 0 {
                    let expected = (z..z + 4)
                        .find_map(|j| (x..x + 4).find_map(|k| trees::tree_at(&ctx, k, j)));
                    let offset = far.rooted_tree(x, z, 4).map(|r| r.0);
                    assert_eq!(offset, expected.map(|t| [t.x - x, t.z - z]));
                    offsets.extend(offset);
                }
            }
        }
    }
    assert!(trunks > 0);
    assert!(offsets.iter().any(|p| p.contains(&0) || p.contains(&3)));
}

#[test]
fn bare_mountains_skip_underground_and_vegetation_stages() {
    use mw_worldgen::landscape::{builtin, SurfaceMode};
    let mut definition = builtin();
    definition.surface_mode = SurfaceMode::Basic;
    let far = FarTerrain::mountains(42, 1, &definition).unwrap();
    assert!(collect(&far, [-128, -128], 256).is_empty());
    assert!(far.rooted_tree(-128, -128, 256).is_none());
    assert_eq!(
        far.cliff_opening(true, [1, 2], 80, || panic!("简化地形不能采洞")),
        [0; 2]
    );
}

#[test]
fn cave_sampling_is_lazy_and_matches_carved_depths() {
    use mw_worldgen::caves::CaveStage;
    let terrain = FarTerrain::new(-19, false, 1).unwrap();
    let flat = FarTerrain::new(-19, true, 1).unwrap();
    let extra = || panic!("关闭洞口不该取邻列");
    assert_eq!(terrain.cliff_opening(false, [11, 28], 71, extra), [0; 2]);
    assert_eq!(flat.cliff_opening(true, [11, 28], 71, extra), [0; 2]);
    assert_eq!(terrain.cliff_opening(true, [11, 28], 71, || 66), [0; 2]);
    let cave = CaveStage::default();
    let mut openings = 0;
    for x in (-256..256).step_by(7) {
        for z in (-128..128).step_by(11) {
            let [depth, height] = terrain.cliff_opening(true, [x, z], 46, || 14);
            if height == 0 {
                continue;
            }
            assert!(depth >= 4 && height >= 2 && depth + height <= 32);
            for d in depth..depth + height {
                assert!(cave.is_cave(-19, x, 46 - Coord::from(d), z));
            }
            openings += 1;
        }
    }
    assert!(openings > 0);
}
