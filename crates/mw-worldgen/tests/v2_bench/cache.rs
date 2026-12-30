//! 对照 v2 原始阶段、共享列缓存，以及地表地貌掩码预筛。

use std::hint::black_box;
use std::time::Instant;

use mw_world::{BlockPos, Chunk, ChunkPos, Registry, AIR};
use mw_worldgen::access::{digest, Slab};
use mw_worldgen::generator::{Stage, WorldGen};
use mw_worldgen::stages::TerrainStage;
use mw_worldgen::Palette;

use super::layers::{CaveLayers, SurfaceLayers};
use super::{grid, measure_ms};

fn generator(palette: &Palette, stage: impl Stage + 'static) -> WorldGen {
    let mut gen = WorldGen::standard(42, palette.clone());
    gen.stages = vec![Box::new(TerrainStage), Box::new(stage)];
    gen
}

fn direct_chunk(gen: &WorldGen, pos: ChunkPos) -> Chunk {
    let ctx = gen.ctx();
    let mut slab = Slab::new(pos, AIR);
    for stage in &gen.stages {
        stage.apply(&ctx, &mut slab);
    }
    slab.chunk
}

fn measure_path(
    label: &str,
    positions: &[ChunkPos],
    generate: impl Fn(ChunkPos) -> Chunk,
) -> Vec<u64> {
    let run = || {
        for &pos in positions {
            black_box(generate(pos));
        }
    };
    // 第一次包含惰性缓存构造，预热后复用同一个生成器和同一组区块坐标。
    let start = Instant::now();
    run();
    let first_ms = start.elapsed().as_secs_f64() * 1000.0;
    let warm_ms = measure_ms(run);

    // 按区块顺序归并摘要，逐块核对仍保留各自结果。
    let digests: Vec<_> = positions
        .iter()
        .map(|&pos| digest(&generate(pos)))
        .collect();
    let summary = digests.iter().fold(0xCBF2_9CE4_8422_2325_u64, |h, &d| {
        (h ^ d).wrapping_mul(0x0000_0100_0000_01B3)
    });
    let to_us = |ms| ms * 1000.0 / positions.len() as f64;
    println!(
        "  {label}: first={first_ms:.2} ms ({:.1} us/chunk), warm={warm_ms:.2} ms ({:.1} us/chunk), digest={summary:016x}",
        to_us(first_ms),
        to_us(warm_ms)
    );
    digests
}

fn check_path(label: &str, positions: &[ChunkPos], original: &[u64], actual: &[u64]) {
    for ((pos, &expected), &got) in positions.iter().zip(original).zip(actual) {
        assert_eq!(
            got, expected,
            "{label}: chunk {pos:?}, original={expected:016x}, actual={got:016x}"
        );
    }
}

fn compare_surface(label: &str, palette: &Palette, positions: &[ChunkPos]) {
    println!("{label} (seed=42, chunks={}):", positions.len());
    let direct = generator(palette, SurfaceLayers::default());
    let shared = generator(palette, SurfaceLayers::default());
    let masked = generator(palette, SurfaceLayers::masked());
    let original = measure_path("direct", positions, |pos| direct_chunk(&direct, pos));
    let cached = measure_path("column_cache", positions, |pos| shared.chunk(pos));
    let gated = measure_path("column_cache_and_mask", positions, |pos| masked.chunk(pos));
    check_path("surface column_cache", positions, &original, &cached);
    check_path(
        "surface column_cache_and_mask",
        positions,
        &original,
        &gated,
    );
}

fn feature_positions() -> Vec<ChunkPos> {
    // 原点及 #3216 公布的种子 42 红崖、雅丹石林和牛轭湖位置，分别取 3×3×3 邻域。
    [
        BlockPos::new(0, 64, 0),
        BlockPos::new(192, 69, 96),
        BlockPos::new(-171, 66, -359),
        BlockPos::new(696, 62, 165),
    ]
    .into_iter()
    .flat_map(|site| {
        let at = site.chunk();
        grid(at.x - 1, at.z - 1, 3, 3, 3)
            .into_iter()
            .map(move |pos| ChunkPos::new(pos.x, at.y + pos.y - 1, pos.z))
    })
    .collect()
}

#[test]
#[ignore = "v2 列缓存和地貌掩码对照基准"]
fn bench_v2_column_cache_and_landform_mask() {
    let mut registry = Registry::new();
    let palette = Palette::register(&mut registry).unwrap();

    let cave = grid(40, 40, 8, 8, 4);
    println!("cave_8x8x4 (seed=42, chunks={}):", cave.len());
    let direct = generator(&palette, CaveLayers::new());
    let shared = generator(&palette, CaveLayers::new());
    let original = measure_path("direct", &cave, |pos| direct_chunk(&direct, pos));
    let cached = measure_path("column_cache", &cave, |pos| shared.chunk(pos));
    check_path("cave column_cache", &cave, &original, &cached);

    compare_surface("surf_8x8x6", &palette, &grid(40, 40, 8, 8, 6));
    compare_surface("surf_feature_sites", &palette, &feature_positions());
}
