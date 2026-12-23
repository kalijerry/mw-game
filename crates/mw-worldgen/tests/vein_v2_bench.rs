//! S09 单区块矿脉生成均值 / P50 / P99 与 `v1` 对照基准。
//!
//! 遵循仓库 `foundation_rules.py` 计时豁免约定，与 `tests/v2_bench.rs` 一致置于 `tests/`，
//! 不修改 `mw-bench` 依赖，也不改动 `Cargo.toml`。
//!
//! 运行命令：
//! `CARGO_INCREMENTAL=0 cargo test -p mw-worldgen --release --test vein_v2_bench -- --ignored --nocapture`

use mw_world::{ChunkPos, Registry};
use mw_worldgen::access::digest;
use mw_worldgen::palette::Palette;
use mw_worldgen::WorldGen;
use std::time::Instant;

fn measure_chunks(wg: &WorldGen, coords: &[ChunkPos]) -> (u128, u128, u128, u64) {
    let mut samples = Vec::with_capacity(coords.len());
    let mut sink = 0u64;
    for &p in coords {
        let t0 = Instant::now();
        let c = wg.chunk(p);
        samples.push(t0.elapsed().as_micros());
        sink ^= digest(&c);
    }
    samples.sort_unstable();
    let sum: u128 = samples.iter().sum();
    let mean = sum / samples.len() as u128;
    let p50 = samples[samples.len() / 2];
    let p99 = samples[(samples.len() * 99) / 100];
    (mean, p50, p99, sink)
}

#[test]
#[ignore = "性能对照基准，显式使用 --release -- --ignored --nocapture 运行"]
fn bench_vein_v2_vs_v1() {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let coords: Vec<ChunkPos> = (-2..2)
        .flat_map(|x| (1..5).flat_map(move |y| (-2..2).map(move |z| ChunkPos::new(x, y, z))))
        .collect();
    let seed = 2026_i64;
    let v1 = WorldGen::standard(seed, palette.clone());
    let v2 = WorldGen::standard_v2_veins(seed, palette);

    for &p in coords.iter().take(4) {
        let _ = v1.chunk(p);
        let _ = v2.chunk(p);
    }

    let (m1, p50_1, p99_1, s1) = measure_chunks(&v1, &coords);
    let (m2, p50_2, p99_2, s2) = measure_chunks(&v2, &coords);
    let ratio_pct = if m1 == 0 { 0 } else { (m2 * 100) / m1 };
    println!("vein_v2 bench (seed={seed}, chunks={}):", coords.len());
    println!("  v1: mean={m1}us p50={p50_1}us p99={p99_1}us sink={s1:016x}");
    println!("  v2: mean={m2}us p50={p50_2}us p99={p99_2}us sink={s2:016x} ratio={ratio_pct}%");
}
