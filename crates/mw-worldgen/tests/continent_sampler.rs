//! 大陆地形的列真值、区域边界与水系验收。

use mw_world::Coord;
use mw_worldgen::massif::{Atlas, Recipe, Shape};

const SEA: Coord = 32;

fn recipes() -> Vec<Recipe> {
    use Shape::*;
    [
        (Alpine, 4, 800, 55, 75, 360, 800),
        (Fjord, 3, 630, 85, 88, 270, 640),
        (Karst, 3, 320, 65, 95, 430, 240),
    ]
    .map(
        |(shape, weight, relief, erosion, rain, snow_line, spacing)| Recipe {
            shape,
            weight,
            size: 8192,
            relief,
            erosion,
            rain,
            snow_line,
            spacing,
        },
    )
    .to_vec()
}

fn atlas(seed: i64) -> Atlas {
    Atlas::new(seed, SEA, recipes()).unwrap()
}

#[test]
fn home_has_a_dry_floor_and_a_snowy_range() {
    let map = atlas(42);
    let [x, y, z] = map.spawn_candidate().unwrap();
    assert!(x.abs() <= 256 && z.abs() <= 256);
    for u in -2..=2 {
        for v in -2..=2 {
            let c = map.column(x + u, z + v);
            assert!(c.water.is_none() && c.bed.abs_diff(y - 1) <= 1);
        }
    }
    for (x, z) in [(1260, 274), (-6794, 458)] {
        let peak = map.column(x, z);
        assert!(peak.snow && peak.bed > SEA + 500);
        let ridge = (-240..=240)
            .step_by(12)
            .filter(|&dx| map.column(x + dx, z).snow)
            .count();
        assert!(ridge >= 10);
    }
    assert_eq!(map.column(2458, 0).recipe, 1);
    assert_eq!(map.column(2458 - 8192, 0).recipe, 0);
    assert_eq!(map.column(2458, -8192).recipe, 2);
}

#[test]
fn lake_shares_one_spill_level_and_drainage_reaches_the_coast() {
    let map = atlas(42);
    let pool = map.column(-5184, 1102);
    assert!(pool.lake && pool.water.unwrap() > SEA + 300);
    let mut flat = 0;
    for dx in -10..=10 {
        for dz in -10..=10 {
            let c = map.column(-5184 + dx, 1102 + dz);
            if c.lake {
                assert_eq!(c.water, pool.water);
                flat += 1;
            }
        }
    }
    assert!(flat > 40);
    let mut mouth = false;
    let mut upland = false;
    for x in (-9200..-2400).step_by(32) {
        for z in (-3550..3550).step_by(32) {
            let c = map.column(x, z);
            assert!(c.bed >= 1 && !(c.lake && c.river));
            if let Some(h) = c.water {
                assert!(h > c.bed && !c.snow);
                assert_eq!(h > SEA, c.lake || c.river);
                mouth |= c.river && h <= SEA + 3;
                upland |= c.river && h > SEA + 150;
            }
        }
    }
    assert!(mouth && upland);
}

#[test]
fn independently_loaded_tiles_match_a_single_sweep() {
    let map = atlas(42);
    let other = atlas(42);
    for (x, z) in [
        (-5200, 1120),
        (-1650, 4080),
        (1_i64 << 54, -100_000_000_001),
    ] {
        let mut whole = Vec::new();
        for v in 0..32 {
            for u in 0..32 {
                whole.push(map.column(x + u, z + v));
            }
        }
        for (a, b) in [(16, 16), (0, 16), (16, 0), (0, 0)] {
            for v in b..b + 16 {
                for u in a..a + 16 {
                    assert_eq!(other.column(x + u, z + v), whole[(v * 32 + u) as usize]);
                }
            }
        }
    }
    // 穿过两大陆的交界时应始终落在同一片全局海床上。
    for z in (-5000..5000).step_by(49) {
        let a = map.column(-1639, z);
        let b = map.column(-1638, z);
        assert_eq!((a.water, b.water), (Some(SEA), Some(SEA)));
        assert!(a.bed.abs_diff(b.bed) <= 2);
    }
}

#[test]
fn high_bits_extremes_parallel_prefetch_and_eviction_are_stable() {
    let map = atlas(-1);
    let other = atlas(-1 ^ (1_i64 << 58));
    let x = Coord::MIN + 2100;
    let z = Coord::MAX - 100;
    assert_ne!(map.column(x, z), other.column(x, z));
    assert_ne!(map.column(x, z), map.column(2100, -101));
    let before = map.column(Coord::MAX, Coord::MIN);
    let clone = map.clone();
    std::thread::scope(|scope| {
        let job = scope.spawn(|| clone.prefetch(0, 0));
        let c = map.column(0, 0);
        job.join().unwrap();
        assert_eq!(c, clone.column(0, 0));
    });
    for i in 0..19 {
        map.prefetch(i * 8192, 0);
    }
    assert_eq!(clone.cached_regions(), 16);
    assert_eq!(before, map.column(Coord::MAX, Coord::MIN));
}

#[test]
fn ranges_are_checked_and_drought_stops_inland_water() {
    let r = recipes()[0];
    assert!(Atlas::new(0, 0, vec![]).is_err());
    for bad in [
        Recipe { spacing: 0, ..r },
        Recipe { size: 32769, ..r },
        Recipe { rain: 101, ..r },
        Recipe { weight: 0, ..r },
    ] {
        assert!(Atlas::new(0, 0, vec![bad]).is_err());
    }
    assert!(Atlas::new(0, Coord::MAX, vec![r]).is_err());
    let dry = Atlas::new(
        0,
        SEA,
        vec![Recipe {
            size: 1024,
            relief: 2048,
            spacing: 64,
            rain: 0,
            ..r
        }],
    )
    .unwrap();
    for x in (-200..800).step_by(17) {
        for z in (-500..500).step_by(17) {
            let c = dry.column(x, z);
            assert!(c.water.is_none() || c.water == Some(SEA));
            assert!(!c.river && !c.lake);
        }
    }
}

#[test]
fn aerial_overview_does_not_allocate_continents() {
    let map = atlas(42);
    for i in -50..50 {
        assert!(map.overview(i * 8192, Coord::MAX) >= 1);
    }
    assert_eq!(map.cached_regions(), 0);
    let bed = map.overview(-1638, 360);
    assert_eq!(bed, map.column(-1638, 360).bed);
}
