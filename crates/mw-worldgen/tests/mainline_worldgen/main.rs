//! 底座主线世界生成集成测试：验证确定性、顺序无关、安全出生点、圣所与双额外维度契约。

mod helpers;

use helpers::{
    assert_safe_stand, assert_same_order_independent, block_at, setup_with_mainline,
    MAINLINE_BLOCK_NAMES,
};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Coord, Registry, AIR};
use mw_worldgen::lava::LAKE_TOP;
use mw_worldgen::{
    cinder_citadel_center, cinder_citadel_guard_spawns, cinder_rift_world, digest, dress_overworld,
    void_sanctum_world, MainlineBlocks, Palette, SanctumAnchor, WorldGen, CINDER_CITADEL_HALF,
    CINDER_CITADEL_MAX_DIST, CINDER_CITADEL_MIN_DIST, CINDER_CITADEL_Y, CINDER_RIFT_PRESET,
    CINDER_RIFT_SPAWN, SANCTUM_CHAMBER_SIZE, SANCTUM_PEDESTAL_OFFSETS, VOID_ARENA_CENTER,
    VOID_ARENA_RADIUS, VOID_CRYSTAL_POSITIONS, VOID_PILLAR_BASE_Y, VOID_PILLAR_TOP_Y,
    VOID_SANCTUM_PRESET, VOID_SANCTUM_SPAWN,
};

#[test]
fn default_palette_and_overworld_unchanged_without_mainline_blocks() {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).expect("register palette");
    for name in MAINLINE_BLOCK_NAMES {
        assert_eq!(reg.lookup(name), None, "palette must not register {name}");
    }
    assert!(MainlineBlocks::from_registry(&reg).is_empty());

    let positions = [
        ChunkPos::new(0, 0, 0),
        ChunkPos::new(0, 1, 0),
        ChunkPos::new(-1, 1, 0),
        ChunkPos::new(17, 1, -8),
    ];
    for seed in [0, -17, 2026] {
        let baseline = WorldGen::standard(seed, palette.clone());
        let mut dressed_none = WorldGen::standard(seed, palette.clone());
        dress_overworld(&mut dressed_none, MainlineBlocks::default(), None);
        let mut dressed_anchor = WorldGen::standard(seed, palette.clone());
        dress_overworld(
            &mut dressed_anchor,
            MainlineBlocks::default(),
            Some(SanctumAnchor::new(272, 24, -128)),
        );
        assert_eq!(baseline.stage_names(), dressed_none.stage_names());
        assert_eq!(baseline.stage_names(), dressed_anchor.stage_names());
        for pos in positions {
            let base: Chunk = baseline.chunk(pos);
            assert_eq!(base, dressed_none.chunk(pos));
            assert_eq!(base, dressed_anchor.chunk(pos));
        }
    }
    assert_eq!(CINDER_RIFT_PRESET, "cinder_rift");
    assert_eq!(VOID_SANCTUM_PRESET, "void_sanctum");
}

#[test]
fn overworld_deep_crystal_and_rift_stone_generate_deterministically() {
    let (_, palette, blocks) = setup_with_mainline();
    let ore = blocks.ore_deep_crystal.expect("ore_deep_crystal");
    let rift = blocks.rift_stone.expect("rift_stone");

    for seed in [0, -17, 2026] {
        let mut gen = WorldGen::standard(seed, palette.clone());
        dress_overworld(&mut gen, blocks, None);

        let mut list = Vec::new();
        for cz in -3..=2 {
            for cx in -3..=2 {
                for cy in 0..=1 {
                    list.push(ChunkPos::new(cx, cy, cz));
                }
            }
        }
        assert_same_order_independent(&gen, &list);

        let (mut ore_count, mut rift_near_lake) = (0usize, 0usize);
        for &pos in &list {
            let chunk = gen.chunk(pos);
            let origin = pos.origin();
            for (local, id) in chunk.iter() {
                let y = origin.y + Coord::from(local.y);
                if id == ore {
                    assert!((1..=24).contains(&y), "ore out of depth range: y={y}");
                    ore_count += 1;
                } else if id == rift && (LAKE_TOP - 4..=LAKE_TOP + 4).contains(&y) {
                    rift_near_lake += 1;
                }
            }
        }
        assert!(ore_count > 0, "seed {seed}: expected deep crystal veins");
        assert!(
            rift_near_lake >= 10,
            "seed {seed}: expected >=10 rift_stone near LAKE_TOP, got {rift_near_lake}"
        );

        let far = ChunkPos::new(60_000_000, 0, -60_000_000);
        assert_eq!(digest(&gen.chunk(far)), digest(&gen.chunk(far)));
    }
}

#[test]
fn sanctum_chamber_geometry_and_order_independence() {
    let (_, palette, blocks) = setup_with_mainline();
    let brick = blocks.sanctum_brick.expect("sanctum_brick");
    let pedestal = blocks.sanctum_pedestal.expect("sanctum_pedestal");
    let anchor = SanctumAnchor::new(271, 24, -273);
    let half = SANCTUM_CHAMBER_SIZE / 2;

    let mut gen = WorldGen::standard(2026, palette);
    dress_overworld(&mut gen, blocks, Some(anchor));

    let mut list = Vec::new();
    for cz in -18..=-16 {
        for cx in 16..=17 {
            for cy in 1..=5 {
                list.push(ChunkPos::new(cx, cy, cz));
            }
        }
    }
    assert_same_order_independent(&gen, &list);

    let mut pedestals_found = Vec::new();
    for dz in -half..=half {
        for dx in -half..=half {
            let (x, z) = (anchor.x + dx, anchor.z + dz);
            assert_eq!(block_at(&gen, x, anchor.y - 1, z), brick);
            assert_eq!(block_at(&gen, x, anchor.y + 8, z), brick);
            let floor = block_at(&gen, x, anchor.y, z);
            if SANCTUM_PEDESTAL_OFFSETS
                .iter()
                .any(|&[px, _, pz]| dx == px && dz == pz)
            {
                assert_eq!(floor, pedestal);
                pedestals_found.push([x, anchor.y, z]);
            } else if dx.abs() <= 1 && dz.abs() <= 1 {
                assert_eq!(floor, AIR, "central 3x3 pit must be air");
            } else {
                assert_eq!(floor, brick);
            }
            for dy in 1..=7 {
                let b = block_at(&gen, x, anchor.y + dy, z);
                let doorway = dx == 0 && dz == half && (1..=3).contains(&dy);
                let wall = (dx.abs() == half || dz.abs() == half) && !doorway;
                assert_eq!(b, if wall { brick } else { AIR });
            }
        }
    }
    assert_eq!(pedestals_found.len(), 4);
    assert_eq!(
        block_at(&gen, anchor.x, anchor.y + 9, anchor.z + half),
        brick
    );
}

#[test]
fn cinder_rift_spawn_safety_citadel_and_determinism() {
    let (reg, palette, blocks) = setup_with_mainline();
    let rift = blocks.rift_stone.expect("rift_stone");
    let lava = palette.lava.source;

    let mut citadel_centers = Vec::new();
    for seed in [0, -17, 2026] {
        let gen = cinder_rift_world(seed, palette.clone(), blocks);
        assert_safe_stand(&reg, &gen, lava, CINDER_RIFT_SPAWN, "cinder spawn");

        let center = cinder_citadel_center(seed);
        citadel_centers.push(center);
        let d2 = (center[0] as i128).pow(2) + (center[2] as i128).pow(2);
        assert!(d2 >= (CINDER_CITADEL_MIN_DIST as i128).pow(2));
        assert!(d2 <= (CINDER_CITADEL_MAX_DIST as i128).pow(2));
        assert_eq!(center[1], CINDER_CITADEL_Y);

        for guard in cinder_citadel_guard_spawns(seed) {
            assert_safe_stand(&reg, &gen, lava, guard, "cinder guard");
            assert_eq!(block_at(&gen, guard[0], guard[1] - 1, guard[2]), rift);
        }

        let mut list = Vec::new();
        for cz in -1..=1 {
            for cx in -1..=1 {
                for cy in 2..=3 {
                    list.push(ChunkPos::new(cx, cy, cz));
                }
            }
        }
        list.push(BlockPos::new(center[0], center[1], center[2]).chunk());
        assert_same_order_independent(&gen, &list);

        let mut deck_rift = 0usize;
        for dz in -CINDER_CITADEL_HALF..=CINDER_CITADEL_HALF {
            for dx in -CINDER_CITADEL_HALF..=CINDER_CITADEL_HALF {
                let (x, z) = (center[0] + dx, center[2] + dz);
                assert_ne!(block_at(&gen, x, center[1], z), lava);
                if block_at(&gen, x, center[1], z) == rift {
                    deck_rift += 1;
                }
            }
        }
        assert!(deck_rift > 100);

        let far = ChunkPos::new(-50_000_000, 2, 50_000_000);
        assert_eq!(digest(&gen.chunk(far)), digest(&gen.chunk(far)));
    }
    assert!(citadel_centers[0] != citadel_centers[1] || citadel_centers[1] != citadel_centers[2]);
}

#[test]
fn void_sanctum_arena_four_crystals_spawn_safety_and_determinism() {
    let (reg, palette, blocks) = setup_with_mainline();
    let brick = blocks.sanctum_brick.expect("sanctum_brick");
    let crystal = blocks.sanctum_crystal.expect("sanctum_crystal");
    let lava = palette.lava.source;
    let [acx, acy, acz] = VOID_ARENA_CENTER;

    for seed in [0, -17, 2026] {
        let gen = void_sanctum_world(seed, palette.clone(), blocks);
        assert_safe_stand(&reg, &gen, lava, VOID_SANCTUM_SPAWN, "void spawn");
        for dz in -1..=1 {
            for dx in -1..=1 {
                assert_eq!(block_at(&gen, acx + dx, acy, acz + dz), brick);
            }
        }
        assert_eq!(block_at(&gen, acx + VOID_ARENA_RADIUS, acy, acz), brick);
        assert_eq!(block_at(&gen, acx + VOID_ARENA_RADIUS + 1, acy, acz), AIR);

        let mut list = Vec::new();
        for cz in -2..=1 {
            for cy in 3..=5 {
                for cx in -2..=1 {
                    list.push(ChunkPos::new(cx, cy, cz));
                }
            }
        }
        assert_same_order_independent(&gen, &list);

        let mut found = Vec::new();
        for &pos in &list {
            let (chunk, o) = (gen.chunk(pos), pos.origin());
            for (local, id) in chunk.iter() {
                if id == crystal {
                    found.push([
                        o.x + Coord::from(local.x),
                        o.y + Coord::from(local.y),
                        o.z + Coord::from(local.z),
                    ]);
                }
            }
        }
        found.sort();
        let mut expected = VOID_CRYSTAL_POSITIONS.to_vec();
        expected.sort();
        assert_eq!(found, expected, "seed {seed}: must have exactly 4 crystals");

        for [px, py, pz] in VOID_CRYSTAL_POSITIONS {
            for y in VOID_PILLAR_BASE_Y..=VOID_PILLAR_TOP_Y {
                assert_eq!(block_at(&gen, px, y, pz), brick);
            }
            for y in (py + 1)..=72 {
                assert_eq!(block_at(&gen, px, y, pz), AIR);
            }
        }
        assert_eq!(
            gen.chunk(ChunkPos::new(60_000_000, 4, -60_000_000))
                .non_air(),
            0
        );
    }

    let plain = void_sanctum_world(0, palette, MainlineBlocks::default());
    for [px, py, pz] in VOID_CRYSTAL_POSITIONS {
        assert_eq!(block_at(&plain, px, py, pz), AIR);
    }
}
