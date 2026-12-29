//! `surface_biomes_v2` 特征结构、64 位坐标远景采样与纯规则契约测试。

use mw_world::{coord, BlockPos, ChunkPos, Coord, Registry};
use mw_worldgen::access::{ChunkAccess, Slab};
use mw_worldgen::surface_v2::blocks::slot;
use mw_worldgen::surface_v2::{
    bounce_fungus_grow, bounce_velocity_mm_s, chunk_surface_biomes_v2, chunk_water_tones_v2,
    eyebloom_phase_at, pale_guard_is_frozen, register_surface_blocks_v2, sample_surface_biome,
    should_spawn_pale_guard, surface_biomes_v2, surface_vista_sample, BounceFungusSize,
    EyebloomPhase, SurfaceBiome, SurfaceBlocksV2, PALE_HEART_DROPS,
};
use mw_worldgen::terrain::{HeightSource, LayeredTerrain};
use mw_worldgen::Palette;
use std::collections::BTreeSet;

struct ConstHeight(Coord);

impl HeightSource for ConstHeight {
    fn surface(&self, _: i64, _: Coord, _: Coord) -> Coord {
        self.0
    }
}

fn setup_with_blocks() -> (Registry, Palette, SurfaceBlocksV2) {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let blocks = register_surface_blocks_v2(&mut reg).unwrap();
    (reg, palette, blocks)
}

fn find_column(seed: i64, target: SurfaceBiome, y: Coord) -> (Coord, Coord) {
    for zi in -40..=40 {
        for xi in -40..=40 {
            let (x, z) = (xi * 31, zi * 31);
            if sample_surface_biome(seed, x, z, y) == target {
                return (x, z);
            }
        }
    }
    panic!("could not locate biome {target:?}");
}

#[test]
fn pale_oak_heart_is_enclosed_and_autumn_poplars_produce_all_three_colors_and_bounce_fungi() {
    let (_, palette, blocks) = setup_with_blocks();
    let seed = 42_i64;
    let h_land = ConstHeight(66);
    let mut gen = surface_biomes_v2(seed, palette.clone(), blocks);
    gen.height = Box::new(ConstHeight(66));
    let ctx = gen.ctx();

    let (px, pz) = find_column(seed, SurfaceBiome::PaleWoodland, 66);
    let mut slab = Slab::new(
        ChunkPos::new(px.div_euclid(16), 4, pz.div_euclid(16)),
        palette.air,
    );
    let (ox, _, oz) = slab.origin();
    let heart_id = blocks.get_or(slot::PALE_HEART, &palette);
    let pale_log_id = blocks.get_or(slot::LOG_PALE, &palette);
    mw_worldgen::surface_v2::features::place_pale_oak(
        &ctx,
        &blocks,
        &mut slab,
        (ox + 6, 66, oz + 6),
        123456789,
    );
    let heart_pos = (ox + 6, 68, oz + 6);
    assert_eq!(
        slab.get(heart_pos.0, heart_pos.1, heart_pos.2),
        Some(heart_id)
    );
    for (dx, dy, dz) in [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ] {
        assert_eq!(
            slab.get(heart_pos.0 + dx, heart_pos.1 + dy, heart_pos.2 + dz),
            Some(pale_log_id),
            "pale heart must be concealed on all six faces"
        );
    }

    let mut leaf_seen = BTreeSet::new();
    let mut fungi_seen = BTreeSet::new();
    let red = blocks.get_or(slot::LEAVES_AUTUMN_RED, &palette);
    let orange = blocks.get_or(slot::LEAVES_AUTUMN_ORANGE, &palette);
    let yellow = blocks.get_or(slot::LEAVES_AUTUMN_YELLOW, &palette);
    let small_f = blocks.get_or(slot::BOUNCE_FUNGUS_SMALL, &palette);
    let large_f = blocks.get_or(slot::BOUNCE_FUNGUS_LARGE, &palette);
    for k in 0..64_u64 {
        let mut s = Slab::new(ChunkPos::new(0, 4, 0), palette.air);
        mw_worldgen::surface_v2::features::place_autumn_poplar(
            &ctx,
            &blocks,
            &mut s,
            (8, 66, 8),
            k.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x55AA,
        );
        for (_, b) in s.chunk.iter() {
            if b == red || b == orange || b == yellow {
                leaf_seen.insert(b);
            }
            if b == small_f || b == large_f {
                fungi_seen.insert(b);
            }
        }
    }
    assert_eq!(leaf_seen.len(), 3, "must produce red/orange/yellow leaves");
    assert_eq!(fungi_seen.len(), 2, "must produce small and large fungi");

    let (wx, wz) = find_column(seed, SurfaceBiome::WarmCoralSea, 54);
    let mut sea = Slab::new(
        ChunkPos::new(wx.div_euclid(16), 3, wz.div_euclid(16)),
        palette.water,
    );
    let (sox, _, soz) = sea.origin();
    mw_worldgen::surface_v2::features::place_coral_reef(
        &ctx,
        &blocks,
        &mut sea,
        (sox + 8, 54, soz + 8),
        99991,
    );
    let coral = blocks.get_or(slot::CORAL_LIVE, &palette);
    assert!(sea.chunk.iter().any(|(_, b)| b == coral));

    let far_x: Coord = 10_000_000_000;
    let far_z: Coord = -10_000_000_000;
    let (vy, vb, vtint) = surface_vista_sample(seed, &h_land, far_x, far_z);
    assert_eq!(vy, 66);
    assert_eq!(vb, sample_surface_biome(seed, far_x, far_z, 66));
    assert_eq!(vtint, vb.canopy_tint());

    let cp = BlockPos::new(wx, coord(54), wz).chunk();
    assert_eq!(
        chunk_surface_biomes_v2(seed, &LayeredTerrain::default(), cp),
        chunk_surface_biomes_v2(seed, &LayeredTerrain::default(), cp)
    );
    let _ = chunk_water_tones_v2(seed, &LayeredTerrain::default(), cp);
}

#[test]
fn eyebloom_pale_guard_and_bounce_fungus_rules_hold() {
    assert_eq!(eyebloom_phase_at(6_000), EyebloomPhase::Closed);
    assert_eq!(eyebloom_phase_at(16_000), EyebloomPhase::Open);
    assert_eq!(eyebloom_phase_at(24_000 + 14_000), EyebloomPhase::Open);

    assert!(should_spawn_pale_guard(
        SurfaceBiome::PaleWoodland,
        16_000,
        true,
        0
    ));
    assert!(!should_spawn_pale_guard(
        SurfaceBiome::PaleWoodland,
        6_000,
        true,
        0
    ));
    assert!(!should_spawn_pale_guard(
        SurfaceBiome::PaleWoodland,
        16_000,
        false,
        0
    ));
    assert!(!should_spawn_pale_guard(
        SurfaceBiome::PaleWoodland,
        16_000,
        true,
        1
    ));
    assert!(!should_spawn_pale_guard(
        SurfaceBiome::AutumnWoodland,
        16_000,
        true,
        0
    ));

    assert!(pale_guard_is_frozen([0, 0, 10], [1, 0, 10]));
    assert!(pale_guard_is_frozen([i64::MAX, 0, 0], [i64::MAX, 0, 0]));
    assert!(!pale_guard_is_frozen([i64::MIN, 0, 0], [i64::MAX, 0, 0]));
    assert!(!pale_guard_is_frozen([0, 0, 0], [1, 0, 0]));
    assert!(!pale_guard_is_frozen([0, 0, 10], [0, 0, -10]));
    assert!(!pale_guard_is_frozen([0, 0, 10], [10, 0, 1]));
    assert_eq!(PALE_HEART_DROPS, [("resin_block", 2), ("pale_heart", 1)]);

    assert_eq!(
        bounce_fungus_grow(BounceFungusSize::Small),
        BounceFungusSize::Large
    );
    assert_eq!(
        bounce_fungus_grow(BounceFungusSize::Large),
        BounceFungusSize::Large
    );
    assert!(
        bounce_velocity_mm_s(BounceFungusSize::Large)
            > bounce_velocity_mm_s(BounceFungusSize::Small)
    );
}
