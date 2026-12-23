//! `wonder_cavern_citadel` 跨 `16×16` 区块顺序无关确定性与性能预算测试。

use mw_sites::{
    sites_in_padded_rect, BlockPalette, ExclusionSet, PlanCtx, SiteStage, Tier, WonderArchetype,
    EXTRA_BLOCKS, WONDER_EXTRA_BLOCKS,
};
use mw_world::{BlockDef, BlockRegistry, ChunkPos, Coord, Registry};
use mw_worldgen::climate::LatticeClimate;
use mw_worldgen::terrain::LayeredTerrain;
use mw_worldgen::{digest, GenCtx, Palette, Slab, Stage, WorldGen};
use std::collections::BTreeMap;
use std::time::Instant;

fn percentile(samples: &mut [u128], num: usize, den: usize) -> u128 {
    samples.sort_unstable();
    let idx = (samples.len().saturating_sub(1)) * num / den;
    samples[idx]
}

fn make_stage() -> (SiteStage, WorldGen) {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    for &name in EXTRA_BLOCKS.iter().chain(WONDER_EXTRA_BLOCKS.iter()) {
        if reg.lookup(name).is_none() {
            reg.register(BlockDef::solid(name, 1)).unwrap();
        }
    }
    let bp = BlockPalette::from_lookup(&palette, |n| reg.lookup(n));
    let stage = SiteStage::new(bp, ExclusionSet::empty());
    let wg = WorldGen::standard(2026, palette);
    (stage, wg)
}

#[test]
fn cavern_citadel_chunk_order_independence_and_perf_budget() {
    let (stage, wg) = make_stage();
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ex = ExclusionSet::empty();
    let pctx = PlanCtx {
        seed: 2026,
        height: &height,
        climate: &climate,
        exclusions: &ex,
    };
    let citadel = sites_in_padded_rect(&pctx, -8192, -8192, 8192, 8192)
        .into_iter()
        .find(|s| {
            s.tier == Tier::Wonder
                && WonderArchetype::from_u16(s.archetype) == Some(WonderArchetype::CavernCitadel)
        })
        .expect("应能找到洞穹嵌套地下石城");
    let ctx = GenCtx {
        seed: 2026,
        palette: &wg.palette,
        height: &height,
        climate: &climate,
        deposits: &*wg.deposits,
    };

    let [bmin, bmax] = citadel.bounds;
    let mut coords = Vec::new();
    for cy in bmin[1].div_euclid(16)..=bmax[1].div_euclid(16) {
        for cz in bmin[2].div_euclid(16)..=bmax[2].div_euclid(16) {
            for cx in bmin[0].div_euclid(16)..=bmax[0].div_euclid(16) {
                coords.push(ChunkPos::new(cx as Coord, cy as Coord, cz as Coord));
            }
        }
    }
    assert!(coords.len() >= 12, "巨型石城应跨越多个 16×16 区块");

    let run_order = |order: &[ChunkPos]| -> BTreeMap<[Coord; 3], u64> {
        stage.clear_cache();
        let mut out = BTreeMap::new();
        for &pos in order {
            let mut slab = Slab::new(pos, mw_world::AIR);
            stage.apply(&ctx, &mut slab);
            out.insert([pos.x, pos.y, pos.z], digest(&slab.chunk));
        }
        out
    };

    let forward = run_order(&coords);
    let mut rev = coords.clone();
    rev.reverse();
    let reverse = run_order(&rev);
    assert_eq!(forward, reverse, "正序与逆序区块 digest 必须逐位一致");

    let mut shuffled = coords.clone();
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    for i in (1..shuffled.len()).rev() {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        let j = (state as usize) % (i + 1);
        shuffled.swap(i, j);
    }
    let random = run_order(&shuffled);
    assert_eq!(forward, random, "随机序区块 digest 必须逐位一致");

    // 首次编译耗时（预热区域规划后清空站点编译缓存再测首次命中）。
    stage.clear_cache();
    let first_pos = coords[coords.len() / 2];
    let mut warm_slab = Slab::new(ChunkPos::new(first_pos.x, 14, first_pos.z), mw_world::AIR);
    stage.apply(&ctx, &mut warm_slab);
    let t_compile = Instant::now();
    let mut first_slab = Slab::new(first_pos, mw_world::AIR);
    stage.apply(&ctx, &mut first_slab);
    let first_compile_us = t_compile.elapsed().as_micros();

    // 暖缓存命中区块中位与 p99 耗时。
    let mut hit_ns = Vec::with_capacity(coords.len() * 2);
    for _ in 0..2 {
        for &pos in &coords {
            let mut slab = Slab::new(pos, mw_world::AIR);
            let t0 = Instant::now();
            stage.apply(&ctx, &mut slab);
            hit_ns.push(t0.elapsed().as_nanos());
        }
    }
    let hit_med_us = percentile(&mut hit_ns.clone(), 1, 2) / 1000;
    let hit_p99_us = percentile(&mut hit_ns, 99, 100) / 1000;

    eprintln!(
        "wonder_cavern_citadel perf: first_compile={first_compile_us}us | hit med={hit_med_us}us p99={hit_p99_us}us (chunks={})",
        coords.len()
    );
    if cfg!(not(debug_assertions)) {
        assert!(
            first_compile_us <= 3_000,
            "首次编译超标: {first_compile_us}us > 3000us"
        );
        assert!(
            hit_med_us <= 800,
            "命中区块中位超标: {hit_med_us}us > 800us"
        );
        assert!(
            hit_p99_us <= 2_500,
            "命中区块 p99 超标: {hit_p99_us}us > 2500us"
        );
    }
}
