//! 自定义世界预设（超平坦层厚、大群系、放大化、单一群系）集成测试。

use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Coord, LocalPos, Registry};
use mw_worldgen::biome::Biome;
use mw_worldgen::climate::{ClimateSource, LatticeClimate};
use mw_worldgen::terrain::HeightSource;
use mw_worldgen::{
    find_preset_spawn, flat_surface_y, parse_flat_layers, parse_single_biome, AmplifiedTerrain,
    Palette, SingleBiomeClimate, WorldGen,
};
use std::collections::HashMap;

#[test]
fn custom_flat_layers_generate_exact_heights() {
    let mut reg = Registry::new();
    let pal = Palette::register(&mut reg).unwrap();
    let layers = parse_flat_layers("bedrock*1,stone*4,dirt*2,grass*1").unwrap();
    assert_eq!(flat_surface_y(&layers), 7);
    let gen = WorldGen::flat_custom(1, pal.clone(), &layers).unwrap();
    let c = gen.chunk(ChunkPos::new(0, 0, 0));
    let at = |y: u8| c.get(LocalPos { x: 0, y, z: 0 });
    assert_eq!(at(0), pal.bedrock);
    assert_eq!(at(1), pal.stone);
    assert_eq!(at(4), pal.stone);
    assert_eq!(at(5), pal.dirt);
    assert_eq!(at(6), pal.dirt);
    assert_eq!(at(7), pal.grass);
    assert_eq!(at(8), pal.air);
}

#[test]
fn presets_parse_and_stay_within_bounds() {
    assert!(parse_flat_layers("stone*0").is_err());
    assert!(parse_flat_layers("stone*257").is_err());
    assert_eq!(
        parse_single_biome("single_biome:red_sand"),
        Some(Ok(Biome::RedSand))
    );
    let amp = AmplifiedTerrain::default();
    for x in (-300..300).step_by(31) {
        assert!((4..=248).contains(&amp.surface(7, x, -x)));
    }
    assert_eq!(
        SingleBiomeClimate(Biome::Tundra).biome(1, 500, -500),
        Biome::Tundra
    );
    assert_eq!(
        LatticeClimate::large_biomes().node_spacing(),
        LatticeClimate::default().node_spacing() * 4
    );
}

fn assert_spawn_valid(label: &str, reg: &Registry, gen: &WorldGen) {
    let first = find_preset_spawn(gen).unwrap_or_else(|e| panic!("{label}: {e:?}"));
    let second = find_preset_spawn(gen).unwrap_or_else(|e| panic!("{label}: {e:?}"));
    assert_eq!(first, second, "{label}: spawn must be deterministic");

    let mut chunks: HashMap<ChunkPos, Chunk> = HashMap::new();
    let mut block_at = |x: Coord, y: Coord, z: Coord| {
        let pos = BlockPos::new(x, y, z);
        chunks
            .entry(pos.chunk())
            .or_insert_with(|| gen.chunk(pos.chunk()))
            .get(pos.local())
    };
    let (x, y, z) = (first.x as Coord, first.y as Coord, first.z as Coord);
    let ground = block_at(x, y - 1, z);
    assert!(
        reg.is_solid(ground) && !reg.is_liquid(ground),
        "{label}: ground at ({x}, {}, {z}) is not solid non-liquid: {ground:?}",
        y - 1
    );
    assert_eq!(
        block_at(x, y, z),
        gen.palette.air,
        "{label}: feet at ({x}, {y}, {z}) must be air"
    );
    assert_eq!(
        block_at(x, y + 1, z),
        gen.palette.air,
        "{label}: head at ({x}, {}, {z}) must be air",
        y + 1
    );
}

#[test]
fn preset_spawns_land_on_solid_ground_with_headroom() {
    let mut reg = Registry::new();
    let pal = Palette::register(&mut reg).unwrap();

    for seed in [0, 1, 7, 42, -17, 2026, 99999] {
        let gen = WorldGen::amplified(seed, pal.clone());
        assert_spawn_valid(&format!("amplified seed={seed}"), &reg, &gen);
    }
    for seed in [0, 1, 7, 42, 2026] {
        let gen = WorldGen::large_biomes(seed, pal.clone());
        assert_spawn_valid(&format!("large_biomes seed={seed}"), &reg, &gen);
    }
    for biome in Biome::ALL {
        let gen = WorldGen::single_biome(42, pal.clone(), biome);
        assert_spawn_valid(
            &format!("single_biome:{} seed=42", biome.slug()),
            &reg,
            &gen,
        );
    }
    for biome in [Biome::SteamForest, Biome::Rainforest] {
        let gen = WorldGen::single_biome(0, pal.clone(), biome);
        assert_spawn_valid(&format!("single_biome:{} seed=0", biome.slug()), &reg, &gen);
    }
}
