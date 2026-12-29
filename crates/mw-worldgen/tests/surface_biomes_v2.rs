//! `surface_biomes_v2` 版本隔离、群系可达性与多线程确定性测试。

mod common;

use common::ScopedDispatch;
use mw_world::{ChunkPos, ChunkSource, Registry};
use mw_worldgen::access::digest;
use mw_worldgen::surface_v2::{
    build_surface_v2, can_spawn_hostile_in, has_surface_biomes_v2, register_surface_blocks_v2,
    register_surface_v2_catalog, sample_surface_biome, surface_biomes_v2,
    surface_biomes_v2_default, surface_biomes_v2_pin, PetalKind, SurfaceBiome, SurfaceBlocksV2,
    SURFACE_BIOME_PRESET, SURFACE_BIOME_VERSION,
};
use mw_worldgen::terrain::SEA_LEVEL;
use mw_worldgen::versioning::{GeneratorCatalog, GeneratorPin};
use mw_worldgen::{Palette, WorldGen};
use std::collections::BTreeSet;

fn setup_with_blocks() -> (Registry, Palette, SurfaceBlocksV2) {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let blocks = register_surface_blocks_v2(&mut reg).unwrap();
    (reg, palette, blocks)
}

#[test]
fn all_seventeen_biomes_are_unique_and_reachable() {
    let ids: BTreeSet<_> = SurfaceBiome::ALL.iter().map(|b| b.id()).collect();
    assert_eq!(ids.len(), SurfaceBiome::ALL.len());
    for b in SurfaceBiome::ALL {
        assert!(!b.name_zh().is_empty());
        assert!(b.water_tone() < 4);
        assert_eq!(
            can_spawn_hostile_in(b),
            b != SurfaceBiome::MushroomIsland,
            "{b:?}"
        );
    }

    let mut seen = BTreeSet::new();
    let heights = [SEA_LEVEL - 18, SEA_LEVEL - 6, SEA_LEVEL + 1, SEA_LEVEL + 12];
    for seed in [7_i64, 42, 2026] {
        for &y in &heights {
            for zi in -12..=12 {
                for xi in -12..=12 {
                    seen.insert(sample_surface_biome(seed, xi * 97, zi * 89, y));
                }
            }
        }
    }
    assert_eq!(seen.len(), SurfaceBiome::ALL.len(), "missing: {:?}", seen);
    assert_eq!(
        SurfaceBiome::BlossomGrove.petal_particle(),
        Some(PetalKind::BlossomPetal)
    );
    assert_eq!(
        SurfaceBiome::AutumnWoodland.petal_particle(),
        Some(PetalKind::AutumnLeaf)
    );
    assert_eq!(
        SurfaceBiome::PaleWoodland.petal_particle(),
        Some(PetalKind::PaleLeaf)
    );
}

#[test]
fn versioned_catalog_isolates_v1_and_v2_and_preserves_pure_base() {
    let (_, palette, blocks) = setup_with_blocks();
    let mut reg_pure = Registry::new();
    let p_pure = Palette::register(&mut reg_pure).unwrap();

    let v1_a = WorldGen::standard(101, p_pure.clone());
    let v1_b = WorldGen::standard(101, palette.clone());
    assert!(!has_surface_biomes_v2(&v1_a));
    let pos = ChunkPos::new(0, 4, 0);
    assert_eq!(digest(&v1_a.chunk(pos)), digest(&v1_b.chunk(pos)));

    let pure_v2 = surface_biomes_v2_default(101, p_pure);
    assert!(has_surface_biomes_v2(&pure_v2));
    assert!(pure_v2.generate(pos).non_air() > 0);

    let mut catalog = GeneratorCatalog::new();
    let p_cat = palette.clone();
    catalog
        .register(1, move |seed, _| {
            Ok(WorldGen::standard(seed, p_cat.clone()))
        })
        .unwrap();
    register_surface_v2_catalog(&mut catalog, palette.clone(), blocks).unwrap();

    let v1_cat = catalog.create(&GeneratorPin::default(), 101).unwrap();
    let v2_cat = catalog.create(&surface_biomes_v2_pin(), 101).unwrap();
    assert_eq!(digest(&v1_cat.chunk(pos)), digest(&v1_a.chunk(pos)));
    assert!(has_surface_biomes_v2(&v2_cat));
    assert_eq!(SURFACE_BIOME_VERSION, 2);
    assert!(build_surface_v2(101, "unknown_preset", palette, blocks).is_err());
    assert!(catalog
        .create(&GeneratorPin::new(2, "wrong_preset").unwrap(), 101)
        .is_err());
    assert_eq!(SURFACE_BIOME_PRESET, "surface_biomes_v2");
}

#[test]
fn forward_reverse_and_parallel_digests_match_identically() {
    let (_, palette, blocks) = setup_with_blocks();
    let positions: Vec<_> = (-1..=1)
        .flat_map(|cz| {
            (-1..=1).flat_map(move |cx| (3..=5).map(move |cy| ChunkPos::new(cx, cy, cz)))
        })
        .collect();
    let mut rev = positions.clone();
    rev.reverse();

    let run = |order: &[ChunkPos], threads: usize| {
        let gen = surface_biomes_v2(2026, palette.clone(), blocks);
        let mut out: Vec<_> = order
            .iter()
            .copied()
            .zip(
                gen.chunks_with(order, &ScopedDispatch(threads))
                    .iter()
                    .map(digest),
            )
            .collect();
        out.sort();
        out
    };

    let fwd = run(&positions, 1);
    assert_eq!(fwd, run(&rev, 2));
    assert_eq!(fwd, run(&rev, 4));
}
