//! 生成器 `v2` 量化验收：独立参考校验摘要对齐、默认版本护栏、建厂穹厅、能源锚点、
//! 深层非熔岩可探索率与断层富矿壁密度。

use std::sync::Arc;

use mw_world::{ChunkPos, Coord, LocalPos, Registry, AIR};
use mw_worldgen::access::{ChunkAccess, Slab, SIZE};
use mw_worldgen::cave_aquifer::{aquifer_for_node, AquiferPass};
use mw_worldgen::cave_basalt::BasaltLavaPass;
use mw_worldgen::cave_graph::{collect_edges_for_regions, region_nodes, CaveEdge, REGION};
use mw_worldgen::cave_karst::KarstPass;
use mw_worldgen::cave_micro::CaveMicroPass;
use mw_worldgen::cave_pipeline::{CavePassSlot, CavePipelineSlots, CaveStageV2};
use mw_worldgen::cave_tectonic::{
    dome_for_node, fault_for_node, FaultOreBoostStage, TectonicFungalPass, A4_ORE_WALL_DEPTH,
};
use mw_worldgen::cave_thermal::{thermal_for_node, DeepChamberPass};
use mw_worldgen::envelope::column_envelope;
use mw_worldgen::generator::{Stage, WorldGen};
use mw_worldgen::portals::{DefaultPortals, PortalSource};
use mw_worldgen::stages::{OreStage, TerrainStage};
use mw_worldgen::v2_dispatch::CaveBlocksV2;
use mw_worldgen::versioning::GeneratorPin;
use mw_worldgen::{Palette, GENERATOR_VERSION};

/// 与 `tools/worldgen_v2_oracle.py` 对齐的 64 位 FNV-1a 边集摘要。
fn edges_digest(edges: &[CaveEdge]) -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    let mut push = |v: i64| {
        for b in (v as u64).to_le_bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01B3);
        }
    };
    for e in edges {
        push(e.a.rx);
        push(e.a.rz);
        push(i64::from(e.a.local));
        push(e.b.rx);
        push(e.b.rz);
        push(i64::from(e.b.local));
        push(e.ctrl[0]);
        push(e.ctrl[1]);
        push(e.ctrl[2]);
        push(e.width);
        push(e.height);
    }
    h
}

/// 构建接入全部波次 `4a`–`6a` 子阶段的 `v2` 地下阶段。
fn full_cave_stage_v2() -> CaveStageV2 {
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

fn new_world_gen(seed: i64) -> (Palette, WorldGen) {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let gen = WorldGen::standard(seed, palette.clone());
    (palette, gen)
}

/// 核对 Rust `cave_graph` 规范边集摘要与独立 Python 参考脚本逐位一致。
#[test]
fn oracle_graph_digest_matches_python_reference() {
    let regions: Vec<(i64, i64)> = (-1..=1)
        .flat_map(|rz| (-1..=1).map(move |rx| (rx, rz)))
        .collect();
    let rev: Vec<(i64, i64)> = regions.iter().copied().rev().collect();
    for (seed, expected_count, expected_hex) in [
        (42_i64, 100_usize, 0x89AF_21D7_0AA6_42D4_u64),
        (2026, 99, 0x094E_AF4E_9CC2_1955),
    ] {
        let fwd = collect_edges_for_regions(seed, &regions);
        let bwd = collect_edges_for_regions(seed, &rev);
        assert_eq!(fwd, bwd, "seed={seed} 规范边集受输入顺序影响");
        assert_eq!(
            fwd.len(),
            expected_count,
            "seed={seed} 边数与参考实现不一致"
        );
        assert_eq!(
            edges_digest(&fwd),
            expected_hex,
            "seed={seed} 摘要与参考实现不一致"
        );
    }
}

/// 确认默认新建世界版本仍保持 `v1` 不变，且 `standard_v2` 骨架可用。
#[test]
fn default_version_stays_v1_and_envelope_matches() {
    assert_eq!(GENERATOR_VERSION, 1);
    assert_eq!(GeneratorPin::default().version, 1);
    let (_, gen) = new_world_gen(42);
    let v2 = WorldGen::standard_v2(42, gen.palette.clone());
    let ctx = gen.ctx();
    let env = column_envelope(&ctx, 128, -96);
    assert_eq!(env.base_top, env.far_top());
    assert_eq!(v2.stage_names(), gen.stage_names());
}

/// 统计 A3 平底穹厅、A7/A9 锚点密度、深层（`y ∈ [4, 24]`）非熔岩占比与 A4 断层富矿比。
#[test]
fn factory_energy_anchors_deep_explorable_and_fault_ore_metrics() {
    let (palette, gen) = new_world_gen(42);
    let ctx = gen.ctx();
    let (mut domes, mut aquifers, mut thermals) = (0_usize, 0_usize, 0_usize);
    let mut active_fault = None;
    let r_lo = -4_i64;
    let r_hi = 3_i64;
    let side_km = ((r_hi - r_lo + 1) * REGION) as f64 / 1000.0;
    let area_km2 = side_km * side_km;
    for rz in r_lo..=r_hi {
        for rx in r_lo..=r_hi {
            for node in region_nodes(ctx.seed, rx, rz) {
                let surf = ctx.height.surface(ctx.seed, node.x, node.z);
                if let Some(d) = dome_for_node(ctx.seed, &node, surf) {
                    assert!(d.rx.min(d.rz) - 4 >= 12, "A3 平面半径须 >= 12");
                    for dz in -12..=12 {
                        for dx in -12..=12 {
                            if dx * dx + dz * dz <= 144 {
                                assert_eq!(d.talus_h(ctx.seed, d.cx + dx, d.cz + dz), 0);
                            }
                        }
                    }
                    domes += 1;
                }
                if let Some(a) = aquifer_for_node(ctx.seed, &node) {
                    assert!((16..=26).contains(&a.loop_cfg.h_head));
                    assert!(a.loop_cfg.siphon_len <= 14);
                    aquifers += 1;
                }
                if let Some(t) = thermal_for_node(ctx.seed, &node) {
                    assert!(t.vents.len() >= 3);
                    thermals += 1;
                }
                if active_fault.is_none() {
                    active_fault = fault_for_node(ctx.seed, &node);
                }
            }
        }
    }
    println!(
        "metrics_seed42 area={area_km2:.2}km2 A3={domes} ({:.2}/km2) A7={aquifers} ({:.2}/km2) A9={thermals} ({:.2}/km2)",
        domes as f64 / area_km2,
        aquifers as f64 / area_km2,
        thermals as f64 / area_km2,
    );
    assert!(domes >= 1 && aquifers >= 1 && thermals >= 1);

    let cave_v2 = full_cave_stage_v2();
    let (mut v2_open, mut v2_lava, mut v1_open, mut v1_lava) = (0_u64, 0_u64, 0_u64, 0_u64);
    for rz in -2..=2_i64 {
        for rx in -2..=2_i64 {
            let (cx, cz) = (rx * 16 + 4, rz * 16 + 4);
            for cy in 0..=1_i64 {
                let pos = ChunkPos::new(cx as Coord, cy as Coord, cz as Coord);
                let c1 = gen.chunk(pos);
                let mut slab = Slab::new(pos, AIR);
                TerrainStage.apply(&ctx, &mut slab);
                let _ = cave_v2.run_with_mask(&ctx, &mut slab);
                let (ox, oy, oz) = slab.origin();
                for y in oy.max(4)..=(oy + SIZE - 1).min(24) {
                    for z in oz..oz + SIZE {
                        for x in ox..ox + SIZE {
                            let lp = LocalPos::new((x - ox) as u8, (y - oy) as u8, (z - oz) as u8);
                            let b1 = c1.get(lp);
                            if b1 == palette.air || b1 == palette.water {
                                v1_open += 1;
                            } else if b1 == palette.lava.source {
                                v1_lava += 1;
                            }
                            let b2 = slab.get(x, y, z);
                            if b2 == Some(palette.air) || b2 == Some(palette.water) {
                                v2_open += 1;
                            } else if b2 == Some(palette.lava.source) {
                                v2_lava += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    let v1_ratio = v1_open as f64 / (v1_open + v1_lava).max(1) as f64;
    let v2_ratio = v2_open as f64 / (v2_open + v2_lava).max(1) as f64;
    println!(
        "deep_y4_24 v1_open={v1_open} v1_lava={v1_lava} v1_non_lava={:.1}% v2_open={v2_open} v2_lava={v2_lava} v2_non_lava={:.1}%",
        v1_ratio * 100.0,
        v2_ratio * 100.0,
    );
    assert!(v2_ratio >= 0.60, "v2 深层非熔岩可探索占比应 >= 60%");
    assert!(v2_ratio >= v1_ratio, "v2 深层非熔岩占比不应低于 v1");

    let fp = active_fault.expect("种子 42 应存在活跃 A4 断层");
    let (mut wall_ore, mut wall_all, mut bg_ore, mut bg_all) = (0_u64, 0_u64, 0_u64, 0_u64);
    let is_ore = |b| palette.ore.contains(&b);
    let cx0 = (fp.px - 16).div_euclid(SIZE);
    let cz0 = (fp.pz - 16).div_euclid(SIZE);
    for cz in cz0..=cz0 + 2 {
        for cx in cx0..=cx0 + 2 {
            let cy = fp.py.div_euclid(SIZE);
            let pos = ChunkPos::new(cx as Coord, cy as Coord, cz as Coord);
            let mut base = Slab::new(pos, AIR);
            TerrainStage.apply(&ctx, &mut base);
            OreStage.apply(&ctx, &mut base);
            let mut boosted = Slab::new(pos, AIR);
            TerrainStage.apply(&ctx, &mut boosted);
            OreStage.apply(&ctx, &mut boosted);
            FaultOreBoostStage::new().apply(&ctx, &mut boosted);
            let (ox, oy, oz) = base.origin();
            for z in oz..oz + SIZE {
                for x in ox..ox + SIZE {
                    if fp.strike_t(x, z).abs() > fp.half_len {
                        continue;
                    }
                    for y in oy..oy + SIZE {
                        let d = fp.signed_distance(ctx.seed, x, y, z).abs();
                        if !(fp.half_w..=fp.half_w + A4_ORE_WALL_DEPTH).contains(&d) {
                            continue;
                        }
                        if let (Some(b0), Some(b1)) = (base.get(x, y, z), boosted.get(x, y, z)) {
                            if palette.is_rock(b0) || is_ore(b0) {
                                bg_all += 1;
                                bg_ore += u64::from(is_ore(b0));
                                wall_all += 1;
                                wall_ore += u64::from(is_ore(b1));
                            }
                        }
                    }
                }
            }
        }
    }
    let bg_pct = bg_ore as f64 * 100.0 / bg_all.max(1) as f64;
    let wall_pct = wall_ore as f64 * 100.0 / wall_all.max(1) as f64;
    println!(
        "fault_ore bg={bg_ore}/{bg_all} ({bg_pct:.2}%) wall={wall_ore}/{wall_all} ({wall_pct:.2}%)"
    );
    assert!(
        wall_all > 0 && wall_ore > bg_ore,
        "断层富矿壁应高于背景矿石密度"
    );
}
