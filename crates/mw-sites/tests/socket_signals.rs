//! 双模式信号槽位降级、`UNBREAKABLE` 安全、跨区块纯度与首次编译耗时测试。

use mw_sites::{
    assemble_dungeon, compile_site_pieces, layout_pieces, BlockPalette, ChunkOp, CompiledSite,
    DungeonSize, FixtureKind, NodeKind, Piece, PlannedSite, Rank, Rot4, SignalPalette, SignalRole,
    SiteCache, SiteMetrics, SlotFallback, Tag, Tier,
};
use mw_world::{BlockId, BlockRegistry, Registry};
use mw_worldgen::biome::Biome;
use mw_worldgen::hash::hash2;
use mw_worldgen::Palette;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

fn make_palette(with_mock_signals: bool) -> (Palette, BlockPalette) {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let mut bp = BlockPalette::from_lookup(&palette, |n| reg.lookup(n));
    if with_mock_signals {
        let mock = SignalPalette {
            lever: Some(BlockId(60_001)),
            button: Some(BlockId(60_002)),
            pressure_plate: Some(BlockId(60_003)),
            signal_wire: Some(BlockId(60_004)),
            signal_latch: Some(BlockId(60_005)),
            signal_lamp: Some(BlockId(60_006)),
        };
        bp = bp.with_signals(mock);
    }
    (palette, bp)
}

fn synthetic_site(id: u64, anchor: [i64; 3], bounds: [[i16; 3]; 2]) -> PlannedSite {
    PlannedSite {
        id,
        tier: Tier::Dungeon,
        cell: [0, 0],
        archetype: 0,
        rank: Rank(Tier::Dungeon as u8, Reverse(id), 0, 0),
        anchor,
        bounds: [
            [
                anchor[0] + i64::from(bounds[0][0]),
                anchor[1] + i64::from(bounds[0][1]),
                anchor[2] + i64::from(bounds[0][2]),
            ],
            [
                anchor[0] + i64::from(bounds[1][0]),
                anchor[1] + i64::from(bounds[1][1]),
                anchor[2] + i64::from(bounds[1][2]),
            ],
        ],
        padded_xz: [
            anchor[0] - 64,
            anchor[2] - 64,
            anchor[0] + 64,
            anchor[2] + 64,
        ],
        metrics: SiteMetrics {
            min_h: 60,
            max_h: 64,
            mean_h: 62,
            relief: 4,
            max_step: 2,
            water_permille: 0,
            dominant_biome: Biome::Meadow,
            snow_risk: false,
            shoreline_dir: None,
        },
    }
}

fn digest_ops(site_ops: &[ChunkOp]) -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    for op in site_ops {
        for v in [
            op.pass as u64,
            op.world[0] as u64,
            op.world[1] as u64,
            op.world[2] as u64,
            u64::from(op.block.0),
        ] {
            h = (h ^ v).wrapping_mul(0x0000_0100_0000_01B3);
        }
    }
    h
}

#[test]
fn dual_mode_signal_fallback_and_unbreakable_safety() {
    let (_, bp_none) = make_palette(false);
    let (_, bp_mock) = make_palette(true);
    let layout = assemble_dungeon(2026, 77, DungeonSize::Large, 3);
    let pieces = layout_pieces(&layout);

    let tags: BTreeSet<u16> = pieces
        .iter()
        .filter_map(|p| match p {
            Piece::Fixture { tag, .. } if *tag != 0 => Some(*tag),
            _ => None,
        })
        .collect();
    assert!(tags.contains(&Tag::InscriptionAltar.as_u16()));
    assert!(tags.contains(&Tag::ArchiveSlot.as_u16()));
    if layout
        .modules
        .iter()
        .any(|m| m.template.kind == NodeKind::Challenge)
    {
        assert!(tags.contains(&Tag::DarkChamber.as_u16()));
    }

    for p in &pieces {
        if let Piece::Fixture {
            pos,
            kind: FixtureKind::SealedChest | FixtureKind::SealedArchive,
            ..
        } = *p
        {
            for d in &layout.docked {
                assert!(pos != d.from_pos && pos != d.to_pos, "不可破坏块堵住门洞");
            }
        }
    }

    let site = synthetic_site(77, [0, 80, 0], layout.bounds);
    let roles = [
        (
            SignalRole::Lever,
            SlotFallback::Door,
            bp_none.huts.door_lower,
            BlockId(60_001),
        ),
        (
            SignalRole::Button,
            SlotFallback::Hatch,
            bp_none.huts.hatch,
            BlockId(60_002),
        ),
        (
            SignalRole::PressurePlate,
            SlotFallback::Marker,
            bp_none.ruin_marker,
            BlockId(60_003),
        ),
        (
            SignalRole::Wire,
            SlotFallback::Marker,
            bp_none.ruin_marker,
            BlockId(60_004),
        ),
        (
            SignalRole::Latch,
            SlotFallback::CrackedBrick,
            bp_none.ruin_brick_cracked,
            BlockId(60_005),
        ),
        (
            SignalRole::Lamp,
            SlotFallback::Torch,
            bp_none.torch,
            BlockId(60_006),
        ),
    ];
    let slot_pieces: Vec<Piece> = roles
        .iter()
        .enumerate()
        .map(|(i, &(role, fallback, _, _))| Piece::Fixture {
            pos: [i as i16, 1, 0],
            rot: Rot4::R0,
            kind: FixtureKind::SignalSlot { role, fallback },
            tag: 0,
        })
        .collect();
    let c_none = compile_site_pieces(&site, &slot_pieces, &bp_none);
    let c_mock = compile_site_pieces(&site, &slot_pieces, &bp_mock);
    let ops_none = c_none.bucket(0, 80, 0);
    let ops_mock = c_mock.bucket(0, 80, 0);
    assert_eq!(ops_none.len(), roles.len());
    assert_eq!(ops_mock.len(), roles.len());
    for (i, &(_, _, exp_fb, exp_mock)) in roles.iter().enumerate() {
        assert_eq!(ops_none[i].block, exp_fb, "无电路回退不符 idx={i}");
        assert_eq!(ops_mock[i].block, exp_mock, "注入电路方块不符 idx={i}");
        assert_ne!(ops_none[i].block, bp_none.sealed_chest);
        assert_ne!(ops_none[i].block, bp_none.sealed_archive);
    }

    let full_none = compile_site_pieces(&site, &pieces, &bp_none);
    let full_mock = compile_site_pieces(&site, &pieces, &bp_mock);
    assert!(!full_none.buckets.is_empty());
    assert_eq!(full_none.buckets.len(), full_mock.buckets.len());
}

#[test]
fn cross_chunk_order_cache_purity_and_compile_budget() {
    let (_, bp) = make_palette(false);
    let layout = assemble_dungeon(-777, 99, DungeonSize::Large, 3);
    let pieces = layout_pieces(&layout);
    let site = synthetic_site(99, [-1, 80, -1], layout.bounds);
    let cache = SiteCache::new();
    let compiled = cache.compiled(-777, 99, || compile_site_pieces(&site, &pieces, &bp));
    let keys: Vec<(i64, i64, i64)> = compiled.buckets.keys().copied().collect();
    assert!(keys.iter().any(|k| k.0 < 0 || k.2 < 0), "应覆盖负坐标区块");
    assert!(
        keys.iter().any(|k| k.0 >= 0 && k.2 >= 0),
        "应覆盖非负坐标区块"
    );

    let collect = |c: &CompiledSite, order: &[(i64, i64, i64)]| {
        let mut m = BTreeMap::new();
        for &(cx, cy, cz) in order {
            m.insert(
                (cx, cy, cz),
                digest_ops(c.bucket(cx * 16, cy * 16, cz * 16)),
            );
        }
        m
    };
    let mut rev = keys.clone();
    rev.reverse();
    let mut shuf = keys.clone();
    shuf.sort_by_key(|&(cx, cy, cz)| hash2(-777, 0x5047_CAFE, cx * 97 + cy, cz));
    let d_fwd = collect(&compiled, &keys);
    assert_eq!(d_fwd, collect(&compiled, &rev));
    assert_eq!(d_fwd, collect(&compiled, &shuf));

    cache.clear();
    assert_eq!(cache.compiled_len(), 0);
    let recomputed = cache.compiled(-777, 99, || compile_site_pieces(&site, &pieces, &bp));
    assert_eq!(d_fwd, collect(&recomputed, &keys));

    let mut samples = Vec::with_capacity(20);
    for s in 0..20i64 {
        let lay = assemble_dungeon(s * 13 + 7, s as u64 + 1, DungeonSize::Large, 3);
        let pcs = layout_pieces(&lay);
        let st = synthetic_site(s as u64 + 1, [-1, 80, -1], lay.bounds);
        let t0 = Instant::now();
        let c = compile_site_pieces(&st, &pcs, &bp);
        samples.push(t0.elapsed().as_micros());
        assert!(!c.buckets.is_empty());
    }
    samples.sort_unstable();
    let med_us = samples[samples.len() / 2];
    let max_us = *samples.last().unwrap();
    eprintln!("socket_signals compile_site_pieces: med={med_us}us max={max_us}us");
    if cfg!(not(debug_assertions)) {
        assert!(
            med_us <= 3_000,
            "release 单站点编译中位耗时超标: {med_us}us"
        );
    } else {
        assert!(med_us <= 60_000, "debug 单站点编译异常慢: {med_us}us");
    }
}
