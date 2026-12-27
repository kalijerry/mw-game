//! S02 矿种注册表闭环回归：Palette / ExtendedOres、blocks.json、harvest、outcrop_id 与 Generators。

use mw_mod_worldext::Generators;
use mw_oredist::world_ore::outcrop_id;
use mw_world::{BlockRegistry, Registry};
use mw_worldgen::palette::ORE_NAMES;
use mw_worldgen::palette_ore::{
    ExtendedOres, CLUMP_ORE_NAMES, EXTENDED_ORE_NAMES, EXTENDED_OUTCROP_NAMES,
};

#[test]
fn all_ores_clumps_and_outcrops_close_across_world_layers() {
    let pack = mw_pack_index::blocks_json(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/packs/default"
    )))
    .unwrap();
    let gen = Generators::new(7).unwrap();
    let mut reg = Registry::new();
    let mut p = mw_worldgen::Palette::register(&mut reg).unwrap();
    let ext = ExtendedOres::register_missing(&mut reg).unwrap();
    p = p.with_extended_ores(ext);

    for name in ORE_NAMES {
        let key = format!("base:ore_{name}");
        assert!(p.ore_named(&key).is_some(), "{key}");
        assert!(pack.contains(&format!("\"{key}\"")), "blocks.json 缺 {key}");
        assert!(outcrop_id(&key).is_some(), "outcrop_id 缺 {key}");
        assert!(gen.blocks().lookup(&key).is_some(), "Generators 缺 {key}");
    }
    for name in EXTENDED_ORE_NAMES {
        let key = format!("base:ore_{name}");
        let id = p.extended_ores.get(&key).expect(&key);
        assert!(reg.harvest(id).is_some(), "harvest 缺 {key}");
        assert!(pack.contains(&format!("\"{key}\"")), "blocks.json 缺 {key}");
        assert!(outcrop_id(&key).is_some(), "outcrop_id 缺 {key}");
        assert!(gen.blocks().lookup(&key).is_some(), "Generators 缺 {key}");
    }
    for name in EXTENDED_OUTCROP_NAMES {
        let key = format!("base:outcrop_{name}");
        assert!(p.extended_ores.get(&key).is_some(), "{key}");
        assert!(pack.contains(&format!("\"{key}\"")), "blocks.json 缺 {key}");
    }
    assert!(p.extended_ores.ore_root_11.is_some());
    assert!(pack.contains("\"base:ore_root_11\""));
    assert!(gen.blocks().lookup("base:ore_root_11").is_some());
    for name in CLUMP_ORE_NAMES {
        let key = format!("base:{name}");
        assert!(p.extended_ores.get(&key).is_some(), "{key}");
        assert!(pack.contains(&format!("\"{key}\"")), "blocks.json 缺 {key}");
        assert!(gen.blocks().lookup(&key).is_some(), "Generators 缺 {key}");
    }
}
