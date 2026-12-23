//! v2 基础骨架集成测试：版本分流、调色板前缀稳定性、阶段去重与 CaveMask 缓存计数验证。

use mw_world::{BlockRegistry, ChunkPos, Registry};
use mw_worldgen::access::digest;
use mw_worldgen::cave_mask::CaveMask;
use mw_worldgen::caves::CaveStage;
use mw_worldgen::envelope::column_envelope;
use mw_worldgen::hash::{GENERATOR_VERSION, LEGACY_GENERATOR_VERSION};
use mw_worldgen::late_caves::LateCaveStage;
use mw_worldgen::late_terrain::LateTerrainStage;
use mw_worldgen::portals::{portals_in_rect, portals_near_chunk};
use mw_worldgen::province::sample_province;
use mw_worldgen::v2_dispatch::insert_stage_once;
use mw_worldgen::{Palette, WorldGen};

#[test]
fn palette_appends_late_blocks_after_legacy_prefix() {
    let mut reg_base = Registry::new();
    let base = Palette::register_without_late(&mut reg_base).unwrap();
    assert!(base.late.is_none());
    let base_len = reg_base.len() as u32;

    let mut reg_full = Registry::new();
    let full = Palette::register(&mut reg_full).unwrap();
    assert!(full.late.is_some());
    assert_eq!(reg_full.len() as u32, base_len + 17);

    // 既有前缀方块编号逐一不变。
    for id in 0..base_len {
        let a = reg_base.def(mw_world::BlockId(id)).unwrap().name.as_str();
        let b = reg_full.def(mw_world::BlockId(id)).unwrap().name.as_str();
        assert_eq!(a, b, "prefix shifted at block {id}");
    }

    // 17 个后期方块紧跟在 snow_layer 之后且顺序与 late.rs 一致。
    let hardpan = reg_full.lookup("base:hardpan").unwrap().0;
    let arch = reg_full.lookup("base:landmark_arch").unwrap().0;
    assert_eq!(hardpan, base_len);
    assert_eq!(arch, base_len + 16);
}

#[test]
fn v2_standard_wires_late_stages_once_and_preserves_v1() {
    let p1 = Palette::register(&mut Registry::new()).unwrap();
    let p2 = Palette::register(&mut Registry::new()).unwrap();
    let v1 = WorldGen::standard_v1(17, p1);
    let mut v2 = WorldGen::standard_v2(17, p2);

    assert_eq!(v1.version(), LEGACY_GENERATOR_VERSION);
    assert_eq!(v2.version(), GENERATOR_VERSION);
    assert!(!v1.stage_names().contains(&"late-caves"));
    assert!(!v1.stage_names().contains(&"late-terrain"));

    let names = v2.stage_names();
    let at = |s: &str| names.iter().position(|n| *n == s).unwrap();
    assert_eq!(at("lava"), at("caves") + 1);
    assert_eq!(at("late-caves"), at("lava") + 1);
    assert_eq!(at("late-terrain"), at("cave-flora") + 1);
    assert_eq!(names.last(), Some(&"support"));

    // 重复挂载会被 insert_stage_once 拒绝。
    let late = v2.palette.late.unwrap();
    assert!(!insert_stage_once(
        &mut v2,
        "lava",
        Box::new(LateCaveStage::new(late))
    ));
    assert!(!insert_stage_once(
        &mut v2,
        "cave-flora",
        Box::new(LateTerrainStage::new(late))
    ));
    assert_eq!(
        v2.stage_names()
            .iter()
            .filter(|n| **n == "late-caves")
            .count(),
        1
    );
    assert_eq!(
        v2.stage_names()
            .iter()
            .filter(|n| **n == "late-terrain")
            .count(),
        1
    );

    // 同种子 v1 与 std 默认一致，且 v2 在地下区块可稳定生成。
    let pos = ChunkPos::new(0, 2, 0);
    let std_v1 = WorldGen::standard(17, Palette::register(&mut Registry::new()).unwrap());
    assert_eq!(digest(&v1.chunk(pos)), digest(&std_v1.chunk(pos)));
    assert_eq!(digest(&v2.chunk(pos)), digest(&v2.chunk(pos)));
}

#[test]
fn v2_contracts_stay_consistent_across_chunk_boundaries() {
    let p = Palette::register(&mut Registry::new()).unwrap();
    let v2 = WorldGen::standard_v2(2026, p);
    let ctx = v2.ctx();

    let near = portals_near_chunk(&ctx, 0, 0);
    let rect = portals_in_rect(&ctx, 0, 0, 15, 15);
    assert_eq!(near, rect);

    for (x, z) in [(0, 0), (15, 15), (16, 15), (-1, 0), (777, -512)] {
        let env = column_envelope(&ctx, x, z);
        assert_eq!(env.base_top, mw_worldgen::stages::top_of_column(&ctx, x, z));
        let prov = sample_province(ctx.seed, ctx.climate, x, z);
        assert_eq!(prov, sample_province(ctx.seed, ctx.climate, x, z));
    }
}

#[test]
fn cave_mask_eliminates_duplicate_in_chunk_is_cave_calls() {
    let p = Palette::register(&mut Registry::new()).unwrap();
    let v2 = WorldGen::standard_v2(9, p);
    let ctx = v2.ctx();
    let cave = CaveStage::default();
    let pos = ChunkPos::new(2, 2, -1);
    let (ox, oy, oz) = (
        i64::from(pos.x) * 16,
        i64::from(pos.y) * 16,
        i64::from(pos.z) * 16,
    );
    let mask = CaveMask::build(&cave, ctx.seed, (ox, oy, oz));

    let mut uncached_is_cave_calls = 0usize;
    let mut cached_fallback_calls = 0usize;
    // 模拟 4 个下游阶段（scatter / rare-ores / cave-flora / late-caves）扫描区块内体素。
    for _pass in 0..4 {
        for z in oz..oz + 16 {
            for x in ox..ox + 16 {
                for y in oy..oy + 16 {
                    let direct = cave.is_cave(ctx.seed, x, y, z);
                    uncached_is_cave_calls += 1;
                    let hit = mask.is_cave_at((ox, oy, oz), x, y, z);
                    let via_cache = hit.unwrap_or_else(|| {
                        cached_fallback_calls += 1;
                        cave.is_cave(ctx.seed, x, y, z)
                    });
                    assert_eq!(direct, via_cache);
                }
            }
        }
    }
    assert_eq!(uncached_is_cave_calls, 16_384);
    assert_eq!(cached_fallback_calls, 0);
}

#[test]
fn portals_are_consistent_across_split_queries_and_calm_near_spawn() {
    use mw_worldgen::portals::{PortalKind, PORTAL_REACH};
    use std::collections::BTreeSet;

    let p = Palette::register(&mut Registry::new()).unwrap();
    let v2 = WorldGen::standard_v2(17, p);
    let ctx = v2.ctx();
    let whole = portals_in_rect(&ctx, -400, -400, 400, 400);
    let left = portals_in_rect(&ctx, -400, -400, 0, 400);
    let right = portals_in_rect(&ctx, 1, -400, 400, 400);
    let union: BTreeSet<_> = left.iter().chain(right.iter()).map(|p| p.anchor).collect();
    let whole_set: BTreeSet<_> = whole.iter().map(|p| p.anchor).collect();
    assert_eq!(whole_set, union);
    for p in &whole {
        assert!(p.throat_bottom < p.throat_top);
        assert!(p.radius >= 2 && p.radius <= PORTAL_REACH as i32);
        assert_eq!(p.dir.0.abs() + p.dir.1.abs(), 1);
        if p.kind == PortalKind::Sinkhole {
            assert!(p.drops_far_height);
        }
    }

    let p2 = Palette::register(&mut Registry::new()).unwrap();
    let v2_calm = WorldGen::standard_v2(42, p2);
    for spec in portals_in_rect(&v2_calm.ctx(), -180, -180, 180, 180) {
        let (x, _, z) = spec.anchor;
        if x * x + z * z <= 200 * 200 {
            assert!(!matches!(
                spec.kind,
                PortalKind::Sinkhole | PortalKind::ThermalFissure
            ));
        }
    }
}
