//! 着色器里抄的大气常量要和 mw-scene 一致。
use super::PHYSICAL_SHADER;
use mw_scene::voxel::atmosphere::physical::{
    DUST_ALBEDO, DUST_HEIGHT, DUST_LOBES, DUST_SCATTER, NARROW_SHARE, SPREAD_DUST,
};
use mw_scene::voxel::atmosphere::RAYLEIGH;

const FOG: &str = include_str!("../../shaders/top/air_physical.wgsl");

/// `const 名字 = …;` 里写的数。
fn written(source: &str, name: &str) -> Vec<f32> {
    let head = format!("const {name} = ");
    let start = source.find(&head).unwrap_or_else(|| panic!("缺 {name}")) + head.len();
    let value = &source[start..start + source[start..].find(';').unwrap()];
    let value = value.trim_start_matches("vec3").trim_start_matches("vec2");
    value
        .trim_matches(['(', ')'])
        .split(',')
        .map(|n| n.trim().parse().unwrap_or_else(|_| panic!("{name}: {n}")))
        .collect()
}

#[test]
fn shaders_copy_the_same_air() {
    for source in [PHYSICAL_SHADER, FOG] {
        assert_eq!(written(source, "AIR_RAYLEIGH"), RAYLEIGH.to_array());
        assert_eq!(written(source, "AIR_DUST"), DUST_SCATTER.to_array());
        assert_eq!(written(source, "AIR_DUST_ALBEDO"), DUST_ALBEDO.to_array());
        assert_eq!(written(source, "AIR_LOBES"), DUST_LOBES);
        assert_eq!(written(source, "AIR_NARROW"), [NARROW_SHARE]);
    }
    assert_eq!(written(PHYSICAL_SHADER, "DUST_HEIGHT"), [DUST_HEIGHT]);
    assert_eq!(written(PHYSICAL_SHADER, "SPREAD_DUST"), SPREAD_DUST);
}
