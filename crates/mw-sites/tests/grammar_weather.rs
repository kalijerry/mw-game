//! S2 几何完备性、5 档确定性风化、不可破坏保护与负坐标跨区块测试。

use mw_sites::{
    apply_site_weather_and_safety, arch, arch_cells, arch_parabola_y, buttress, cantilever,
    compile_site_pieces, extrude_y, flare_rect, guard_chunk_safety, inset_rect,
    octagon_ring_points, ring, ring_points_xz, roof, spiral_stair, spiral_stair_cells, AgeProfile,
    Axis2, BlockPalette, Dir4, FixtureKind, LateCavePalette, MatToken, Pass, Piece, PlannedSite,
    Rank, RoofStyle, SiteMetrics, Tier, WeatherCtx, FIXTURE_TAG_PROTECTED,
};
use mw_world::{BlockId, BlockRegistry, ChunkPos, Registry};
use mw_worldgen::biome::Biome;
use mw_worldgen::digest;
use mw_worldgen::hash::hash2;
use mw_worldgen::{ChunkAccess, Palette, Slab};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

fn make_palette() -> (Palette, BlockPalette) {
    let mut reg = Registry::new();
    let base = Palette::register(&mut reg).unwrap();
    let bp = BlockPalette::from_lookup(&base, |n| reg.lookup(n));
    (base, bp)
}

fn mock_site(anchor: [i64; 3], biome: Biome, tier: Tier) -> PlannedSite {
    PlannedSite {
        id: 42,
        tier,
        cell: [0, 0],
        archetype: 0,
        rank: Rank(tier as u8, Reverse(1), 0, 0),
        anchor,
        bounds: [
            [anchor[0] - 12, (anchor[1] - 12).max(2), anchor[2] - 12],
            [anchor[0] + 12, (anchor[1] + 20).min(248), anchor[2] + 12],
        ],
        padded_xz: [
            anchor[0] - 16,
            anchor[2] - 16,
            anchor[0] + 16,
            anchor[2] + 16,
        ],
        metrics: SiteMetrics {
            min_h: anchor[1],
            max_h: anchor[1],
            mean_h: anchor[1],
            relief: 0,
            max_step: 0,
            water_permille: 0,
            dominant_biome: biome,
            snow_risk: biome == Biome::Tundra,
            shoreline_dir: None,
        },
    }
}

#[test]
fn cantilever_arch_ring_spiral_and_forms_invariants() {
    let (_, bp) = make_palette();
    let site = mock_site([0, 64, 0], Biome::Meadow, Tier::Tower);
    for dir in [Dir4::North, Dir4::East, Dir4::South, Dir4::West] {
        let pieces = cantilever(
            [-2, 0, -2],
            [2, 5, 2],
            dir,
            3,
            3,
            MatToken::Floor,
            MatToken::Beam,
        );
        let compiled = compile_site_pieces(&site, &pieces, &bp);
        let solid: BTreeSet<[i64; 3]> = compiled
            .buckets
            .values()
            .flatten()
            .map(|o| o.world)
            .collect();
        for &[x, y, z] in &solid {
            if y == 69 {
                assert!(solid.contains(&[x, y - 1, z]), "{dir:?} 外挑悬空");
            }
        }
    }
    for span in [6u8, 7, 10, 11] {
        let set: BTreeSet<[i16; 3]> = arch_cells([0, 0, 0], span, 5, 2, Axis2::X)
            .into_iter()
            .collect();
        for &[x, y, z] in &set {
            assert!(set.contains(&[i16::from(span) - x, y, z]), "span={span}");
        }
    }
    assert_eq!(arch_parabola_y(0, i64::MAX, i64::MAX), i64::MAX);
    assert_eq!(arch_parabola_y(i64::MIN, i64::MAX, i64::MAX), 0);
    assert_eq!(arch_parabola_y(i64::MAX, i64::MAX, i64::MAX), 0);
    assert_eq!(arch_parabola_y(-5, 10, 8), arch_parabola_y(5, 10, 8));
    assert_eq!(arch_parabola_y(i64::MIN, 1, i64::MAX), 0);

    let stair = spiral_stair_cells([0, 0, 0], 1, 2, 0, 18);
    assert_eq!(stair.len(), 19);
    for w in stair.windows(2) {
        let manhattan = (w[1][0] - w[0][0]).abs() + (w[1][2] - w[0][2]).abs();
        assert!((w[1][1] - w[0][1]).abs() <= 1 && manhattan == 1);
    }
    assert!(!spiral_stair([0, 0, 0], 0, 2, 0, 8, MatToken::Pillar, MatToken::Stair).is_empty());

    let rp: BTreeSet<[i16; 2]> = ring_points_xz(5, 1).into_iter().collect();
    for &[x, z] in &rp {
        assert!(rp.contains(&[-x, z]) && rp.contains(&[x, -z]));
    }
    assert!(!octagon_ring_points(5, 1).is_empty());
    assert_eq!(inset_rect([0, 0], [6, 6], 1, 1), ([1, 1], [5, 5]));
    assert_eq!(flare_rect([1, 1], [5, 5], 1, 1), ([0, 0], [6, 6]));
    assert!(!extrude_y(
        [-3, -3],
        [3, 3],
        0,
        3,
        2,
        MatToken::WallPrimary,
        MatToken::Trim,
        true
    )
    .is_empty());
    assert!(!buttress([-3, 0, -3], [3, 6, 3], true, 2, 1, MatToken::Pillar).is_empty());
    for s in [
        RoofStyle::Pitched,
        RoofStyle::Hip,
        RoofStyle::Dome,
        RoofStyle::Battlement,
        RoofStyle::Fractured,
    ] {
        assert!(!roof([-4, -4], [4, 4], 6, s, MatToken::Roof, MatToken::Trim, 7).is_empty());
    }
}

#[test]
fn weathering_safety_late_terrain_and_negative_coords() {
    let (base, bp) = make_palette();
    let mut grid = BTreeMap::new();
    for (i, &id) in bp.weather.unbreakable.iter().enumerate() {
        grid.insert([i as i64, 50, 0], (Pass::Shell, id));
    }
    grid.insert([0, 50, 2], (Pass::Fixtures, bp.chest));
    grid.insert([1, 50, 2], (Pass::Shell, bp.stone));
    grid.insert([2, 50, 2], (Pass::Shell, bp.weather.sand));
    grid.insert([3, 50, 2], (Pass::Shell, bp.weather.red_sand));
    grid.insert([4, 50, 2], (Pass::Shell, bp.weather.gravel));
    grid.insert([5, 50, 2], (Pass::Shell, bp.weather.water));
    grid.insert([6, 50, 2], (Pass::Shell, bp.weather.lava));
    grid.insert([7, 50, 2], (Pass::Shell, bp.weather.sand));
    for x in 0..8 {
        for z in 4..8 {
            grid.insert([x, 49, z], (Pass::Foundation, bp.stone));
            grid.insert([x, 53, z], (Pass::Shell, bp.stone));
        }
    }
    let mut ctx_base = WeatherCtx::new(99, AgeProfile::Overgrown, Biome::Wetland, &bp);
    ctx_base.underground = true;
    ctx_base.protected_positions.insert([0, 50, 2]);
    ctx_base.required_path.insert([1, 50, 2]);
    ctx_base.trap_gravity_zones.push([[7, 50, 2], [7, 50, 2]]);
    let mut g_base = grid.clone();
    apply_site_weather_and_safety(&mut g_base, &ctx_base);

    for (i, &id) in bp.weather.unbreakable.iter().enumerate() {
        assert_eq!(g_base[&[i as i64, 50, 0]].1, id);
    }
    assert_eq!(g_base[&[0, 50, 2]].1, bp.chest);
    assert_eq!(g_base[&[2, 50, 2]].1, bp.weather.sandstone);
    assert_eq!(g_base[&[3, 50, 2]].1, bp.weather.sandstone);
    assert_eq!(g_base[&[4, 50, 2]].1, bp.stone);
    assert_eq!(g_base[&[5, 50, 2]].1, bp.air);
    assert_eq!(g_base[&[6, 50, 2]].1, bp.air);
    assert_eq!(g_base[&[7, 50, 2]].1, bp.weather.sand);

    let (fm, fs, fst) = (
        BlockId(base.stone.0 + 500),
        BlockId(base.stone.0 + 501),
        BlockId(base.stone.0 + 502),
    );
    let bp_ext = bp.clone().with_late_cave(LateCavePalette {
        cave_moss: Some(fm),
        glow_mushroom: Some(fs),
        cave_crystal: None,
        stalagmite: None,
        stalactite: Some(fst),
    });
    let mut ctx_ext = WeatherCtx::new(99, AgeProfile::Overgrown, Biome::Wetland, &bp_ext);
    ctx_ext.underground = true;
    ctx_ext.protected_positions.insert([0, 50, 2]);
    let mut g_ext = grid;
    apply_site_weather_and_safety(&mut g_ext, &ctx_ext);
    assert!(g_ext.values().any(|&(_, b)| b == fm || b == fst));
    assert!(!g_base
        .values()
        .any(|&(_, b)| b == fm || b == fs || b == fst));

    let mut slab = Slab::new(ChunkPos::new(-1, 3, -1), bp.air);
    slab.set(-2, 50, -2, bp.weather.water);
    slab.set(-3, 50, -2, bp.weather.unbreakable[0]);
    let mut gctx = WeatherCtx::new(1, AgeProfile::Intact, Biome::Meadow, &bp);
    gctx.interior_bounds = Some([[-8, 48, -8], [-1, 56, -1]]);
    guard_chunk_safety(&mut slab, &gctx);
    assert_eq!(slab.get(-2, 50, -2), Some(bp.air));
    assert_eq!(slab.get(-3, 50, -2), Some(bp.weather.unbreakable[0]));

    let neg = mock_site([-1, 64, -1], Biome::Highland, Tier::Tower);
    let pieces = vec![
        arch([-4, 0, -2], 8, 4, 2, Axis2::X, MatToken::WallPrimary),
        ring([0, 0, 0], 4, 6, 1, MatToken::WallAccent),
        Piece::Stair {
            from: [0, 0, 0],
            to: [0, 8, 0],
            width: 3,
            spiral: true,
            token: MatToken::Stair,
        },
        Piece::Fixture {
            pos: [0, 1, 0],
            rot: mw_sites::Rot4::R0,
            kind: FixtureKind::Lantern,
            tag: FIXTURE_TAG_PROTECTED,
        },
    ];
    let compiled = compile_site_pieces(&neg, &pieces, &bp);
    let pos = [
        ChunkPos::new(-1, 4, -1),
        ChunkPos::new(0, 4, -1),
        ChunkPos::new(-1, 4, 0),
        ChunkPos::new(0, 4, 0),
    ];
    let run = |ord: &[ChunkPos]| -> BTreeMap<(i32, i32, i32), u64> {
        ord.iter()
            .map(|&p| {
                let mut s = Slab::new(p, bp.air);
                let (ox, oy, oz) = s.origin();
                for op in compiled.bucket(ox, oy, oz) {
                    s.set(op.world[0], op.world[1], op.world[2], op.block);
                }
                ((p.x, p.y, p.z), digest(&s.chunk))
            })
            .collect()
    };
    let mut rev = pos;
    rev.reverse();
    let mut shuf = pos;
    shuf.sort_by_key(|p| hash2(7, 11, i64::from(p.x), i64::from(p.z)));
    let d0 = run(&pos);
    assert_eq!(d0, run(&rev));
    assert_eq!(d0, run(&shuf));
}
