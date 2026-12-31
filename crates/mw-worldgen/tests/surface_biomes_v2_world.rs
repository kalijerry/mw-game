//! `surface_biomes_v2` 端到端区块生成与结构几何回归测试。

use mw_world::{coord, ChunkPos, Coord, Registry};
use mw_worldgen::access::{digest, ChunkAccess, Slab};
use mw_worldgen::surface_v2::blocks::slot;
use mw_worldgen::surface_v2::features::{
    place_blossom_tree, place_coral_reef, place_mangrove_tree,
};
use mw_worldgen::surface_v2::{
    register_surface_blocks_v2, sample_surface_biome, surface_biomes_v2, SurfaceBiome,
    SurfaceBlocksV2,
};
use mw_worldgen::terrain::{HeightSource, SEA_LEVEL};
use mw_worldgen::Palette;
use std::collections::BTreeSet;

struct ConstHeight(Coord);

impl HeightSource for ConstHeight {
    fn surface(&self, _: i64, _: Coord, _: Coord) -> Coord {
        self.0
    }
}

struct TrenchHeight {
    base: Coord,
    trench_x: Coord,
    trench_y: Coord,
}
impl HeightSource for TrenchHeight {
    fn surface(&self, _: i64, x: Coord, _: Coord) -> Coord {
        if x == self.trench_x {
            self.trench_y
        } else {
            self.base
        }
    }
}

fn setup() -> (Registry, Palette, SurfaceBlocksV2) {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let blocks = register_surface_blocks_v2(&mut reg).unwrap();
    (reg, palette, blocks)
}

fn find_biome_chunk(seed: i64, target: SurfaceBiome, y: Coord) -> ChunkPos {
    for cz in -80..=80_i64 {
        for cx in -80..=80_i64 {
            let (wx, wz) = (cx * 16 + 8, cz * 16 + 8);
            if sample_surface_biome(seed, wx, wz, y) == target {
                return ChunkPos::new(cx, y.div_euclid(16), cz);
            }
        }
    }
    panic!("could not locate biome chunk for {target:?}");
}

fn collect_blocks(
    seed: i64,
    target: SurfaceBiome,
    y: Coord,
    cy_range: std::ops::RangeInclusive<i64>,
    blocks: SurfaceBlocksV2,
    palette: &Palette,
) -> BTreeSet<mw_world::BlockId> {
    let mut gen = surface_biomes_v2(seed, palette.clone(), blocks);
    gen.height = Box::new(ConstHeight(y));
    let origin = find_biome_chunk(seed, target, y);
    let mut seen = BTreeSet::new();
    for dz in -1..=1 {
        for dx in -1..=1 {
            for cy in cy_range.clone() {
                for (_, b) in gen
                    .chunk(ChunkPos::new(origin.x + dx, cy, origin.z + dz))
                    .iter()
                {
                    seen.insert(b);
                }
            }
        }
    }
    seen
}

#[test]
fn end_to_end_chunks_populate_signature_blocks_across_surface_biomes() {
    let (_, palette, blocks) = setup();
    let seed = 2026_i64;
    let id = |s: usize| blocks.get_or(s, &palette);
    let collect = |b, y, r| collect_blocks(seed, b, y, r, blocks, &palette);

    let blossom = collect(SurfaceBiome::BlossomGrove, SEA_LEVEL + 4, 4..=5);
    assert!(blossom.contains(&id(slot::LEAVES_BLOSSOM)));
    assert!(blossom.contains(&id(slot::PETAL_CARPET)));

    let badlands = collect(SurfaceBiome::Badlands, SEA_LEVEL + 6, 3..=5);
    for s in [
        slot::TERRACOTTA_RED,
        slot::TERRACOTTA_OCHRE,
        slot::TERRACOTTA_UMBER,
        slot::TALL_DRY_GRASS,
    ] {
        assert!(badlands.contains(&id(s)), "badlands missing slot {s}");
    }

    let coral = collect(SurfaceBiome::WarmCoralSea, SEA_LEVEL - 8, 3..=4);
    for s in [slot::CORAL_LIVE, slot::CORAL_FAN, slot::SEA_LANTERN_BUD] {
        assert!(coral.contains(&id(s)), "coral sea missing slot {s}");
    }

    let mangrove = collect(SurfaceBiome::MangroveSwamp, SEA_LEVEL - 1, 3..=5);
    for s in [slot::MUD_BLOCK, slot::MANGROVE_ROOT, slot::WATER_LILY_PAD] {
        assert!(mangrove.contains(&id(s)), "mangrove missing slot {s}");
    }
    let mangrove_bank = collect(SurfaceBiome::MangroveSwamp, SEA_LEVEL, 3..=5);
    assert!(
        mangrove_bank.contains(&id(slot::FIREFLY_SHRUB)),
        "mangrove bank missing FIREFLY_SHRUB"
    );

    let pale = collect(SurfaceBiome::PaleWoodland, SEA_LEVEL + 4, 4..=5);
    for s in [
        slot::PALE_MOSS,
        slot::LOG_PALE,
        slot::LEAVES_PALE,
        slot::PALE_HEART,
        slot::PALE_HANGING_MOSS,
        slot::PALE_EYEBLOOM,
    ] {
        assert!(pale.contains(&id(s)), "pale woodland missing slot {s}");
    }

    let autumn = collect(SurfaceBiome::AutumnWoodland, SEA_LEVEL + 4, 4..=5);
    assert!(autumn.contains(&id(slot::LEAF_LITTER)));
    assert!(autumn.contains(&id(slot::RED_SHRUB)));
    assert!([
        slot::LEAVES_AUTUMN_RED,
        slot::LEAVES_AUTUMN_ORANGE,
        slot::LEAVES_AUTUMN_YELLOW
    ]
    .iter()
    .any(|&s| autumn.contains(&id(s))));
    assert!([slot::BOUNCE_FUNGUS_SMALL, slot::BOUNCE_FUNGUS_LARGE]
        .iter()
        .any(|&s| autumn.contains(&id(s))));

    let shroom = collect(SurfaceBiome::MushroomIsland, SEA_LEVEL + 4, 4..=5);
    for s in [
        slot::MYCELIUM_TURF,
        slot::GIANT_SHROOM_STEM,
        slot::GIANT_SHROOM_CAP,
    ] {
        assert!(shroom.contains(&id(s)), "mushroom island missing slot {s}");
    }

    let bamboo = collect(SurfaceBiome::BambooJungle, SEA_LEVEL + 4, 4..=5);
    assert!(bamboo.contains(&id(slot::BAMBOO_STALK)));
}

#[test]
fn coral_arms_vary_and_mangrove_roots_anchor_without_gaps() {
    let (_, palette, blocks) = setup();
    let seed = 77_i64;
    let coral = blocks.get_or(slot::CORAL_LIVE, &palette);
    let dead = blocks.get_or(slot::CORAL_DEAD, &palette);
    let root = blocks.get_or(slot::MANGROVE_ROOT, &palette);
    let mud = blocks.get_or(slot::MUD_BLOCK, &palette);

    let mut gen = surface_biomes_v2(seed, palette.clone(), blocks);
    gen.height = Box::new(ConstHeight(SEA_LEVEL - 8));
    let ctx = gen.ctx();

    let mut saw_asymmetric = false;
    for k in 0..32_u64 {
        let mut s = Slab::new(ChunkPos::new(0, 3, 0), palette.water);
        let h = k.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xA5A5_1234;
        place_coral_reef(&ctx, &blocks, &mut s, (8, SEA_LEVEL - 8, 8), h);
        let arm_height = |dx: Coord, dz: Coord| {
            (1..=4)
                .filter(|&dy| {
                    matches!(
                        s.get(8 + dx, SEA_LEVEL - 8 + dy, 8 + dz),
                        Some(b) if b == coral || b == dead
                    )
                })
                .count()
        };
        if arm_height(1, 0) != arm_height(-1, 0) || arm_height(0, 1) != arm_height(0, -1) {
            saw_asymmetric = true;
            break;
        }
    }
    assert!(
        saw_asymmetric,
        "coral reef arms should vary organically instead of mirroring"
    );

    gen.height = Box::new(TrenchHeight {
        base: SEA_LEVEL - 1,
        trench_x: 10,
        trench_y: SEA_LEVEL - 3,
    });
    let tctx = gen.ctx();
    let mut mslab = Slab::new(ChunkPos::new(0, 3, 0), palette.air);
    for y in SEA_LEVEL - 3..=SEA_LEVEL {
        mslab.set(10, y, 8, palette.water);
    }
    place_mangrove_tree(&tctx, &blocks, &mut mslab, (8, SEA_LEVEL - 1, 8), 424242);
    for y in SEA_LEVEL - 2..=SEA_LEVEL {
        assert_eq!(
            mslab.get(10, y, 8),
            Some(root),
            "prop root must reach trench floor without gap at y={y}"
        );
    }
    assert_eq!(mslab.get(10, SEA_LEVEL - 3, 8), Some(mud));
}

#[test]
fn blossom_tree_stays_consistent_across_chunk_seam() {
    let (_, palette, blocks) = setup();
    let seed = 99_i64;
    let mut gen = surface_biomes_v2(seed, palette.clone(), blocks);
    gen.height = Box::new(ConstHeight(SEA_LEVEL + 2));
    let ctx = gen.ctx();
    let leaves = blocks.get_or(slot::LEAVES_BLOSSOM, &palette);

    let seam_chunks = [
        ChunkPos::new(0, 4, 0),
        ChunkPos::new(1, 4, 0),
        ChunkPos::new(0, 4, 1),
        ChunkPos::new(1, 4, 1),
    ];
    let mut forward = Vec::new();
    let mut saw_leaves = false;
    for cp in seam_chunks {
        let mut s = Slab::new(cp, palette.air);
        place_blossom_tree(
            &ctx,
            &blocks,
            &mut s,
            (coord(15), SEA_LEVEL + 2, coord(15)),
            12345,
        );
        saw_leaves |= s.chunk.iter().any(|(_, b)| b == leaves);
        forward.push(digest(&s.chunk));
    }
    assert!(saw_leaves, "blossom tree must place LEAVES_BLOSSOM");

    let mut reverse = Vec::new();
    for cp in seam_chunks.into_iter().rev() {
        let mut s = Slab::new(cp, palette.air);
        place_blossom_tree(
            &ctx,
            &blocks,
            &mut s,
            (coord(15), SEA_LEVEL + 2, coord(15)),
            12345,
        );
        reverse.push(digest(&s.chunk));
    }
    reverse.reverse();
    assert_eq!(forward, reverse);
}
