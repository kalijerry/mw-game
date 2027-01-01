//! `mw-sites` 文法、抽象图、编译、双代缓存与地基接线集成测试。

use mw_sites::*;
use mw_world::{BlockId, BlockRegistry, Coord, Registry};
use mw_worldgen::{
    biome::Biome,
    terrain::{HeightSource, SEA_LEVEL},
    Palette,
};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};

fn make_palette(sig: bool) -> BlockPalette {
    let mut reg = Registry::new();
    let bp = BlockPalette::from_lookup(&Palette::register(&mut reg).unwrap(), |n| reg.lookup(n));
    let s = sig.then_some(BlockId(61_001));
    let sp = SignalPalette {
        lever: s,
        button: s,
        pressure_plate: s,
        signal_wire: s,
        signal_latch: s,
        signal_lamp: s,
    };
    if sig {
        bp.with_signals(sp)
    } else {
        bp
    }
}

fn site_at(id: u64, anchor: [Coord; 3]) -> PlannedSite {
    let [x, y, z] = anchor;
    PlannedSite {
        id,
        tier: Tier::Dungeon,
        cell: [x.div_euclid(64), z.div_euclid(64)],
        archetype: 0,
        rank: Rank(Tier::Dungeon as u8, Reverse(id), z, x),
        anchor,
        bounds: [
            [x - 12, (y - 4).max(1), z - 12],
            [x + 12, (y + 16).min(254), z + 12],
        ],
        padded_xz: [x - 24, z - 24, x + 24, z + 24],
        metrics: SiteMetrics {
            min_h: y - 2,
            max_h: y + 2,
            mean_h: y,
            relief: 4,
            max_step: 1,
            water_permille: 0,
            dominant_biome: Biome::Meadow,
            snow_risk: false,
            shoreline_dir: None,
        },
    }
}

fn sample_pieces() -> Vec<Piece> {
    let mut g = ShapeGrammar::new(Rect2::new(-3, -3, 3, 3), 0);
    g.extrude_y(4, MatToken::WallPrimary, MatToken::Trim)
        .inset(1, 1)
        .cantilever(Dir4::North, 2, 2, MatToken::Floor, MatToken::Beam)
        .roof(RoofStyle::Pitched(Axis2::Z), MatToken::Roof);
    let mut p = g.finish();
    let kind = FixtureKind::SignalSlot {
        role: SignalRole::Lever,
        fallback: SlotFallback::Marker,
    };
    p.push(Piece::Arch {
        origin: [-4, 0, 5],
        span: 9,
        rise: 4,
        depth: 1,
        axis: Axis2::X,
        token: MatToken::WallPrimary,
    });
    p.push(Piece::Ring {
        base: [0, 0, -6],
        radius: 2,
        height: 2,
        thickness: 1,
        token: MatToken::Pillar,
    });
    p.push(Piece::Stair {
        from: [5, 0, 0],
        to: [9, 4, 0],
        width: 1,
        spiral: false,
        token: MatToken::Stair,
    });
    p.push(Piece::Cuboid {
        min: [0, 1, 3],
        max: [0, 2, 3],
        token: MatToken::Air,
        flags: FLAG_CARVE_OPENING,
    });
    p.push(Piece::Fixture {
        pos: [0, 1, 0],
        rot: Rot4::R0,
        kind,
        tag: 0,
    });
    p
}

#[test]
fn grammar_to_compile_all_pieces_wiring_and_carve_opening() {
    let (bp, bp_sig) = (make_palette(false), make_palette(true));
    let (site, pieces) = (site_at(101, [16, 250, -16]), sample_pieces());
    let s1 = compile_site_pieces(&site, &pieces, &bp);
    let s2 = compile_all_pieces(&site, &pieces, &bp);
    let s2_sig = compile_all_pieces(&site, &pieces, &bp_sig);
    let total = |c: &CompiledSite| c.buckets.values().map(Vec::len).sum::<usize>();
    assert!(total(&s2) > total(&s1));
    for ops in s2.buckets.values() {
        assert!(ops.iter().all(|o| (1..255).contains(&o.world[1])));
        for w in ops.windows(2) {
            let k = |o: &mw_sites::ChunkOp| (o.pass, o.world[1], o.world[2], o.world[0]);
            assert!(k(&w[0]) <= k(&w[1]));
        }
    }
    let hole = s2.bucket(16, 251, -13);
    let in_hole = |o: &mw_sites::ChunkOp| {
        o.pass == Pass::Shell
            && o.world[0] == 16
            && o.world[2] == -13
            && (251..=252).contains(&o.world[1])
    };
    assert!(hole.iter().all(|o| !in_hole(o)) && hole == s2.bucket(31, 254, -1));
    let fix = |c: &CompiledSite| {
        c.bucket(16, 251, -16)
            .iter()
            .find(|o| o.pass == Pass::Fixtures && o.world == [16, 251, -16])
            .map(|o| o.block)
    };
    assert_eq!(
        (fix(&s2), fix(&s2_sig)),
        (Some(bp.ruin_marker), Some(BlockId(61_001)))
    );
}

#[test]
fn graph_expand_and_fallback_topology_invariants_and_determinism() {
    for sz in [DungeonSize::Small, DungeonSize::Medium, DungeonSize::Large] {
        for lv in [0u8, 1, 2, 4, 9] {
            let (exp, g) = (lv.clamp(1, 4), expand_grammar(2026, 42, sz, lv));
            assert_eq!(g, expand_grammar(2026, 42, sz, lv));
            assert!(g.levels == exp && g.nodes.len() <= GRAPH_MAX_NODES && g.main_path_reachable());
            assert_eq!(g.nodes[g.entrance() as usize].kind, NodeKind::Entrance);
            assert_eq!(g.nodes[g.core() as usize].kind, NodeKind::CoreChamber);
            assert!(g.nodes.iter().enumerate().all(|(i, n)| n.id as usize == i));
            let fb = simplified_fallback(2026, 42, sz, lv);
            assert!(
                fb.levels == exp && fb.nodes.len() <= GRAPH_MAX_NODES && fb.main_path_reachable()
            );
            if matches!(sz, DungeonSize::Medium | DungeonSize::Large) {
                assert!(g.loop_count() >= 1 && fb.loop_count() >= 1);
            }
            let vc = g.vertical_counts_by_level();
            assert!(vc.len() == usize::from(exp - 1) && vc.iter().all(|&(m, s)| m >= 1 && s >= 1));
        }
    }
    let a = expand_grammar(1, 100, DungeonSize::Medium, 2).nodes[0].seed_tag;
    assert_ne!(
        a,
        expand_grammar(1, 101, DungeonSize::Medium, 2).nodes[0].seed_tag
    );
}

#[test]
fn cache_hit_promotion_eviction_and_road_cache_wiring() {
    use Ordering::Relaxed;
    let cache = SiteCache::new();
    let [rb, rdb, cb] = [0, 0, 0].map(AtomicUsize::new);
    let empty = || RegionPlan { sites: Vec::new() };
    let r_fn = || (rb.fetch_add(1, Relaxed), empty()).1;
    let r0 = cache.region(7, 0, 0, r_fn);
    assert!(Arc::ptr_eq(&r0, &cache.region(7, 0, 0, r_fn)) && rb.load(Relaxed) == 1);
    (1..=(MACRO_PER_GEN as Coord)).for_each(|i| drop(cache.region(7, i, 0, empty)));
    assert!(Arc::ptr_eq(&r0, &cache.region(7, 0, 0, r_fn)) && rb.load(Relaxed) == 1);
    let rd_fn = || (rdb.fetch_add(1, Relaxed), Vec::new()).1;
    let rd0 = cache.roads(7, 3, -4, rd_fn);
    assert!(Arc::ptr_eq(&rd0, &cache.roads(7, 3, -4, rd_fn)) && rdb.load(Relaxed) == 1);
    let (bp, site, ps) = (
        make_palette(false),
        site_at(999, [0, 64, 0]),
        sample_pieces(),
    );
    let c_fn = || {
        cb.fetch_add(1, Relaxed);
        compile_all_pieces(&site, &ps, &bp)
    };
    let c0 = cache.compiled(7, 999, c_fn);
    assert!(Arc::ptr_eq(&c0, &cache.compiled(7, 999, c_fn)) && cb.load(Relaxed) == 1);
    for id in 1001..=(1005 + COMPILED_PER_GEN as u64 * 2) {
        let (tier, buckets) = (Tier::Outpost, BTreeMap::new());
        cache.compiled(7, id, || CompiledSite { id, tier, buckets });
    }
    assert!(cache.compiled_len() <= 2 * COMPILED_PER_GEN);
    cache.clear();
    assert_eq!((cache.macro_len(), cache.compiled_len()), (0, 0));
}

struct SlopeHeight;
impl HeightSource for SlopeHeight {
    fn surface(&self, _seed: i64, x: Coord, z: Coord) -> Coord {
        if x.rem_euclid(16) < 4 {
            SEA_LEVEL - 4
        } else {
            SEA_LEVEL + z.rem_euclid(6)
        }
    }
}

#[test]
fn foundation_policies_relief_carve_throat_and_far_coord_wiring() {
    use FoundationPolicy::{HillsideDugout, RetainingTerrace, SlabOnGrade, StiltsAndPiers};
    let (bp, terrain) = (make_palette(false), SlopeHeight);
    let sel = FoundationPolicy::select;
    let cases = [
        ((1, 0, Biome::Highland, false), SlabOnGrade),
        ((4, 0, Biome::Highland, false), RetainingTerrace),
        ((5, 0, Biome::SnowRidge, false), HillsideDugout),
        ((5, 10, Biome::SnowRidge, false), StiltsAndPiers),
        ((0, 0, Biome::Meadow, true), HillsideDugout),
    ];
    for ((dh, wp, biome, hill), want) in cases {
        assert_eq!(sel(dh, wp, biome, hill), want);
    }
    assert_eq!(footprint_relief(0, &terrain, 4, 0, 8, 4).3, 0);
    let (_, max_h, dh, wp) = footprint_relief(0, &terrain, 0, 0, 7, 5);
    assert!(dh >= 5 && wp > 0);
    let ops = build_foundation_ops(
        1,
        HillsideDugout,
        Biome::Highland,
        [4, 0, 8, 4],
        max_h + 1,
        &terrain,
        &bp,
        &[],
    );
    assert!(ops.iter().any(|o| o.world[1] == max_h + 4));
    let carve = CarveVolume {
        min: [0, 50, 0],
        max: [2, 52, 2],
        blend_shell: 0,
        arch_top: false,
    };
    let cops = carve.rasterize(3, Biome::Meadow, &bp);
    assert!(cops
        .iter()
        .any(|o| o.world == [0, 52, 0] && o.block == bp.air));
    let s = [4, terrain.surface(0, 4, 0) - 8, 0];
    let (nl, nops) = build_entrance_throat(0, s, Dir4::East, &terrain, bp.cobble, bp.air, 2);
    assert!(nl.is_none() && !nops.is_empty());
    let (ok, _) = build_entrance_throat(0, s, Dir4::East, &terrain, bp.cobble, bp.air, 16);
    assert_eq!(
        ok.unwrap()[1],
        terrain.surface(0, ok.unwrap()[0], ok.unwrap()[2])
    );
    let far: [Coord; 3] = [1_000_000_000_000, 64, -1_000_000_000_000];
    let (sb, sf, ps) = (site_at(1, [0, 64, 0]), site_at(2, far), sample_pieces());
    let norm = |st: &PlannedSite, c: &CompiledSite| -> BTreeSet<_> {
        let [ax, ay, az] = st.anchor;
        let map = |o: &mw_sites::ChunkOp| {
            (
                o.pass,
                [o.world[0] - ax, o.world[1] - ay, o.world[2] - az],
                o.block,
            )
        };
        c.buckets.values().flatten().map(map).collect()
    };
    assert_eq!(
        norm(&sb, &compile_all_pieces(&sb, &ps, &bp)),
        norm(&sf, &compile_all_pieces(&sf, &ps, &bp))
    );
    let fire = [[far[0], 64, far[2]]];
    assert!(near_fire([far[0] + 2, 64, far[2]], &fire));
    assert!(!near_fire([far[0] + 2, 65, far[2]], &fire));
    let (cache, k1, k2) = (SiteCache::new(), (1_i64 << 40) + 1, (2_i64 << 40) + 1);
    let e = || RegionPlan { sites: Vec::new() };
    assert!(!Arc::ptr_eq(
        &cache.region(5, k1, -k2, e),
        &cache.region(5, k2, -k1, e)
    ));
    assert_eq!(cache.macro_len(), 2);
}
