//! 从 `grammar_weather` 拆出：`weathering_determinism_protection_and_late_terrain_overlay`、`negative_coords_no_tear_and_non_flooded_basement_safety`。

use super::*;

#[test]
fn weathering_determinism_protection_and_late_terrain_overlay() {
    let (mut reg, bp) = make_palette();
    let cave_moss = reg
        .register(BlockDef::solid("base:cave_moss", 900))
        .unwrap();
    let glow_shroom = reg
        .register(BlockDef::solid("base:glow_mushroom", 901))
        .unwrap();
    let cave_crystal = reg
        .register(BlockDef::solid("base:cave_crystal", 902))
        .unwrap();
    let bp_late = bp.clone().with_late_cave(LateCavePalette {
        cave_moss: Some(cave_moss),
        glow_mushroom: Some(glow_shroom),
        cave_crystal: Some(cave_crystal),
        stalagmite: None,
        stalactite: None,
    });

    let mut base_ops = Vec::new();
    let mut protected = BTreeSet::new();
    for (i, &ub) in bp.env.unbreakable.iter().enumerate() {
        base_ops.push(ChunkOp {
            pass: Pass::Shell,
            world: [i as i64, 50, 0],
            block: ub,
        });
    }
    protected.insert([0, 51, 0]);
    base_ops.push(ChunkOp {
        pass: Pass::Fixtures,
        world: [0, 51, 0],
        block: bp.chest,
    });
    let theme = bp.theme(Biome::Wetland);
    for z in 0..8 {
        for x in 0..8 {
            base_ops.push(ChunkOp {
                pass: Pass::Shell,
                world: [x, 50, z + 2],
                block: theme.wall_primary,
            });
        }
    }
    for age in [
        AgeProfile::Intact,
        AgeProfile::LivedIn,
        AgeProfile::Weathered,
        AgeProfile::Ruined,
        AgeProfile::Overgrown,
    ] {
        let ctx = WeatherCtx {
            seed: 77,
            age,
            biome: Biome::Wetland,
            underground: true,
            protected: &protected,
            fire_sources: &[],
        };
        let w_base = weather_ops(&ctx, &base_ops, &bp);
        for op in &w_base {
            assert!(!protected.contains(&op.world));
            assert!(op.world[1] != 50 || op.world[2] != 0);
        }
        if age == AgeProfile::Overgrown {
            let w_late = weather_ops(&ctx, &base_ops, &bp_late);
            assert!(w_late.iter().any(|o| o.block == cave_moss));
            assert!(w_base.iter().all(|o| o.block != cave_moss));
        }
    }

    let positions = vec![
        ChunkPos::new(-2, 4, -2),
        ChunkPos::new(-1, 4, -1),
        ChunkPos::new(0, 4, 0),
        ChunkPos::new(1, 4, 1),
    ];
    let run = |order: &[ChunkPos]| -> BTreeMap<(Coord, Coord, Coord), u64> {
        let mut r = Registry::new();
        let pal = Palette::register(&mut r).unwrap();
        let mut wg = WorldGen::standard(-17, pal.clone());
        let bpal = BlockPalette::from_lookup(&pal, |n| r.lookup(n));
        wg.insert_after(
            "specialty",
            Box::new(SiteStage::new(bpal, ExclusionSet::empty())),
        );
        order
            .iter()
            .map(|&p| ((p.x, p.y, p.z), digest(&wg.chunk(p))))
            .collect()
    };
    let mut rev = positions.clone();
    rev.reverse();
    let mut shuf = positions.clone();
    shuf.sort_by_key(|p| hash2(-17, 0xABCD, p.x, p.z));
    let d_fwd = run(&positions);
    assert_eq!(d_fwd, run(&rev));
    assert_eq!(d_fwd, run(&shuf));
}

#[test]
fn negative_coords_no_tear_and_non_flooded_basement_safety() {
    let (_, bp) = make_palette();
    let pieces = [
        Piece::Arch {
            origin: [-4, 0, 0],
            span: 9,
            rise: 4,
            depth: 2,
            axis: Axis2::X,
            token: MatToken::WallPrimary,
        },
        Piece::Ring {
            base: [0, 0, 0],
            radius: 4,
            height: 3,
            thickness: 1,
            token: MatToken::Pillar,
        },
        Piece::Stair {
            from: [0, 0, 0],
            to: [2, 6, 2],
            width: 2,
            spiral: true,
            token: MatToken::Stair,
        },
    ];
    let (mut pos_ops, mut neg_ops) = (Vec::new(), Vec::new());
    for p in &pieces {
        rasterize_piece([32, 64, 32], Biome::Meadow, p, &bp, &mut pos_ops);
        rasterize_piece([-32, 64, -32], Biome::Meadow, p, &bp, &mut neg_ops);
    }
    let norm = |ops: &[ChunkOp], ax: i64, az: i64| -> BTreeSet<([i64; 3], BlockId)> {
        ops.iter()
            .map(|o| ([o.world[0] - ax, o.world[1], o.world[2] - az], o.block))
            .collect()
    };
    assert_eq!(norm(&pos_ops, 32, 32), norm(&neg_ops, -32, -32));

    let mut slab = Slab::new(ChunkPos::new(0, 2, 0), bp.air);
    slab.set(2, 36, 2, bp.env.water);
    slab.set(3, 36, 2, bp.env.lava);
    slab.set(4, 36, 2, bp.env.sand);
    slab.set(5, 36, 2, bp.env.gravel);
    slab.set(6, 36, 2, bp.env.unbreakable[0]);
    let bounds = [[0, 32, 0], [15, 47, 15]];
    apply_safety_to_chunk(&mut slab, &bp, bounds, false, false);
    assert_eq!(slab.get(2, 36, 2), Some(bp.env.deep_stone));
    assert_eq!(slab.get(3, 36, 2), Some(bp.env.deep_stone));
    assert_eq!(slab.get(4, 36, 2), Some(bp.env.sandstone));
    assert_eq!(slab.get(5, 36, 2), Some(bp.env.stone));
    assert_eq!(slab.get(6, 36, 2), Some(bp.env.unbreakable[0]));

    let mut trap = Slab::new(ChunkPos::new(0, 2, 0), bp.air);
    trap.set(4, 36, 2, bp.env.sand);
    apply_safety_to_chunk(&mut trap, &bp, bounds, true, false);
    assert_eq!(trap.get(4, 36, 2), Some(bp.env.sand));
}
