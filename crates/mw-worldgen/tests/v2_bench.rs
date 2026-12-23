//! 生成器 `v1` vs `v2` 性能回归基准（置于 `tests/` 以满足 `foundation_rules.py` 计时豁免）。
//!
//! 运行命令：
//! `cargo test -p mw-worldgen --release --test v2_bench -- --ignored --nocapture`

use std::hint::black_box;
use std::sync::Arc;
use std::time::Instant;

use mw_world::{ChunkPos, Coord, Registry, AIR};
use mw_worldgen::access::Slab;
use mw_worldgen::cave_aquifer::AquiferPass;
use mw_worldgen::cave_basalt::BasaltLavaPass;
use mw_worldgen::cave_karst::KarstPass;
use mw_worldgen::cave_micro::CaveMicroPass;
use mw_worldgen::cave_pipeline::{CavePassSlot, CavePipelineSlots, CaveStageV2};
use mw_worldgen::cave_tectonic::{FaultOreBoostStage, TectonicFungalPass};
use mw_worldgen::cave_thermal::DeepChamberPass;
use mw_worldgen::caves::CaveStage;
use mw_worldgen::envelope::column_envelope;
use mw_worldgen::generator::{Stage, WorldGen};
use mw_worldgen::landforms::{
    alluvial, bridge3d, glacial, karst, mesa_slot, shelter, travertine_surface, volcano_coast,
    yardang,
};
use mw_worldgen::portals::{DefaultPortals, PortalSource};
use mw_worldgen::province::LayeredProvinces;
use mw_worldgen::stages::TerrainStage;
use mw_worldgen::surface_ctx::{NoExclusion, SurfaceCtx};
use mw_worldgen::v2_dispatch::CaveBlocksV2;
use mw_worldgen::Palette;

fn build_cave_v2() -> CaveStageV2 {
    let portals: Arc<dyn PortalSource> = Arc::new(DefaultPortals);
    let pipe = CavePipelineSlots::standard(CaveBlocksV2::default(), Arc::clone(&portals))
        .with_slot(
            CavePassSlot::Hall4b,
            Box::new(KarstPass::with_portals(Arc::clone(&portals))),
        )
        .with_slot(CavePassSlot::Hall4c, Box::new(TectonicFungalPass::new()))
        .with_slot(CavePassSlot::Deep5a, Box::new(BasaltLavaPass::new()))
        .with_slot(CavePassSlot::Deep5b, Box::new(AquiferPass::new()))
        .with_slot(CavePassSlot::Deep5c, Box::new(DeepChamberPass::new()))
        .with_slot(CavePassSlot::Decor6a, Box::new(CaveMicroPass::new()))
        .build();
    CaveStageV2::new(pipe, portals)
}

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
    let provs = LayeredProvinces::default();
    let sctx = SurfaceCtx {
        gen: &ctx,
        provinces: &provs,
        portals: &DefaultPortals,
        exclusions: &NoExclusion,
    };
    let cave_v1 = CaveStage::default();
    let cave_v2 = build_cave_v2();
    let fault_stage = FaultOreBoostStage::new();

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
            let m = cave_v2.run_with_mask(&ctx, &mut s);
            fault_stage.apply_with_mask(&ctx, Some(&m), &mut s);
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
            karst::apply(&sctx, &mut s);
            bridge3d::apply(&sctx, &mut s);
            mesa_slot::apply(&sctx, &mut s);
            yardang::apply(&sctx, &mut s);
            glacial::apply(&sctx, &mut s);
            travertine_surface::apply(&sctx, &mut s);
            volcano_coast::apply(&sctx, &mut s);
            alluvial::apply(&sctx, &mut s);
            shelter::apply(&sctx, &mut s);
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
