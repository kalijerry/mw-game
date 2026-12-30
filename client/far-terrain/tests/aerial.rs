//! 核对高空的水陆、雪线与大坐标取样，复测同一批瓦片的并发结果。

use mw_far_terrain::FarTerrain;
use mw_world::Coord;
use mw_worldgen::FLAT_SURFACE;

#[test]
fn heights_and_open_water_match_the_existing_column_source() {
    let mut found = [false; 5];
    for (seed, version) in [(2026, 2), (-7, 1)] {
        let far = FarTerrain::new(seed, false, version).unwrap();
        for ix in -26..26 {
            for iz in -26..26 {
                let (x, z): (Coord, Coord) = (ix * 503 - 31, iz * 613 + 57);
                let [r, g, b, height] = far.aerial(x, z);
                let (y, top) = far.column(x, z);
                if top == "base:water" {
                    assert_eq!(height, 0);
                    assert!(b > r);
                    let depth = FarTerrain::SEA - far.bed(x, z);
                    if depth >= 32 {
                        assert!(g < 80);
                        found[0] = true;
                    } else if depth <= 3 {
                        assert!(g > 100);
                        found[1] = true;
                    }
                } else {
                    assert_eq!(Coord::from(height), (y - FarTerrain::SEA).max(1));
                    if y >= 118 {
                        assert!(r.min(g).min(b) > 200);
                        found[2] = true;
                    } else if top == "base:ice" {
                        assert!(b > r && r > 140);
                        found[3] = true;
                    } else if g > r && g > b {
                        found[4] = true;
                    }
                }
            }
        }
    }
    assert_eq!(found, [true; 5], "深水、浅水、山雪、冰面和植被都要取到");
}

#[test]
fn world_coordinates_and_seed_survive_the_lookup() {
    let flat = FarTerrain::new(88, true, 2).unwrap();
    let a = FarTerrain::new(88, false, 2).unwrap();
    let b = FarTerrain::new(89, false, 2).unwrap();
    let sample = |world: &FarTerrain, shift: Coord| {
        (0..64)
            .map(|i| world.aerial(-80_000_000_000 + shift + i * 128, 50_000_000_000))
            .collect::<Vec<_>>()
    };
    let grass = sample(&flat, 0);
    assert!(grass.iter().all(|&pixel| pixel == flat.aerial(0, 0)));
    assert_eq!(Coord::from(grass[0][3]), FLAT_SURFACE - FarTerrain::SEA);
    assert_ne!(sample(&a, 0), sample(&a, 1 << 32));
    assert_ne!(sample(&a, 0), sample(&b, 0));
}

#[test]
fn aerial_preserves_columns_across_worker_counts() {
    let far = FarTerrain::new(2026, false, 2).unwrap();
    // 本机设 MW_AERIAL_BENCH=1 与 RUST_TEST_NOCAPTURE=1，改用一百万列并报告时间。
    let side = if std::env::var_os("MW_AERIAL_BENCH").is_some() {
        1024
    } else {
        64
    };
    let sample = |workers: usize| {
        let mut pixels = vec![[0; 4]; side * side];
        let start = std::time::Instant::now();
        std::thread::scope(|scope| {
            for (worker, band) in pixels.chunks_mut(side * side / workers).enumerate() {
                let far = &far;
                scope.spawn(move || {
                    for (i, px) in band.iter_mut().enumerate() {
                        let x = (i % side) as Coord - (side / 2) as Coord;
                        let z = (i / side + worker * (side / workers)) as Coord;
                        *px = far.aerial(x * 256, z * 256);
                    }
                });
            }
        });
        eprintln!(
            "{} 列，{workers} 线程，耗时 {:?}",
            pixels.len(),
            start.elapsed()
        );
        pixels
    };
    let (serial, parallel) = (sample(1), sample(4));
    assert!(serial == parallel, "分带取样应与逐列取样完全一致");
}
