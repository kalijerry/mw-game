//! 对照同一份山海定义的远景、交接带和逐格地表。统计只计地貌列，不请求实体区块。

use mw_far_terrain::FarTerrain;
use mw_world::{Coord, Registry};
use mw_worldgen::{landscape, Palette, WorldGen};

#[test]
fn cliffs_snow_and_estuary_refine_at_the_shore() {
    let def = landscape::builtin();
    let far = FarTerrain::mountains(42, 1, &def).unwrap();
    let p = Palette::register(&mut Registry::new()).unwrap();
    let world = WorldGen::mountains(42, p, &def).unwrap();
    let map = world.height.mountains().unwrap();
    let mouth = (-9200..-2400)
        .step_by(32)
        .find_map(|x| {
            (-3550..3550).step_by(32).find_map(|z| {
                let c = map.atlas().column(x, z);
                (c.river && c.water.unwrap() <= def.sea + 3).then_some([x, z])
            })
        })
        .unwrap();
    for [x, z] in [[-6794, 458], [1168, -508], mouth, [-5184, 1102]] {
        for step in [1, 8, 16] {
            let mut worst = 0;
            let mut changes = 0;
            let mut refined = 0;
            for a in x - 24..x + 24 {
                for b in z - 24..z + 24 {
                    let c = map.sample(a, b);
                    let s = far.land_sample(a, b, step).unwrap();
                    worst = worst.max(s.level.abs_diff(c.level));
                    changes += usize::from(s.water != (c.cover == world.palette.water));
                    refined += usize::from(s.exact);
                    if step == 1 || s.exact {
                        assert_eq!(s.at, [a, b]);
                        assert_eq!((s.level, s.bed), (c.level, c.bed));
                        assert_eq!(far.column(a, b), (s.level, s.cover));
                        assert_eq!(far.bed(a, b), s.bed);
                        assert_eq!(far.under_water(a, b).0, s.bed);
                    }
                }
            }
            eprintln!("区域 ({x},{z}) 间隔 {step} 最大误差 {worst} 水陆变化 {changes} 逐格 {refined}/2304");
            assert!(worst <= 3);
            assert_eq!(changes, 0);
            if step == 1 {
                assert_eq!(refined, 2304);
                assert_eq!(worst, 0);
            }
        }
    }
}

#[test]
fn lake_ice_river_and_ocean_are_not_flattened_to_one_elevation() {
    let far = FarTerrain::mountains(42, 1, &landscape::builtin()).unwrap();
    let ice = far.land_sample(-5184, 1102, 1).unwrap();
    assert_eq!(ice.cover, "base:ice");
    assert!(ice.level > ice.bed && ice.level > far.sea() + 300 && !ice.water);
    let stream = far.land_sample(1168, -508, 1).unwrap();
    assert!(stream.water && stream.level > far.sea());
    let sea = far.land_sample(-1638, 0, 1).unwrap();
    assert!(sea.water && sea.level == far.sea());
    assert_eq!(far.aerial(-1638, 0)[3], 0);
    assert_ne!(far.aerial(1168, -508)[3], 0);
    assert_ne!(far.aerial(-5184, 1102)[3], 0);
    assert!(far
        .hamlet_clearings([-8192, -8192], [8192, 8192])
        .ground_at(0, 0)
        .is_none());
}

#[test]
fn distant_flight_does_not_expand_every_drainage_graph() {
    let far = FarTerrain::mountains(42, 1, &landscape::builtin()).unwrap();
    for step in [1024, 512, 256, 128] {
        for x in -100..100 {
            let c = far.land_sample(x * 8192, -100_000_000_000, step).unwrap();
            assert!(!c.exact);
            assert_eq!(c.at[0].rem_euclid(step), step / 2);
        }
    }
    assert_eq!(far.cached_regions(), 0);
    for x in [Coord::MIN, Coord::MAX, 1260, -1638] {
        for step in [16, 8, 1] {
            let c = far.land_sample(x, 274, step).unwrap();
            if step == 1 {
                assert!(c.exact);
                assert_eq!(far.column(x, 274).0, c.level);
            }
        }
    }
    assert!(far.cached_regions() <= 4);
}

#[test]
fn coarse_colors_follow_snow_line_and_materials_without_routing() {
    let mut def = landscape::builtin();
    let natural = FarTerrain::mountains(42, 1, &def).unwrap();
    for recipe in &mut def.recipes {
        recipe.snow_line = 2048;
        recipe.surface = "base:red_sand".into();
        recipe.rock = "base:moss_stone".into();
    }
    let dry = FarTerrain::mountains(42, 1, &def).unwrap();
    let mut seen = [false; 3];
    for x in (-9000..5000).step_by(128) {
        for z in (-3000..3000).step_by(128) {
            let first = natural.land_sample(x, z, 128).unwrap();
            let second = dry.land_sample(x, z, 128).unwrap();
            let [r, g, b, _] = natural.aerial_step(x, z, 128);
            if first.cover == "base:snow" {
                assert!(r > 210 && b > 230 && g > r);
                assert_ne!(second.cover, first.cover);
                seen[0] = true;
            }
            seen[1] |= second.cover == "base:red_sand";
            seen[2] |= second.cover == "base:moss_stone";
        }
    }
    assert_eq!(seen, [true; 3]);
    assert_eq!(natural.cached_regions() + dry.cached_regions(), 0);
}

#[test]
fn world_switch_keeps_the_seed_but_invalidates_the_definition() {
    let mut d = landscape::builtin();
    let old = FarTerrain::mountains(-5, 1, &d).unwrap();
    d.sea += 1;
    let new = FarTerrain::mountains(-5, 1, &d).unwrap();
    assert_ne!(old.definition_digest(), new.definition_digest());
    assert_eq!(old.column(-1638, 0).0 + 1, new.column(-1638, 0).0);
    assert!(FarTerrain::mountains(-5, 2, &d).is_err());
    assert!(FarTerrain::new(-5, false, 99).is_none());
    d.recipes.clear();
    assert!(FarTerrain::mountains(-5, 1, &d).is_err());
}
