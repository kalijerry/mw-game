//! 只使用真实山海预设、注册表与区块；逐棵核对树位、模板边界和远景投影。

use mw_world::{BlockPos, Coord, Registry};
use mw_worldgen::land::Species;
use mw_worldgen::landscape::{self, Definition, SurfaceMode};
use mw_worldgen::trees::{canopy_in, tree_at, Tree};
use mw_worldgen::woodland::{active, hostile_allowed, Habitat, MAX_HEIGHT, MAX_REACH};
use mw_worldgen::{Palette, WorldGen};
use std::collections::HashMap;

fn palette() -> Palette {
    Palette::register(&mut Registry::new()).unwrap()
}

fn mountains() -> WorldGen {
    let mut def = landscape::builtin();
    def.surface_mode = SurfaceMode::Classic;
    def.settlements = false;
    WorldGen::mountains(42, palette(), &def).unwrap()
}

fn squares() -> impl DoubleEndedIterator<Item = (Coord, Coord)> {
    (-16..16).flat_map(|z| (-16..16).map(move |x| (x * 8, z * 8)))
}

#[test]
fn old_snapshots_and_basic_terrain_skip_the_new_ecology() {
    let mut def = landscape::builtin();
    assert_eq!(def.ecology_version, 1);
    def.ecology_version = 0;
    def.surface_mode = SurfaceMode::Classic;
    def.settlements = false;
    let old = def.encode();
    assert!(!std::str::from_utf8(&old)
        .unwrap()
        .contains("ecology_version"));
    let mut restored = Definition::decode(&old).unwrap();
    assert_eq!(old, restored.encode());
    let wg = WorldGen::mountains(42, palette(), &restored).unwrap();
    assert!(active(&wg.ctx()).is_none());
    restored.ecology_version = 1;
    restored.surface_mode = SurfaceMode::Basic;
    let wg = WorldGen::mountains(42, palette(), &restored).unwrap();
    assert!(active(&wg.ctx()).is_none());
    assert!(active(&WorldGen::standard(42, palette()).ctx()).is_none());
    assert!(active(&WorldGen::standard_v2_veins(42, palette()).ctx()).is_none());
}

#[test]
fn shapes_are_lazy_and_far_view_queries_find_the_same_tree() {
    let wg = mountains();
    let ctx = wg.ctx();
    let forest = active(&ctx).unwrap();
    let count = || {
        [Species::Oak, Species::Birch, Species::Pine]
            .map(|s| forest.ready(s))
            .iter()
            .sum::<usize>()
    };
    assert_eq!(count(), 0);
    let first = squares()
        .find_map(|(x, z)| forest.first(&ctx, x, z, 8))
        .unwrap();
    assert_eq!(count(), 1);
    let t = first.tree;
    assert_eq!(tree_at(&ctx, t.x, t.z), Some(t));
    let biome = ctx.climate.biome(ctx.seed, t.x, t.z);
    let far = canopy_in(&ctx, biome, t.x.div_euclid(4) * 4, t.z.div_euclid(4) * 4, 4);
    assert_eq!(far, Some(first.canopy));
    assert_eq!(
        first.canopy.rise,
        first.model.leaves.iter().map(|p| p[1]).max().unwrap()
    );
    assert_eq!(count(), 1);
}

fn snapshot(wg: &WorldGen, cells: impl Iterator<Item = (Coord, Coord)>) -> Vec<Tree> {
    let ctx = wg.ctx();
    let forest = active(&ctx).unwrap();
    cells
        .filter_map(|(x, z)| {
            let s = forest.first(&ctx, x, z, 8)?;
            assert!(s.model.wood.len() > s.tree.trunk as usize);
            for &[dx, dy, dz] in s.model.wood.iter().chain(&s.model.leaves) {
                assert!(dx.abs().max(dz.abs()) <= MAX_REACH && (1..=MAX_HEIGHT).contains(&dy));
            }
            Some(s.tree)
        })
        .collect()
}

#[test]
fn parallel_and_reverse_loads_agree_tree_for_tree() {
    let serial = snapshot(&mountains(), squares());
    assert!(serial.len() > 10);
    let wg = mountains();
    let (forward, mut reverse) = std::thread::scope(|scope| {
        let thread = scope.spawn(|| snapshot(&wg, squares().rev()));
        (snapshot(&wg, squares()), thread.join().unwrap())
    });
    reverse.reverse();
    assert_eq!(serial, forward);
    assert_eq!(serial, reverse);
}

#[test]
fn real_chunks_include_every_part_of_a_neighboring_tree() {
    let wg = mountains();
    let ctx = wg.ctx();
    let forest = active(&ctx).unwrap();
    let mut chunks = HashMap::new();
    for (x, z) in squares() {
        let Some(stem) = forest.first(&ctx, x, z, 8) else {
            continue;
        };
        let t = stem.tree;
        let root = BlockPos::new(t.x, t.base_y + 1, t.z).chunk();
        let points = stem
            .model
            .wood
            .iter()
            .chain(&stem.model.leaves)
            .map(|&[dx, dy, dz]| BlockPos::new(t.x + dx, t.base_y + dy, t.z + dz))
            .collect::<Vec<_>>();
        if !points
            .iter()
            .any(|p| p.chunk().x != root.x || p.chunk().z != root.z)
            || !points.iter().any(|p| p.chunk().y != root.y)
            || points
                .iter()
                .any(|p| wg.height.mountains().unwrap().sample(p.x, p.z).level >= p.y)
        {
            continue;
        }
        for p in points.into_iter().rev() {
            let ch = chunks
                .entry(p.chunk())
                .or_insert_with(|| wg.chunk(p.chunk()));
            assert!(
                ctx.palette.is_tree(ch.get(p.local())),
                "缺少树体坐标 {p:?}，根点 {t:?}"
            );
        }
        assert!(chunks.len() >= 3);
        return;
    }
    panic!("未找到同时跨垂直、水平区块边界的树");
}

#[test]
fn shade_water_rain_and_soil_change_plant_and_hostile_density() {
    let dry = Habitat {
        soil: 20,
        rain: 25,
        ..Default::default()
    };
    let moist = Habitat {
        moisture: 80,
        ..dry
    };
    let basin = Habitat {
        hollow: 70,
        ..moist
    };
    let wet = Habitat { rain: 85, ..basin };
    let fertile = Habitat { soil: 95, ..wet };
    let dark = Habitat {
        shade: 90,
        ..fertile
    };
    let [a, b, c, d, e, f] = [dry, moist, basin, wet, fertile, dark].map(|h| h.weights(80));
    assert!(a.fern < b.fern && b.fern < c.fern && c.fern < d.fern);
    assert!(b.moss < c.moss && c.moss < d.moss && e.moss < f.moss);
    assert!(d.shrubs < e.shrubs && d.grass < e.grass);
    assert!(e.grass > f.grass && e.flowers > f.flowers && e.fern < f.fern);
    let rates =
        |night| [0, 1, 3, 5].map(|n| (0..1000).filter(|&r| hostile_allowed(n, night, r)).count());
    let day = rates(false);
    let night = rates(true);
    assert!(day.windows(2).all(|v| v[0] > v[1]));
    assert_eq!(day[0], night[0]);
    assert!(night[3] > day[3] && night[3] < night[0]);
}

#[test]
fn high_mountains_have_survival_ore_without_a_deep_shaft() {
    let wg = mountains();
    let map = wg.height.mountains().unwrap();
    let mut chunks = HashMap::new();
    for z in 944..992 {
        for x in 1168..1216 {
            let h = map.sample(x, z).bed;
            if h < map.sea + 500 {
                continue;
            }
            for depth in 2..=20 {
                let p = BlockPos::new(x, h - depth, z);
                let chunk = chunks
                    .entry(p.chunk())
                    .or_insert_with(|| wg.chunk(p.chunk()));
                if wg.palette.ore[..4].contains(&chunk.get(p.local())) {
                    return;
                }
            }
        }
    }
    panic!("雪山下二十格内没有铁铜煤锡");
}

#[test]
fn mountain_tunnels_and_deep_floors_have_different_plants() {
    use mw_worldgen::decor::Flora;
    let wg = mountains();
    let map = wg.height.mountains().unwrap();
    let top = map.sample(1188, 966).bed;
    let contains = |y: Coord, flora| {
        let wanted = wg.palette.decor.flora(flora);
        for x in (1152..1248).step_by(16) {
            for z in (928..1008).step_by(16) {
                let p = BlockPos::new(x, y, z).chunk();
                let c = wg.chunk(p);
                let oy = p.origin().y;
                for dx in 0..16 {
                    for dz in 0..16 {
                        for dy in 0..16 {
                            let at = BlockPos::new(x + dx, oy + dy, z + dz);
                            if c.get(at.local()) == wanted {
                                assert!(at.y <= map.sample(at.x, at.z).bed - 4);
                                return true;
                            }
                        }
                    }
                }
            }
        }
        false
    };
    assert!(contains(top - 64, Flora::IceBloom));
    assert!(contains(16, Flora::SporeBulb));
}

#[test]
fn less_vegetation_reduces_tree_density_without_moving_roots() {
    let stands = |vegetation| {
        let mut def = landscape::builtin();
        def.surface_mode = SurfaceMode::Classic;
        def.settlements = false;
        for recipe in &mut def.recipes {
            recipe.vegetation = vegetation;
        }
        snapshot(
            &WorldGen::mountains(42, palette(), &def).unwrap(),
            squares(),
        )
    };
    let sparse = stands(10);
    let lush = stands(90);
    assert!(!sparse.is_empty() && lush.len() > sparse.len());
    assert!(sparse.iter().all(|t| lush.contains(t)));
    assert!(stands(0).is_empty());
}
