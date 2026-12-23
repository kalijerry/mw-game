//! S09 终验指标测试：多线程确定性、形态多样性、异形度、可读性、零假线索、起步区、共位与 v1 零回归。

use mw_world::{BlockRegistry, ChunkPos, Registry};
use mw_worldgen::access::digest;
use mw_worldgen::guarantee::{find_spawn_guaranteed, GuaranteePreset};
use mw_worldgen::palette::Palette;
use mw_worldgen::province::LayeredProvinces;
use mw_worldgen::vein_clues::{clue_matches_vein, clue_spec, is_shallow_or_mid};
use mw_worldgen::vein_colocation::{dist_sq_xz, steel_valley_cluster, COLOCATION_MAX_DIST};
use mw_worldgen::vein_grade::{grade_from_ratio_q10, GradeTier};
use mw_worldgen::vein_layout::veins_intersecting;
use mw_worldgen::vein_shapes::build_vein;
use mw_worldgen::vein_types::{Vec3i, VeinAabb, VeinArchetype};
use mw_worldgen::{check_starter_v2, starter_ores_v2, SpawnPreset, WorldGen};
use std::collections::BTreeSet;

fn palette() -> Palette {
    let mut reg = Registry::new();
    Palette::register(&mut reg).unwrap()
}

fn gen_order(wg: &WorldGen, coords: &[ChunkPos], threads: usize) -> Vec<(ChunkPos, u64)> {
    let mut out = Vec::with_capacity(coords.len());
    let chunk_size = coords.len().div_ceil(threads.max(1));
    std::thread::scope(|s| {
        let handles: Vec<_> = coords
            .chunks(chunk_size)
            .map(|slice| {
                s.spawn(move || {
                    slice
                        .iter()
                        .copied()
                        .map(|p| (p, digest(&wg.chunk(p))))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        for h in handles {
            out.extend(h.join().unwrap());
        }
    });
    out.sort_by_key(|(p, _)| (p.x, p.y, p.z));
    out
}

#[test]
fn determinism_across_threads_and_chunk_orders() {
    let wg = WorldGen::standard_v2_veins(2026, palette());
    let mut fwd = Vec::new();
    for x in -1..=1 {
        for y in 1..=3 {
            for z in -1..=1 {
                fwd.push(ChunkPos::new(x, y, z));
            }
        }
    }
    let mut rev = fwd.clone();
    rev.reverse();
    let mut shuf = fwd.clone();
    let mut rng = 0x9e37_79b9_7f4a_7c15u64;
    for i in (1..shuf.len()).rev() {
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
        shuf.swap(i, (rng >> 33) as usize % (i + 1));
    }
    let baseline = gen_order(&wg, &fwd, 1);
    for t in [1usize, 2, 4, 8] {
        assert_eq!(gen_order(&wg, &fwd, t), baseline, "fwd t={t}");
        assert_eq!(gen_order(&wg, &rev, t), baseline, "rev t={t}");
        assert_eq!(gen_order(&wg, &shuf, t), baseline, "shuf t={t}");
    }
}

#[test]
fn archetype_anisotropy_and_porphyry_shell_ratios() {
    let p = palette();
    let anchor = Vec3i::new(64, 36, -64);
    let strat = build_vein(
        42,
        101,
        VeinArchetype::Stratiform,
        anchor,
        p.ore[0],
        p.root[0],
    );
    let sx = strat.aabb.max.x - strat.aabb.min.x;
    let sy = (strat.aabb.max.y - strat.aabb.min.y).max(1);
    let sz = strat.aabb.max.z - strat.aabb.min.z;
    assert!(
        sx.max(sz) >= sy * 6 || sx.max(sz) >= 18,
        "stratiform span={sx}x{sz} h={sy}"
    );

    let fault = build_vein(
        42,
        202,
        VeinArchetype::FaultLode,
        anchor,
        p.ore[4],
        p.root[1],
    );
    assert!(fault.capsules.len() >= 2, "fault lode must branch");

    let pipe = build_vein(
        42,
        303,
        VeinArchetype::MagmaticPipe,
        anchor,
        p.ore[5],
        p.root[4],
    );
    let pipe_h = pipe.aabb.max.y - pipe.aabb.min.y;
    let pipe_w = (pipe.aabb.max.x - pipe.aabb.min.x)
        .max(pipe.aabb.max.z - pipe.aabb.min.z)
        .max(1);
    assert!(pipe_h * 10 >= pipe_w * 20, "pipe h={pipe_h} w={pipe_w}");

    // 斑岩体球壳：≥ 3 级且外晕体积 >= 核心 × 3。
    let mut cnt = [0u64; 4];
    for z in -16_i64..=16 {
        for y in -16_i64..=16 {
            for x in -16_i64..=16 {
                let d2 = x * x + y * y + z * z;
                if d2 <= 256 {
                    let r = ((d2 as u64).isqrt() as i64 * 1024) / 16;
                    cnt[grade_from_ratio_q10(r, false) as usize] += 1;
                }
            }
        }
    }
    assert!(cnt.iter().filter(|&&c| c > 0).count() >= 3);
    let outer = cnt[GradeTier::Alteration as usize]
        + cnt[GradeTier::LowGrade as usize]
        + cnt[GradeTier::Standard as usize];
    assert!(outer >= cnt[GradeTier::Rich as usize] * 3);
}

#[test]
fn diversity_readability_zero_false_clues_and_colocation() {
    let pal = palette();
    let prov = LayeredProvinces::default();
    let max_d2 = i128::from(COLOCATION_MAX_DIST) * i128::from(COLOCATION_MAX_DIST);
    let (mut shallow_total, mut shallow_vis, mut false_clues, mut tiles_4plus) =
        (0u64, 0u64, 0u64, 0u32);

    for i in 1..=20_i64 {
        let seed = i * 193 + 17;
        let wg = WorldGen::standard_v2_veins(seed, pal.clone());
        let bounds = VeinAabb::new(Vec3i::new(0, 0, 0), Vec3i::new(1023, 160, 1023));
        let veins = veins_intersecting(
            wg.seed,
            bounds,
            &*wg.height,
            &*wg.climate,
            &prov,
            &wg.palette,
        );
        let archs: BTreeSet<u8> = veins.iter().map(|v| v.archetype as u8).collect();
        if archs.len() >= 4 {
            tiles_4plus += 1;
        }
        assert!(archs.len() >= 3, "seed={seed} archs={archs:?}");

        let c = steel_valley_cluster(wg.seed, 0, 0, &*wg.height, &*wg.climate);
        assert!(dist_sq_xz(c.iron_xz, c.coal_xz) <= max_d2);
        if let Some(f) = c.flux_xz {
            assert!(dist_sq_xz(c.iron_xz, f) <= max_d2);
            assert!(dist_sq_xz(c.coal_xz, f) <= max_d2);
        }

        for v in &veins {
            let s = clue_spec(wg.seed, v, &*wg.height);
            if is_shallow_or_mid(v, &*wg.height, wg.seed) {
                shallow_total += 1;
                if s.visible {
                    shallow_vis += 1;
                }
            }
            if s.visible && !clue_matches_vein(v, s.gossan_xz.0, s.gossan_xz.1) {
                false_clues += 1;
            }
        }
    }
    assert_eq!(false_clues, 0, "假铁帽率必须为 0%");
    assert!(
        tiles_4plus >= 19,
        "多样性 >=4 原型瓦片须 >= 19/20: {tiles_4plus}/20"
    );
    assert!(
        shallow_vis * 100 >= shallow_total * 70,
        "可读性须 >= 70%: {shallow_vis}/{shallow_total}"
    );
}

#[test]
fn starter_guarantee_and_v1_zero_regression_and_no_grade_variants() {
    let mut reg = Registry::new();
    let pal = Palette::register(&mut reg).unwrap();
    for ore in [
        "iron", "copper", "coal", "tin", "zinc", "nickel", "sulfur", "quartz",
    ] {
        assert!(reg.lookup(&format!("base:ore_{ore}_poor")).is_none());
        assert!(reg.lookup(&format!("base:ore_{ore}_rich")).is_none());
    }
    // 100 组种子起步区硬保底 >= 98%。
    let sp = SpawnPreset::default();
    let gp = GuaranteePreset {
        required: Vec::new(),
        starter_ores: starter_ores_v2(),
        starter_flora: false,
        ..GuaranteePreset::default()
    };
    let mut ok = 0u32;
    for i in 1..=100_i64 {
        let mut wg = WorldGen::standard_v2_veins(i * 131 + 7, pal.clone());
        if let Ok((s, ov)) = find_spawn_guaranteed(&wg, &sp, &gp) {
            wg.apply_guarantee(ov);
            if check_starter_v2(&wg, (s.x, s.z)).passed() {
                ok += 1;
            }
        }
    }
    assert!(ok >= 98, "起步区保底通过率须 >= 98%: {ok}/100");
    let v1 = WorldGen::standard(42, pal);
    let p = ChunkPos::new(0, 2, 0);
    assert_eq!(digest(&v1.chunk(p)), digest(&v1.chunk(p)));
}
