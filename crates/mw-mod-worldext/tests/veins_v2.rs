//! S05 回归：`Generators::region_v2_veins` 必须按指定区域正确构建 `veins-v2` 生成器。

use mw_mod_worldext::Generators;
use mw_world::ChunkPos;
use mw_worldgen::access::digest;
use mw_worldgen::vein_pipeline_v2::has_veins_v2;

#[test]
fn region_v2_veins_builds_for_land_regions_and_rejects_empty_or_unknown() {
    let gen = Generators::new(42).unwrap();
    for region in ["home", "near", "far", "deep"] {
        let v2 = gen
            .region_v2_veins(42, region)
            .unwrap_or_else(|| panic!("{region} should build region_v2_veins"));
        assert!(has_veins_v2(&v2), "{region} missing veins-v2");
        assert!(!v2.stage_names().contains(&"ores"));
        let pos = ChunkPos::new(0, 2, 0);
        assert_eq!(digest(&v2.chunk(pos)), digest(&v2.chunk(pos)));
    }
    assert!(gen.region_v2_veins(42, "belt").is_none());
    assert!(gen.region_v2_veins(42, "reef").is_none());
    assert!(gen.region_v2_veins(42, "no_such_region").is_none());
}
