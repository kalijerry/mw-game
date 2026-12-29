//! 六大地下特色洞穴生态、古城遗址、地表线索与纯底座回退集成测试。

mod common;
use common::ScopedDispatch;
use mw_world::{BlockRegistry, ChunkPos, Coord, Registry, AIR};
use mw_worldgen::access::{ChunkAccess, Slab, SIZE};
use mw_worldgen::cave_blocks_v2::{register_cave_blocks_v2, CAVE_BLOCK_SPECS};
use mw_worldgen::cave_ecology_blocks::{
    lookup_cave_ecology_blocks, register_cave_ecology_blocks, CaveEcologyBlocks,
    CAVE_ECOLOGY_BLOCK_SPECS,
};
use mw_worldgen::cave_ecology_city::{
    ancient_city_for_region, ancient_city_loot, SurfaceClueStage,
};
use mw_worldgen::cave_ecology_pass::{
    drip_source_above, CaveEcologyPass, CaveEcologyStage, ICICLE_MAX_LEN,
};
use mw_worldgen::cave_flora::{
    cave_ecology_ambient, is_cold_biome, spawn_profile, AMBIENT_CHIME, AMBIENT_FROST_MIST,
    AMBIENT_SPORE, AMBIENT_SULFUR_GAS,
};
use mw_worldgen::cave_mask::{CaveKind, CaveMask};
use mw_worldgen::cave_pipeline::CaveStageV2;
use mw_worldgen::cave_zones::{cave_biome_at, surface_clue_at, CaveBiome, SurfaceClue, ZoneParams};
use mw_worldgen::climate::Biome;
use mw_worldgen::portals::NoPortals;
use mw_worldgen::v2_dispatch::{CaveBlocksV2, CavePass};
use mw_worldgen::{digest, Palette, Stage, WorldGen};
use std::collections::BTreeSet;
use std::sync::Arc;

#[test]
fn ecology_blocks_append_at_tail_without_shifting_existing_ids() {
    let mut reg = Registry::new();
    let _p = Palette::register(&mut reg).unwrap();
    let _v2 = register_cave_blocks_v2(&mut reg).unwrap();
    let before = reg.len();
    assert_eq!(
        lookup_cave_ecology_blocks(&reg),
        CaveEcologyBlocks::default()
    );

    let eco = register_cave_ecology_blocks(&mut reg).unwrap();
    assert_eq!(reg.len(), before + CAVE_ECOLOGY_BLOCK_SPECS.len());
    assert_eq!(eco, register_cave_ecology_blocks(&mut reg).unwrap());
    assert_eq!(CAVE_BLOCK_SPECS.len(), 9);
    for (i, s) in CAVE_ECOLOGY_BLOCK_SPECS.iter().enumerate() {
        let id = reg.lookup(s.id).unwrap();
        assert_eq!(id.0 as usize, before + i, "{} 须追加于末尾", s.id);
    }
    assert!(eco.budding_crystal.is_some());
    assert!(eco.pack_ice.is_none());
}

#[test]
fn all_six_cave_biomes_and_surface_clues_are_reachable_and_deterministic() {
    let mut seen_biomes = BTreeSet::new();
    let mut seen_azalea = false;
    let mut seen_spring = false;
    for gz in -12..=12_i64 {
        for gx in -12..=12_i64 {
            let (x, z) = (gx * 160 + 13, gz * 160 - 29);
            let p = ZoneParams::sample(2026, x, z);
            for y in [12_i64, 38_i64] {
                let b = cave_biome_at(2026, false, 64, y, p, x, z);
                assert_eq!(b, cave_biome_at(2026, false, 64, y, p, x, z));
                seen_biomes.insert(b.slug());
                if y == 38 {
                    seen_biomes.insert(cave_biome_at(2026, true, 64, y, p, x, z).slug());
                }
            }
        }
    }
    for b in CaveBiome::ALL {
        assert!(seen_biomes.contains(b.slug()), "missing biome {}", b.slug());
    }
    for gz in -8..=8_i64 {
        for gx in -8..=8_i64 {
            let (ox, oz) = (gx * 256, gz * 256);
            for dz in 0..32_i64 {
                for dx in 0..32_i64 {
                    match surface_clue_at(2026, false, ox + dx, oz + dz) {
                        Some(SurfaceClue::AzaleaTree) => seen_azalea = true,
                        Some(SurfaceClue::SulfurSpring) => seen_spring = true,
                        None => {}
                    }
                    if seen_azalea && seen_spring {
                        break;
                    }
                }
            }
            if seen_azalea && seen_spring {
                break;
            }
        }
    }
    assert!(seen_azalea && seen_spring);
    assert!(is_cold_biome(Biome::Tundra));
    assert!(!is_cold_biome(Biome::Meadow));
    assert_eq!(spawn_profile(CaveBiome::Lush).passive, &["axolotl"]);
    assert_eq!(spawn_profile(CaveBiome::Sulfur).hostile, &["sulfur_mimic"]);
    assert_eq!(
        spawn_profile(CaveBiome::IceCrystal).hostile,
        &["frost_stalker", "chill_archer"]
    );
    assert!(spawn_profile(CaveBiome::DeepDark).silent);
    assert_eq!(cave_ecology_ambient(CaveBiome::Lush, false), AMBIENT_SPORE);
    assert_eq!(cave_ecology_ambient(CaveBiome::Geode, false), AMBIENT_CHIME);
    assert_eq!(
        cave_ecology_ambient(CaveBiome::Sulfur, true),
        AMBIENT_SULFUR_GAS
    );
    assert_eq!(
        cave_ecology_ambient(CaveBiome::IceCrystal, false),
        AMBIENT_FROST_MIST
    );
}

#[test]
fn ecology_pipeline_is_order_and_thread_independent_with_fallback() {
    let mut reg = Registry::new();
    let pal = Palette::register(&mut reg).unwrap();
    let mut gen = WorldGen::standard(77, pal);
    gen.stages.push(Box::new(CaveStageV2::standard_with_ecology(
        CaveBlocksV2::default(),
        CaveEcologyBlocks::default(),
        Arc::new(NoPortals),
    )));
    gen.stages.push(Box::new(SurfaceClueStage::default()));
    let positions: Vec<ChunkPos> = (0..2_i64)
        .flat_map(|cz| {
            (0..2_i64).flat_map(move |cy| {
                (0..2_i64).map(move |cx| ChunkPos::new(cx as Coord, cy as Coord, cz as Coord))
            })
        })
        .collect();
    let mut rev = positions.clone();
    rev.reverse();
    let digest_set = |list: &[ChunkPos], threads: usize| {
        let mut out: Vec<_> = list
            .iter()
            .copied()
            .zip(
                gen.chunks_with(list, &ScopedDispatch(threads))
                    .iter()
                    .map(digest),
            )
            .collect();
        out.sort();
        out
    };
    let d1 = digest_set(&positions, 1);
    assert_eq!(d1, digest_set(&rev, 2));
    assert_eq!(d1, digest_set(&positions, 4));
}

#[test]
fn ancient_city_icicle_cap_and_drip_detection_hold() {
    let mut reg = Registry::new();
    let pal = Palette::register(&mut reg).unwrap();
    let eco = register_cave_ecology_blocks(&mut reg).unwrap();
    let gen = WorldGen::standard(101, pal.clone());
    let ctx = gen.ctx();

    let city = (-8..=8_i64)
        .flat_map(|rz| (-8..=8_i64).map(move |rx| (rx, rz)))
        .find_map(|(rx, rz)| {
            let c = ancient_city_for_region(101, rx, rz)?;
            (!is_cold_biome(ctx.climate.biome(101, c.x, c.z))).then_some(c)
        })
        .expect("deep dark ancient city anchor");
    assert!(ZoneParams::sample(101, city.x, city.z).heat < 20);
    let pos = ChunkPos::new(
        city.x.div_euclid(SIZE) as Coord,
        city.y.div_euclid(SIZE) as Coord,
        city.z.div_euclid(SIZE) as Coord,
    );
    let mut slab = Slab::new(pos, pal.stone);
    let mut mask = CaveMask::empty();
    let hostile_zone = ZoneParams {
        heat: 60,
        hydro: 80,
        tectonic: 0,
        deep_y: 24,
    };
    CaveEcologyPass::new(eco).apply_pass(
        &ctx,
        hostile_zone,
        &CaveBlocksV2::default(),
        &mut mask,
        &mut slab,
    );
    assert_eq!(slab.get(city.x, city.y + 1, city.z), eco.echo_catalyst);
    let (cx, cy, cz) = (city.x + 1, city.y + 1, city.z);
    let (ox, oy, oz) = slab.origin();
    assert!(mask.is_protected((cx - ox) as usize, (cy - oy) as usize, (cz - oz) as usize));
    assert_eq!(slab.get(cx, cy, cz), Some(AIR));
    let floor_b = slab.get(cx, city.y, cz);
    assert!(floor_b == eco.soul_shale || floor_b == eco.chiseled_soul_shale);
    let loot = ancient_city_loot(101, city.x, city.y + 1, city.z);
    assert!(loot.iter().any(|(k, _)| *k == "chiseled_soul_shale"));

    // 跨包战利品算法逐位一致性基准校验（与 mw-sandbox::cave_biomes::ancient_city_chest_loot 对应）。
    assert_eq!(
        ancient_city_loot(42, 10_000_000_000, 14, -10_000_000_000),
        vec![("chiseled_soul_shale", 6), ("echo_shard", 1)]
    );
    assert_eq!(
        ancient_city_loot(7, 128, 12, -64),
        vec![("chiseled_soul_shale", 2)]
    );

    // 跨区块边界硫泉池岸对称回归校验。
    let mut spring = None;
    'find_spring: for gz in -32..=32_i64 {
        for gx in -32..=32_i64 {
            let x = gx * SIZE;
            for dz in 0..SIZE {
                let z = gz * SIZE + dz;
                let cold = is_cold_biome(ctx.climate.biome(2026, x, z));
                if surface_clue_at(2026, cold, x, z) == Some(SurfaceClue::SulfurSpring)
                    && ctx.height.surface(2026, x, z) > 62
                {
                    spring = Some((x, z));
                    break 'find_spring;
                }
            }
        }
    }
    let (sx, sz) = spring.expect("expected chunk-boundary sulfur spring");
    let gen2 = WorldGen::standard(2026, pal.clone());
    let h = gen2.ctx().height.surface(2026, sx, sz);
    let cy_s = h.div_euclid(SIZE) as Coord;
    let cx_s = sx.div_euclid(SIZE) as Coord;
    let cz_s = sz.div_euclid(SIZE) as Coord;
    let mut left = Slab::new(ChunkPos::new(cx_s - 1, cy_s, cz_s), pal.stone);
    let mut right = Slab::new(ChunkPos::new(cx_s, cy_s, cz_s), pal.stone);
    let stage = SurfaceClueStage::new(eco);
    stage.apply(&gen2.ctx(), &mut left);
    stage.apply(&gen2.ctx(), &mut right);
    assert_eq!(left.get(sx - 1, h, sz), eco.sulfur_rock);
    assert_eq!(right.get(sx, h, sz), Some(pal.water));
    assert_eq!(right.get(sx + 1, h, sz), eco.sulfur_rock);

    // 冰锥最长不超过 5 格，且水/熔岩顶棚识别正确。
    let mut drop_slab = Slab::new(ChunkPos::new(0, 1, 0), pal.stone);
    drop_slab.set(4, 24, 4, pal.water);
    drop_slab.set(4, 22, 4, AIR);
    assert_eq!(drip_source_above(&drop_slab, &pal, 4, 22, 4), Some(false));
    drop_slab.set(5, 24, 5, pal.lava.source);
    drop_slab.set(5, 22, 5, AIR);
    assert_eq!(drip_source_above(&drop_slab, &pal, 5, 22, 5), Some(true));
    assert_eq!(ICICLE_MAX_LEN, 5);

    let mut cave = Slab::new(ChunkPos::new(0, 2, 0), pal.stone);
    for y in 34..45 {
        cave.set(4, y, 4, AIR);
    }
    CaveEcologyStage::new(eco).apply(&ctx, &mut cave);
    let mut m = CaveMask::empty();
    m.set_kind(4, 6, 4, CaveKind::MinorTunnel);
    CaveEcologyPass::new(eco).apply_pass(
        &ctx,
        ZoneParams::sample(101, 8, 8),
        &CaveBlocksV2::default(),
        &mut m,
        &mut cave,
    );
}
