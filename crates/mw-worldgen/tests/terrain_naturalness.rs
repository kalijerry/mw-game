//! Issue #3309 自然地形与生态平滑度指标验收测试。
//!
//! 在多组种子与 256×256 区域上核验锯齿反转率、水岸 1 格梳状条纹、
//! 16/64 格网格折痕比、生态 1×1 孤立碎点率以及出生点通过率。

mod common;

use common::make;
use mw_worldgen::climate::{ClimateSource, LatticeClimate};
use mw_worldgen::smooth_noise::{fade_q12, smooth_abs_q12, smoothstep_q12, SCALE};
use mw_worldgen::terrain::{HeightSource, LayeredTerrain, SEA_LEVEL};
use mw_worldgen::{find_spawn, SpawnPreset};

const SEEDS: [i64; 6] = [1, 2, 3, 5, 42, 2026];
const SIZE: usize = 256;

fn sample_heights(terrain: &LayeredTerrain, seed: i64, ox: i64, oz: i64) -> Vec<i64> {
    let mut h = Vec::with_capacity(SIZE * SIZE);
    for z in 0..SIZE as i64 {
        for x in 0..SIZE as i64 {
            h.push(terrain.surface(seed, ox + x, oz + z));
        }
    }
    h
}

fn measure_height_metrics(
    h: &[i64],
    ox: i64,
    oz: i64,
) -> (usize, usize, usize, u128, u128, u128, u128, usize, usize) {
    let at = |x: usize, z: usize| h[z * SIZE + x];
    let mut total = 0usize;
    let mut reversals = 0usize;
    let mut combs = 0usize;
    let mut d2_16 = (0u128, 0u128);
    let mut d2_64 = (0u128, 0u128);
    let mut jump2 = 0usize;
    let mut jump5 = 0usize;
    for z in 1..SIZE - 1 {
        for x in 1..SIZE - 1 {
            let c = at(x, z);
            let dx0 = c - at(x - 1, z);
            let dx1 = at(x + 1, z) - c;
            let dz0 = c - at(x, z - 1);
            let dz1 = at(x, z + 1) - c;
            total += 1;
            if dx0 * dx1 < 0 || dz0 * dz1 < 0 {
                reversals += 1;
            }
            let wx = (ox + x as i64).rem_euclid(64);
            let wz = (oz + z as i64).rem_euclid(64);
            let lap_x = (dx1 - dx0).unsigned_abs() as u128;
            let lap_z = (dz1 - dz0).unsigned_abs() as u128;
            if wx == 0 {
                d2_64.0 += lap_x;
                d2_64.1 += 1;
            } else if wx % 16 == 0 {
                d2_16.0 += lap_x;
                d2_16.1 += 1;
            }
            if wz == 0 {
                d2_64.0 += lap_z;
                d2_64.1 += 1;
            } else if wz % 16 == 0 {
                d2_16.0 += lap_z;
                d2_16.1 += 1;
            }
            let water = |v: i64| v < SEA_LEVEL;
            let wc = water(c);
            if wc != water(at(x - 1, z)) && wc != water(at(x + 1, z)) {
                combs += 1;
            }
            if wc != water(at(x, z - 1)) && wc != water(at(x, z + 1)) {
                combs += 1;
            }
            let max_d = dx1.abs().max(dz1.abs());
            jump2 += usize::from(max_d >= 2);
            jump5 += usize::from(max_d >= 5);
        }
    }
    (
        total, reversals, combs, d2_16.0, d2_16.1, d2_64.0, d2_64.1, jump2, jump5,
    )
}

#[test]
fn terrain_is_free_of_sawtooth_comb_and_grid_creases() {
    let terrain = LayeredTerrain::default();
    let (ox, oz) = (0, 0);
    let mut total_combs = 0usize;
    for seed in SEEDS {
        let h = sample_heights(&terrain, seed, ox, oz);
        let (total, rev, combs, sum16, cnt16, sum64, cnt64, jump2, jump5) =
            measure_height_metrics(&h, ox, oz);
        // 用整数千分之 1.5 表示 0.15%（rev * 2000 < total * 3）。
        let rev_bp = rev * 10_000 / total;
        let j2_bp = jump2 * 10_000 / total;
        let j5_bp = jump5 * 10_000 / total;
        let mut other_sum = 0u128;
        let mut other_cnt = 0u128;
        let at = |x: usize, z: usize| h[z * SIZE + x];
        for z in 1..SIZE - 1 {
            for x in 1..SIZE - 1 {
                let c = at(x, z);
                if (ox + x as i64).rem_euclid(16) != 0 {
                    other_sum += (at(x + 1, z) + at(x - 1, z) - 2 * c).unsigned_abs() as u128;
                    other_cnt += 1;
                }
                if (oz + z as i64).rem_euclid(16) != 0 {
                    other_sum += (at(x, z + 1) + at(x, z - 1) - 2 * c).unsigned_abs() as u128;
                    other_cnt += 1;
                }
            }
        }
        let ratio16_pct = (sum16 * other_cnt * 100) / (cnt16 * other_sum.max(1));
        let ratio64_pct = (sum64 * other_cnt * 100) / (cnt64 * other_sum.max(1));
        let water_cnt = h.iter().filter(|&&v| v < SEA_LEVEL).count();
        eprintln!(
            "seed={seed}: rev={rev}/{total} ({rev_bp}bp) combs={combs} r16={ratio16_pct}% r64={ratio64_pct}% j2={j2_bp}bp j5={j5_bp}bp water={}%",
            water_cnt * 100 / h.len()
        );
        assert!(
            rev * 2000 < total * 3,
            "seed {seed}: sawtooth reversal {rev}/{total} exceeds 0.15%"
        );
        total_combs += combs;
        assert!(
            combs <= 20,
            "seed {seed}: shoreline 1-block combs too high: {combs}"
        );
        assert!(
            (80..=125).contains(&ratio16_pct),
            "seed {seed}: 16-grid crease ratio {ratio16_pct}% out of range"
        );
        assert!(
            (70..=135).contains(&ratio64_pct),
            "seed {seed}: 64-grid crease ratio {ratio64_pct}% out of range"
        );
    }
    assert!(total_combs <= 30, "total combs {total_combs} too high");
}

#[test]
fn biome_boundaries_have_no_isolated_speckles() {
    let climate = LatticeClimate::default();
    for seed in SEEDS {
        let mut grid = Vec::with_capacity(SIZE * SIZE);
        for z in 0..SIZE as i64 {
            for x in 0..SIZE as i64 {
                grid.push(climate.biome(seed, x, z));
            }
        }
        let at = |x: usize, z: usize| grid[z * SIZE + x];
        let mut total = 0usize;
        let mut speckles = 0usize;
        for z in 1..SIZE - 1 {
            for x in 1..SIZE - 1 {
                let c = at(x, z);
                total += 1;
                if at(x - 1, z) != c && at(x + 1, z) != c && at(x, z - 1) != c && at(x, z + 1) != c
                {
                    speckles += 1;
                }
            }
        }
        eprintln!("seed={seed}: biome speckles={speckles}/{total}");
        // < 0.01% 即 speckles * 10000 < total。
        assert!(
            speckles * 10_000 < total,
            "seed {seed}: biome 1x1 speckles {speckles}/{total} exceeds 0.01%"
        );
    }
}

#[test]
fn smooth_primitives_and_spawn_pass_rate() {
    assert_eq!(fade_q12(0, 64), 0);
    assert_eq!(fade_q12(32, 64), SCALE / 2);
    assert_eq!(fade_q12(64, 64), SCALE);
    assert_eq!(smoothstep_q12(50, 100, 0), SCALE / 2);
    assert!(smooth_abs_q12(0, 4 * SCALE) >= 4 * SCALE);
    let passed = (0..6)
        .filter(|&s| find_spawn(&make(s), &SpawnPreset::default()).is_ok())
        .count();
    eprintln!("spawn passed: {passed}/6");
    assert!(passed >= 1, "spawn passed {passed}/6");
}
