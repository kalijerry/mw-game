//! 生成器版本回归与 v2 列缓存、地貌掩码的性能对照基准。
//!
//! 运行全部基准时串行计时：
//! `cargo test -p mw-worldgen --release --locked --test v2_bench -- --ignored --nocapture --test-threads=1`
//!
//! 只运行列缓存与掩码对照：
//! `cargo test -p mw-worldgen --release --locked --test v2_bench bench_v2_column_cache_and_landform_mask -- --ignored --nocapture`

use std::hint::black_box;
use std::time::Instant;

use mw_world::{ChunkPos, Coord, Registry, AIR};
use mw_worldgen::access::Slab;
use mw_worldgen::caves::CaveStage;
use mw_worldgen::envelope::column_envelope;
use mw_worldgen::generator::{Stage, WorldGen};
use mw_worldgen::stages::TerrainStage;
use mw_worldgen::Palette;

#[path = "v2_bench/cache.rs"]
mod cache;
#[path = "v2_bench/layers.rs"]
mod layers;

use layers::{CaveLayers, SurfaceLayers};

fn grid(ox: Coord, oz: Coord, nx: Coord, nz: Coord, ny: Coord) -> Vec<ChunkPos> {
    let mut out = Vec::with_capacity((nx * nz * ny) as usize);
    for cy in 0..ny {
        for cz in oz..oz + nz {
            for cx in ox..ox + nx {
                out.push(ChunkPos::new(cx, cy, cz));
            }
        }
    }
    out
}

fn measure_ms(mut f: impl FnMut()) -> f64 {
    f();
    let rounds = 3;
    let t0 = Instant::now();
    for _ in 0..rounds {
        f();
    }
    t0.elapsed().as_secs_f64() * 1000.0 / f64::from(rounds)
}

/// 对比 `v1` 与 `v2` 在固定 `8×8×16` 网格、`CaveMask` 路径、奇观地表与 `column_envelope` 上的耗时。
#[test]
#[ignore]
fn bench_worldgen_v1_vs_v2() {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let v1 = WorldGen::standard(42, palette.clone());
    let v2 = WorldGen::standard_v2(42, palette.clone());
    let ctx = v1.ctx();
    let cave_v1 = CaveStage::default();
    let cave_v2 = CaveLayers::new();
    let surface = SurfaceLayers::default();

    // 1. 固定 8×8×16 区块网格（1024 区块）：v1 vs v2 骨架。
    let outer = grid(40, 40, 8, 8, 16);
    let n = outer.len() as f64;
    let t_v1 = measure_ms(|| {
        for &pos in &outer {
            black_box(v1.chunk(pos));
        }
    });
    let t_v2_skel = measure_ms(|| {
        for &pos in &outer {
            black_box(v2.chunk(pos));
        }
    });

    // 2. 洞穴阶段：v1 CaveStage vs v2 CaveMask 全槽位序列（y ∈ [0, 64) 地下重点区）。
    let sub = grid(40, 40, 8, 8, 4);
    let sn = sub.len() as f64;
    let t_cave_v1 = measure_ms(|| {
        for &pos in &sub {
            let mut s = Slab::new(pos, AIR);
            TerrainStage.apply(&ctx, &mut s);
            cave_v1.apply(&ctx, &mut s);
            black_box(s.chunk);
        }
    });
    let t_cave_v2 = measure_ms(|| {
        for &pos in &sub {
            let mut s = Slab::new(pos, AIR);
            TerrainStage.apply(&ctx, &mut s);
            cave_v2.apply(&ctx, &mut s);
            black_box(s.chunk);
        }
    });

    // 3. 外围地表奇观叠层开销（8×8×6 覆盖地表高度带）。
    let surf = grid(40, 40, 8, 8, 6);
    let t_surf_v1 = measure_ms(|| {
        for &pos in &surf {
            let mut s = Slab::new(pos, AIR);
            TerrainStage.apply(&ctx, &mut s);
            black_box(s.chunk);
        }
    });
    let t_surf_v2 = measure_ms(|| {
        for &pos in &surf {
            let mut s = Slab::new(pos, AIR);
            TerrainStage.apply(&ctx, &mut s);
            surface.apply(&ctx, &mut s);
            black_box(s.chunk);
        }
    });

    // 4. far_terrain 单列包络查询耗时（零堆分配）。
    let cols = 16_384_u64;
    let t0 = Instant::now();
    for i in 0..cols as i64 {
        let x = (i & 127) * 16 - 1024;
        let z = (i >> 7) * 16 - 1024;
        black_box(column_envelope(&ctx, x, z));
    }
    let env_ns = t0.elapsed().as_nanos() as f64 / cols as f64;

    println!(
        "grid_8x8x16_v1:      {t_v1:7.2} ms ({:.1} us/chunk)",
        t_v1 * 1000.0 / n
    );
    println!(
        "grid_8x8x16_v2_skel: {t_v2_skel:7.2} ms ({:.1} us/chunk, {:+.1}%)",
        t_v2_skel * 1000.0 / n,
        (t_v2_skel - t_v1) * 100.0 / t_v1
    );
    println!(
        "cave_8x8x4_v1:       {t_cave_v1:7.2} ms ({:.1} us/chunk)",
        t_cave_v1 * 1000.0 / sn
    );
    println!(
        "cave_8x8x4_v2_full:  {t_cave_v2:7.2} ms ({:.1} us/chunk, {:+.1}%)",
        t_cave_v2 * 1000.0 / sn,
        (t_cave_v2 - t_cave_v1) * 100.0 / t_cave_v1
    );
    println!(
        "surf_8x8x6_v1:       {t_surf_v1:7.2} ms ({:.1} us/chunk)",
        t_surf_v1 * 1000.0 / surf.len() as f64
    );
    println!(
        "surf_8x8x6_v2_all:   {t_surf_v2:7.2} ms ({:.1} us/chunk, {:+.1}%)",
        t_surf_v2 * 1000.0 / surf.len() as f64,
        (t_surf_v2 - t_surf_v1) * 100.0 / t_surf_v1
    );
    println!("column_envelope:     {env_ns:7.1} ns/col");
}
