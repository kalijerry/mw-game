//! 自定义世界预设（超平坦层厚、大群系、放大化、单一群系）集成测试。

use mw_world::{ChunkPos, LocalPos, Registry};
use mw_worldgen::biome::Biome;
use mw_worldgen::climate::{ClimateSource, LatticeClimate};
use mw_worldgen::terrain::HeightSource;
use mw_worldgen::{
    flat_surface_y, parse_flat_layers, parse_single_biome, AmplifiedTerrain, Palette,
    SingleBiomeClimate, WorldGen,
};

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
